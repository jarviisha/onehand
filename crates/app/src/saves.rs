//! A change to `onehand.toml` shown at once and written after it: off the UI
//! thread, in the order the changes were made, and put back to its last value
//! known saved if its write fails while no later write carries it, said once.
//!
//! The ordering and the rule are core's ([`onehand_core::saving`]), and for
//! the agents, the appearance and outside control the settings' drive's
//! (`onehand_core::config::drive`); what is here is the spawn and the toast.

use crate::state::Shared;
use gpui::{App, BorrowAppContext as _, Window};
use onehand_core::config::drive::{self, Edit, Effect, Input, Signal, Value};
use onehand_core::config::{AppConfig, TranscriptView};
use onehand_ui::Overlays as _;
use std::rc::Rc;

/// What puts one setting's value back on screen.
pub(crate) type Put = Rc<dyn Fn(&mut Window, &mut App)>;

/// A change a failed write puts back: the value it replaced, the value it
/// shows, and what puts either on screen.
pub(crate) struct Change<V> {
    pub before: V,
    pub after: V,
    pub put: fn(V, &mut Window, &mut App),
}

/// Write `edit` into `onehand.toml` after every write before it. `kind` names
/// the setting it edits, each put back on its own; `doing` names it in the
/// toast. A `change` of `None` is never put back, and its failure is still
/// said once.
pub(crate) fn write_config<V: Clone + 'static>(
    kind: &'static str,
    doing: &'static str,
    edit: impl FnOnce(&mut AppConfig) + Send + 'static,
    change: Option<Change<V>>,
    window: &mut Window,
    cx: &mut App,
) {
    let path = Shared::global(cx).config_path.clone();
    let (before, after): (Put, Put) = match change {
        Some(change) => {
            let (before, after, put) = (change.before, change.after, change.put);
            (
                Rc::new(move |window, cx| put(before.clone(), window, cx)),
                Rc::new(move |window, cx| put(after.clone(), window, cx)),
            )
        }
        None => (Rc::new(|_, _| {}), Rc::new(|_, _| {})),
    };
    let pending = cx.update_global::<Shared, _>(|shared, _| {
        shared.config_saves.change(kind, before, after);
        shared.config_saves.write_of([kind])
    });
    let written = Shared::global(cx)
        .writer
        .write(move || AppConfig::update_in_place(&path, edit));
    window
        .spawn(cx, async move |cx| {
            let result = written.await;
            let _ = cx.update(|window, cx| {
                let said = cx.update_global::<Shared, _>(|shared, _| {
                    shared.config_saves.landed(pending, result)
                });
                let Some((why, back)) = said else {
                    return;
                };
                for put in back {
                    put(window, cx);
                }
                window.toast(crate::toast::failed(doing, why), cx);
            });
        })
        .detach();
}

/// Read every conversation in `view`: shown at once and written after.
pub(crate) fn set_transcript(view: TranscriptView, window: &mut Window, cx: &mut App) {
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.settings.set_transcript(view));
    carry_settings(fx, window, cx);
}

