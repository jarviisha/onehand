//! Changing a checkout from onehand itself, as *Rename branch* does, kept
//! apart from the agents that may be working in it.
//!
//! Who is let in is the tasks' drive's (`TasksDrive::begin_change`). What is
//! here is what only the app can see, every window's sessions, and telling
//! each of them that its checkout is being changed, then that it is done.

use crate::chat::session::ChatSession;
use gpui::{App, AsyncApp, Entity};
use onehand_core::task::queue::place_blocking;
use onehand_core::task::tasks::{Begun, Seat};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A change whose work was handed to the background, and what is to be kept
/// of it once it has landed.
struct UnderWay {
    id: u64,
    landed: Arc<AtomicBool>,
    keep: Box<dyn FnOnce(&mut App)>,
}

/// Every change under way.
#[derive(Default)]
struct Changes {
    asked: u64,
    under_way: Vec<UnderWay>,
}

impl gpui::Global for Changes {}

/// Have a change under way when onehand quits kept as any other: git goes on
/// without onehand, and what it made would be told to nobody.
///
/// Waited for in the hook itself and not in the future it answers, so what is
/// kept is queued before the writes are waited for.
pub(crate) fn boot(cx: &mut App) {
    cx.on_app_quit(|cx| {
        let until = Instant::now() + crate::task::QUIT_WAIT;
        for change in std::mem::take(&mut cx.default_global::<Changes>().under_way) {
            while !change.landed.load(Ordering::SeqCst) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
            (change.keep)(cx);
        }
        async {}
    })
    .detach();
}

/// Change the checkout `folder` is in with `work`, off the UI thread, `what`
/// being what is done, as a sentence with no period; refused, and nothing
/// done, while somebody is at work there, or `refused` says why, asked in the
/// update that takes the checkout. What `work` made is kept by `keep` before
/// the checkout is let go.
///
/// The one way to change a checkout: it is let go whatever `work` came to.
/// Called from no shell's own update, as it reads them all, and from a task
/// that outlives the window it was asked in.
pub(crate) async fn change<R: Send + 'static>(
    folder: &Path,
    what: &str,
    refused: impl Fn(&App) -> Option<String>,
    work: impl FnOnce() -> Result<R, String> + Send + 'static,
    keep: impl FnOnce(&R, &mut App) + 'static,
    cx: &mut AsyncApp,
) -> Result<R, String> {
    let place = begin(folder, what, refused, cx).await?;
    let landed = Arc::new(AtomicBool::new(false));
    let done = Arc::new(Mutex::new(None));
    let id = cx.update(|cx| {
        let done = done.clone();
        let keep = Box::new(move |cx: &mut App| {
            if let Some(Ok(made)) = &*done.lock().unwrap() {
                keep(made, cx);
            }
        });
        let changes = cx.default_global::<Changes>();
        changes.asked += 1;
        changes.under_way.push(UnderWay {
            id: changes.asked,
            landed: landed.clone(),
            keep,
        });
        changes.asked
    });
    cx.background_executor()
        .spawn({
            let done = done.clone();
            async move {
                *done.lock().unwrap() = Some(work());
                landed.store(true, Ordering::SeqCst);
            }
        })
        .await;
    cx.update(|cx| {
        let under_way = &mut cx.default_global::<Changes>().under_way;
        if let Some(at) = under_way.iter().position(|change| change.id == id) {
            let change = under_way.remove(at);
            (change.keep)(cx);
        }
        end(&place, cx);
    });
    let done = done.lock().unwrap().take();
    done.expect("the work was done")
}

/// Take the checkout `folder` is in, and answer its place; or why not.
///
/// Checked and marked in one update, with no wait between, once the checkout
/// of every session's folders was found off the UI thread.
async fn begin(
    folder: &Path,
    what: &str,
    refused: impl Fn(&App) -> Option<String>,
    cx: &mut AsyncApp,
) -> Result<PathBuf, String> {
    let mut places = HashMap::new();
    loop {
        let begun = cx.update(|cx| {
            if let Some(why) = refused(cx) {
                return Some(Begun::Refused(why));
            }
            let seats: Vec<Seat> = (sessions(cx).into_iter())
                .map(|(name, session)| {
                    let session = session.read(cx);
                    Seat {
                        name,
                        folders: session.folders_here(),
                        works: session.chat().at_work(),
                    }
                })
                .collect();
            let begun = crate::task::with_drive(cx, |d| {
                (d.begin_change(folder, what, &seats, &places), Vec::new())
            });
            if begun == Some(Begun::Marked) {
                tell(cx);
            }
            begun
        });
        match begun {
            None => return Err("onehand is still starting".to_string()),
            Some(Begun::Refused(why)) => return Err(why),
            Some(Begun::Marked) => {
                return Ok(places.remove(folder).expect("a marked folder was found"));
            }
            // A session opened meanwhile is asked for in a round of its own.
            Some(Begun::LookUp(folders)) => {
                let found = cx.background_executor().spawn(async move {
                    let at = |folder: PathBuf| (folder.clone(), place_blocking(&folder));
                    folders.into_iter().map(at).collect::<Vec<_>>()
                });
                places.extend(found.await);
            }
        }
    }
}

/// The change at `place` is over: what waited there goes on.
fn end(place: &Path, cx: &mut App) {
    crate::task::with_drive(cx, |d| ((), d.end_change(place)));
    tell(cx);
}

/// Every window's sessions, with what each row calls its own.
fn sessions(cx: &App) -> Vec<(String, Entity<ChatSession>)> {
    (crate::windows::live(cx).into_iter())
        .flat_map(|(_, shell)| shell.read(cx).sessions_open(cx))
        .collect()
}

/// Have every session hear what is being done to its checkout now.
fn tell(cx: &mut App) {
    for (_, session) in sessions(cx) {
        session.update(cx, |session, cx| session.hear_of_checkout(cx));
    }
}

#[cfg(test)]
mod tests;