/// Carry out what the settings' drive answers, in order, each once.
///
/// A check's agent is held here until it comes up, fails or is called off:
/// dropping its events is what kills it.
pub(crate) fn carry_settings(fx: Vec<Effect>, window: &mut Window, cx: &mut App) {
    for effect in fx {
        match effect {
            Effect::Show(Value::Appearance(choice)) => {
                crate::shell::apply_appearance(choice, Some(&mut *window), cx)
            }
            // The person's choice over the desktop's wish: `onehand_ui`'s
            // flag, which every part that moves reads.
            Effect::Show(Value::ReduceMotion(on)) => onehand_ui::choose_reduce_motion(on, cx),
            Effect::Show(value @ Value::Outside(_)) => {
                onehand_core::control::link::shown(&mut crate::control::drive(), &value);
                cx.refresh_windows();
            }
            Effect::Show(value @ (Value::TelegramOn(_) | Value::TelegramChats(_))) => {
                crate::remote::shown(&value, cx)
            }
            // Every open conversation reads the setting as it draws.
            Effect::Show(Value::Transcript(_)) => cx.refresh_windows(),
            Effect::Show(Value::Agents | Value::Hosts) => {}
            Effect::Write { pending, edit } => {
                let written = write_edit(&edit, cx);
                window
                    .spawn(cx, async move |cx| {
                        let result = written.await;
                        let _ = cx.update(|window, cx| {
                            let fx = cx.update_global::<Shared, _>(|shared, _| {
                                shared.settings.handle(Input::Written {
                                    pending,
                                    edit,
                                    result,
                                })
                            });
                            carry_settings(fx, window, cx);
                        });
                    })
                    .detach();
            }
            Effect::Probe { spec, cwd, token } => probe(spec, cwd, token, cx),
            Effect::Look { spec, root } => look(spec, root, cx),
            Effect::ProbeHost { host } => probe_host(host, cx),
            Effect::SetMaxBuilds { host, max } => {
                let ask = host.clone();
                let set = cx.background_executor().spawn(async move {
                    onehand_core::host::build::slots::set_max_blocking(&ask, max)
                });
                window
                    .spawn(cx, async move |cx| {
                        let result = set.await;
                        let _ = cx.update(|window, cx| {
                            let fx = cx.update_global::<Shared, _>(|shared, _| {
                                shared.settings.handle(Input::MaxBuildsSet { host, result })
                            });
                            carry_settings(fx, window, cx);
                        });
                    })
                    .detach();
            }
            Effect::CallOff { token } => {
                cx.default_global::<Checks>().0.remove(&token);
            }
            Effect::Changed => cx.refresh_windows(),
            Effect::Signal(Signal::SaveFailed { doing, why }) => {
                window.toast(crate::toast::failed(doing, why), cx)
            }
        }
    }
}

/// The checks under way, by token: dropping one kills its agent.
#[derive(Default)]
struct Checks(std::collections::HashMap<u64, gpui::Task<()>>);

impl gpui::Global for Checks {}

/// Bring `spec` up for a look at what it offers, and report what it found,
/// or that its wait ran out.
fn probe(spec: onehand_core::config::AgentSpec, cwd: std::path::PathBuf, token: u64, cx: &mut App) {
    let events = Shared::global(cx).acp.probe(&spec, cwd);
    read_probe(events, token, cx);
}

/// Fold check `token`'s `events` into what its agent offers, and report it,
/// or that the wait ran out first.
fn read_probe(mut events: onehand_io::acp::Events, token: u64, cx: &mut App) {
    use futures::StreamExt as _;
    let read = cx.spawn(async move |cx| {
        let mut offer = onehand_core::workflow::Offer::default();
        let mut found = Err(drive::CLOSED_EARLY.to_string());
        while let Some(event) = events.next().await {
            if let Some(ended) = drive::fold_probe(&mut offer, event) {
                found = ended.map(|()| std::mem::take(&mut offer));
                break;
            }
        }
        // The events go with this task, which kills the adapter.
        drop(events);
        cx.update(|cx| land(Input::Probed { token, found }, cx));
    });
    cx.default_global::<Checks>().0.insert(token, read);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(drive::CHECK_WAIT).await;
        cx.update(|cx| land(Input::Elapsed { token }, cx));
    })
    .detach();
}

/// Look for `spec`'s command from `root`, off the UI loop, and report what
/// was found.
fn look(spec: onehand_core::config::AgentSpec, root: Option<std::path::PathBuf>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let looked = spec.clone();
        let found = cx
            .background_executor()
            .spawn(async move {
                let path = std::env::var_os("PATH");
                onehand_core::config::look_blocking(&looked, path.as_deref(), root.as_deref())
            })
            .await;
        cx.update(|cx| land(Input::Looked { spec, found }, cx));
    })
    .detach();
}

/// Ask `host` what it is and what it has, off the UI loop, and report it. What
/// it finds may be a host to declare, which is written from the window in
/// front, where a failure can be said; with none open it is written all the
/// same, and a failure then has nobody to be said to.
fn probe_host(host: onehand_core::workspace::HostName, cx: &mut App) {
    cx.spawn(async move |cx| {
        let addr = host.addr();
        let found = cx
            .background_executor()
            .spawn(async move { onehand_core::host::probe::probe_blocking(&addr) })
            .await;
        cx.update(|cx| {
            let fx = cx.update_global::<Shared, _>(|shared, _| {
                shared.settings.handle(Input::HostProbed { host, found })
            });
            // Carried in the window in front, where a failure can be said;
            // with none, or one that went as this landed, written all the same.
            let mut fx = Some(fx);
            if let Some((window, _)) = crate::windows::front(cx) {
                let _ = window.update(cx, |_, window, cx| {
                    if let Some(fx) = fx.take() {
                        carry_settings(fx, window, cx);
                    }
                });
            }
            if let Some(fx) = fx {
                write_unseen(fx, cx);
            }
        });
    })
    .detach();
}

/// Write `edit` into the config file, after every write before it: how it
/// went, once it has.
fn write_edit(
    edit: &Edit,
    cx: &App,
) -> impl std::future::Future<Output = Result<(), String>> + use<> {
    let path = Shared::global(cx).config_path.clone();
    let write = edit.clone();
    Shared::global(cx)
        .writer
        .write(move || AppConfig::update_in_place(&path, |cfg| write.apply(cfg)))
}

/// Carry out the writes among `fx` with no window at hand, so a host probed
/// from a window that closed meanwhile is still declared in the file.
fn write_unseen(fx: Vec<Effect>, cx: &mut App) {
    for effect in fx {
        let (pending, edit) = match effect {
            Effect::Write { pending, edit } => (pending, edit),
            // Nothing else has anywhere to go without a window: the redraw
            // below stands for `Changed`, and a host's probe shows nothing.
            Effect::Show(_)
            | Effect::Probe { .. }
            | Effect::ProbeHost { .. }
            | Effect::SetMaxBuilds { .. }
            | Effect::Look { .. }
            | Effect::CallOff { .. }
            | Effect::Changed
            | Effect::Signal(_) => continue,
        };
        let written = write_edit(&edit, cx);
        cx.spawn(async move |cx| {
            let result = written.await;
            cx.update(|cx| {
                // The drive is told, so later writes are ordered after this one.
                let _ = cx.update_global::<Shared, _>(|shared, _| {
                    shared.settings.handle(Input::Written {
                        pending,
                        edit,
                        result,
                    })
                });
            });
        })
        .detach();
    }
    cx.refresh_windows();
}

/// A check's or a look's answer, with no window at hand: what it says needs
/// none.
fn land(input: Input, cx: &mut App) {
    let fx = cx.update_global::<Shared, _>(|shared, _| shared.settings.handle(input));
    carry_quietly(fx, cx);
}

/// Carry out what a check or a look asks, where no window is at hand.
pub(crate) fn carry_quietly(fx: Vec<Effect>, cx: &mut App) {
    for effect in fx {
        match effect {
            Effect::Look { spec, root } => look(spec, root, cx),
            Effect::CallOff { token } => {
                cx.default_global::<Checks>().0.remove(&token);
            }
            Effect::Changed => cx.refresh_windows(),
            Effect::Show(_)
            | Effect::Write { .. }
            | Effect::Probe { .. }
            | Effect::ProbeHost { .. }
            | Effect::SetMaxBuilds { .. }
            | Effect::Signal(_) => {
                unreachable!(
                    "a Test, a look's answer and a check's answer ask only for a look, a call-off \
                     or a redraw; a setting's change and a check's start go through carry_settings"
                )
            }
        }
    }
}

#[cfg(test)]
mod tests;
