use super::details::{compact, component_chips, counted, note, open_details, tally};
use super::{ONE_AT_A_TIME, PluginsView};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, ClipboardItem, Context, Entity, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement as _, Styled,
    Window, div,
};
use gpui_component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use onehand_core::claude_plugins::cli::{self, Available, Catalog, Change, Plugin, Scope, Verb};
use onehand_ui::ShortIcon as _;
use onehand_ui::Works as _;
use std::rc::Rc;

/// A row's menu, built when it opens: the one its ••• and its right-click share.
type RowMenu = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme, Icon, IconName, StyledExt};
use onehand_ui::Locked as _;
use onehand_ui::Named as _;
use onehand_ui::Quiet as _;
use onehand_ui::Short as _;
use onehand_ui::{Refuses as _, action, menu_below, menu_item, menu_row, status_ink};
use onehand_workbench::Ask;

impl PluginsView {
    /// One installed plugin.
    ///
    /// Its name, then a quieter line saying where it came from and where it
    /// is installed, then what it carries — one neutral chip per kind, *hooks*
    /// among them: what a plugin carries is a fact, not a state. The version is
    /// in the monospace face, a commit cut to the seven characters a person
    /// reads with the whole of it on hover.
    ///
    /// **The switch is "on in this project", and it writes to Local** — this
    /// project on this machine, the one file that reaches nobody else. The
    /// other two scopes each reach somebody else, so they are in the ••• menu,
    /// chosen on purpose rather than hit on the way past.
    ///
    /// The whole row opens the plugin's details and is a tab stop: Enter
    /// opens, Space flips the switch. The switch, the update chip and the menu
    /// keep their presses to themselves, so reaching for one never opens the
    /// details as well.
    #[expect(
        clippy::disallowed_methods,
        reason = "a plugin row and its controls, made by hand, which no shared builder draws"
    )]
    pub(super) fn installed_row(
        &self,
        i: usize,
        plugin: &Plugin,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (muted, ring, hover) = (theme.muted_foreground, theme.ring, theme.list_hover);
        let on_here = plugin.in_force(Scope::Local);
        let busy = self.drive.busy().is_some();
        let here = plugin.flip(Scope::Local);

        // Always drawn: whether it is on here is a state, which is content.
        // While another change runs it refuses, its tooltip saying why.
        let switch = onehand_ui::toggle(("plugin-on", i), on_here)
            .locked(busy)
            .tooltip(match (busy, on_here) {
                (true, _) => ONE_AT_A_TIME,
                (false, true) => "On in this project; turn it off on this machine only",
                (false, false) => "Off in this project; turn it on on this machine only",
            })
            .on_click({
                let here = here.clone();
                cx.listener(move |view, _: &bool, _, cx| view.change(here.clone(), cx))
            });

        let trigger = action(SharedString::from(format!(
            "plugin-menu-button-{}",
            plugin.id
        )))
        .quiet_icon(false, cx)
        .short_icon()
        .icon(Icon::new(IconName::Ellipsis))
        .named("Where it is on, and removing it")
        .refuses(busy.then_some(ONE_AT_A_TIME));
        let (menu, context) = self.row_menu(plugin, trigger, cx);

        // The version: monospace, a commit cut to seven characters with what
        // is known of it on hover.
        let version = plugin.version.clone().map(|version| {
            let shown = if cli::is_hash(&version) {
                version[..7].to_string()
            } else {
                version.clone()
            };
            // On hover, the whole commit it came from where the install record
            // names one, else whatever was cut from the label.
            let full = plugin
                .commit
                .clone()
                .or_else(|| (shown != version).then(|| version.clone()));
            div()
                .id(("plugin-version", i))
                .flex_none()
                .text_size(onehand_ui::tokens::CODE_TEXT)
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(onehand_ui::meta_ink(cx))
                .child(shown)
                .when_some(full, |v, full| {
                    v.tooltip(onehand_ui::tip(move |window, cx| {
                        Tooltip::new(full.clone()).build(window, cx)
                    }))
                })
        });
        let update = plugin.update.clone().map(|update| {
            // To the scope whose copy is behind, which is not always the
            // first a plugin is installed at.
            let change = Change {
                id: plugin.id.clone(),
                scope: update.scope,
                verb: Verb::Update,
            };
            let running = self.running(&change);
            (
                running,
                action(("plugin-update", i))
                    .short()
                    .quiet(cx)
                    .label(format!("Update {}", update.to))
                    .works(("plugin-update", i), running, cx)
                    .refuses(busy.then_some(ONE_AT_A_TIME))
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        view.change(change.clone(), cx)
                    })),
            )
        });
        // An update still running keeps its spinner in sight with the pointer
        // away.
        let updating = update.as_ref().is_some_and(|(running, _)| *running);
        let update = update.map(|(_, update)| update);

        let scopes = plugin
            .installed
            .iter()
            .map(|scope| scope.label())
            .collect::<Vec<_>>()
            .join(", ");
        let origin = div()
            .h_flex()
            .items_center()
            .gap_1()
            .text_xs()
            .text_color(muted)
            .child(format!("{} · {scopes}", plugin.marketplace()))
            .when(plugin.official(), |line| line.child("· Official"))
            // Muted, as the line is: a fact about where it is decided, not a
            // warning.
            .when(plugin.decided_elsewhere(), |line| {
                line.child("· set elsewhere")
            });

        let chips = component_chips(plugin, cx);
        let handle = self.rows.get(&plugin.id).cloned();
        let slot_focus = handle.clone();
        let open = plugin.clone();
        let key_plugin = plugin.clone();
        let key_flip = here;

        let group = SharedString::from(format!("plugin-row-group-{}", plugin.id));
        div()
            .id(SharedString::from(format!("plugin-row-{}", plugin.id)))
            .group(group.clone())
            .when_some(handle, |row, handle| row.track_focus(&handle))
            .v_flex()
            .gap_1()
            .w_full()
            .px_2()
            .py_2()
            .border_1()
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .hover(|row| row.bg(hover))
            .focus_visible(|row| row.border_color(ring))
            .on_click(move |_, window, cx| open_details(&open, window, cx))
            .on_action(move |_: &crate::PluginOpen, window, cx| {
                open_details(&key_plugin, window, cx)
            })
            .on_action(cx.listener(move |view, _: &crate::PluginFlip, _, cx| {
                view.change(key_flip.clone(), cx)
            }))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    // Its name in full ink whether on or off: off is a state
                    // the switch says, not a reason to read it less.
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(onehand_ui::tokens::CHROME_TEXT)
                            .child(plugin.name().to_string()),
                    )
                    .children(version)
                    .child(
                        // The controls keep their presses: without this, the
                        // press that flips the switch also opens the details.
                        // The row's actions show while it is pointed at or
                        // the keyboard is on it; the switch, a state, always.
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                onehand_ui::hover_slot(
                                    group,
                                    updating,
                                    div()
                                        .h_flex()
                                        .items_center()
                                        .gap_1()
                                        .children(update)
                                        .child(menu),
                                )
                                .when_some(slot_focus, |slot, focus| slot.focus(&focus)),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .when(!busy, |d| d.cursor_pointer())
                                    .child(switch),
                            ),
                    ),
            )
            .child(origin)
            .children(chips)
            // Refused while another change runs, as the ••• is: an empty
            // menu is one the library does not open.
            .context_menu(move |menu, window, cx| match busy {
                true => menu,
                false => context(menu, window, cx),
            })
            .into_any_element()
    }

    /// The ••• menu on an installed row, in five groups — where it lives,
    /// its version, where it applies, its files, and removing it — each
    /// separated from the next, with anything that does not apply to this
    /// plugin left out rather than drawn refusing; and the same menu for a
    /// right-click on the row, so the two never offer different things.
    fn row_menu(
        &self,
        plugin: &Plugin,
        trigger: gpui_component::button::Button,
        cx: &mut Context<Self>,
    ) -> (gpui_component::popover::Popover, RowMenu) {
        // Named by what it acts on, so a menu held open across a re-list is
        // one for this plugin and never for whichever row took its place.
        let menu_id = SharedString::from(format!("plugin-menu-{}", plugin.id));
        let plugin = plugin.clone();
        let view = cx.entity();
        let ask = self.ask.clone();
        let build = Rc::new(
            move |menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>| {
                let danger = status_ink(cx).danger;
                let mut groups: Vec<Vec<PopupMenuItem>> = Vec::new();

                // Where it lives.
                let mut about = Vec::new();
                if let Some(url) = plugin.inventory.repository.clone() {
                    about.push(
                        menu_item("Open repository")
                            .on_click(move |_, _, cx: &mut App| cx.open_url(&url)),
                    );
                }
                if let Some(path) = plugin.inventory.changelog.clone() {
                    let ask = ask.clone();
                    about.push(menu_item("View changelog").on_click(
                        move |_, window: &mut Window, cx: &mut App| {
                            ask(&Ask::OpenFile(&path), window, cx)
                        },
                    ));
                }
                groups.push(about);

                // Its version. *Update to* only where a newer one is known;
                // *Check for updates* always, since fetching the catalog is how
                // one becomes known.
                let mut version = Vec::new();
                if let Some(update) = &plugin.update {
                    let to = if cli::is_hash(&update.to) || update.to.starts_with('v') {
                        update.to.clone()
                    } else {
                        format!("v{}", update.to)
                    };
                    let update = Change {
                        id: plugin.id.clone(),
                        scope: update.scope,
                        verb: Verb::Update,
                    };
                    version.push(menu_item(format!("Update to {to}")).on_click(act(&view, update)));
                }
                // The scope is not read for a catalog fetch; any install's will do.
                let check = Change {
                    id: plugin.id.clone(),
                    scope: plugin.installed[0],
                    verb: Verb::CheckUpdates,
                };
                version.push(menu_item("Check for updates").on_click(act(&view, check)));
                groups.push(version);

                // Its files.
                let mut files = Vec::new();
                if let Some(path) = plugin.install_path.clone() {
                    files.push(
                        menu_item("Open install folder")
                            .on_click(move |_, _, cx: &mut App| cx.open_with_system(&path)),
                    );
                }
                let id = plugin.id.clone();
                files.push(
                    menu_item("Copy plugin ID").on_click(move |_, _, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(id.clone()));
                    }),
                );

                // Removing it: last, in the danger ink, and asked about first.
                let removes: Vec<PopupMenuItem> = plugin
                    .installed
                    .iter()
                    .map(|scope| {
                        let label = if plugin.installed.len() > 1 {
                            format!("Uninstall from {}…", scope.label())
                        } else {
                            "Uninstall…".to_string()
                        };
                        let (view, plugin, scope) = (view.clone(), plugin.clone(), *scope);
                        menu_row(move |_, _| div().text_color(danger).child(label.clone()))
                            .on_click(move |_, window: &mut Window, cx: &mut App| {
                                confirm_uninstall(&view, &plugin, scope, window, cx)
                            })
                    })
                    .collect();

                let mut menu = menu;
                let mut first = true;
                let mut divide = |menu: PopupMenu| {
                    let menu = if first { menu } else { menu.separator() };
                    first = false;
                    menu
                };
                for group in groups.into_iter().filter(|group| !group.is_empty()) {
                    menu = group.into_iter().fold(divide(menu), PopupMenu::item);
                }

                // Where it applies, as two submenus. *Change scope* only for a
                // plugin installed at one scope: installed at two, which of them
                // moves is a question the menu cannot ask.
                menu = divide(menu);
                if plugin.installed.len() == 1 {
                    let (plugin, view, from) = (plugin.clone(), view.clone(), plugin.installed[0]);
                    menu = menu.submenu("Change scope", window, cx, move |menu, _, _| {
                        Scope::ALL.into_iter().fold(menu, |menu, to| {
                            let item = menu_item(to.reach()).checked(to == from);
                            menu.item(if to == from {
                                item
                            } else {
                                item.on_click(act(
                                    &view,
                                    Change {
                                        id: plugin.id.clone(),
                                        scope: to,
                                        verb: Verb::Move(from),
                                    },
                                ))
                            })
                        })
                    });
                }
                let (on_for, view_on) = (plugin.clone(), view.clone());
                menu = menu.submenu("Turn on for", window, cx, move |menu, _, _| {
                    Scope::ALL
                        .into_iter()
                        .filter(|scope| on_for.reaches(*scope))
                        .fold(menu, |menu, scope| {
                            let from = match on_for.source(scope) {
                                Some(source) if source != scope => {
                                    format!(" · from {}", source.label())
                                }
                                _ => String::new(),
                            };
                            menu.item(
                                menu_item(format!("{}{from}", scope.reach()))
                                    .checked(on_for.in_force(scope))
                                    .on_click(act(&view_on, on_for.flip(scope))),
                            )
                        })
                });

                menu = files.into_iter().fold(divide(menu), PopupMenu::item);
                removes.into_iter().fold(divide(menu), PopupMenu::item)
            },
        );
        let context = build.clone();
        (
            menu_below(menu_id, trigger, move |menu, window, cx| {
                build(menu, window, cx)
            }),
            Rc::new(
                move |menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>| {
                    context(menu, window, cx)
                },
            ),
        )
    }

    /// One plugin the marketplaces offer.
    ///
    /// **Its control follows what is already true of it here**: *Installed*
    /// where it is installed and on, *Enable* where it is installed and off —
    /// which turns it on on this machine, as the installed row's switch does —
    /// and *Install ▾* otherwise. The last is split: the press installs at the
    /// scope used last, the caret picks another and installs there, so the
    /// choice is made at the moment of installing rather than by a control
    /// above the list that has to be remembered.
    pub(super) fn available_row(
        &self,
        i: usize,
        plugin: &Available,
        catalog: &Catalog,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (muted, ring) = (cx.theme().muted_foreground, cx.theme().ring);
        let busy = self.drive.busy().is_some();
        let installed = catalog.installed.iter().find(|p| p.id == plugin.id);
        // A change still running on this row keeps its spinner in sight with
        // the pointer away.
        let running = match installed {
            Some(have) => self.running(&have.flip(Scope::Local)),
            None => Scope::ALL.into_iter().any(|at| {
                self.running(&Change {
                    id: plugin.id.clone(),
                    scope: at,
                    verb: Verb::Install,
                })
            }),
        };
        let control = match installed {
            Some(have) if have.in_force(Scope::Local) => note("Installed", cx),
            Some(have) => {
                let enable = have.flip(Scope::Local);
                action(("plugin-enable", i))
                    .short()
                    .quiet(cx)
                    .label("Enable")
                    .tooltip("Installed but off here; turn it on on this machine only")
                    .works(("plugin-enable", i), running, cx)
                    .refuses(busy.then_some(ONE_AT_A_TIME))
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        view.change(enable.clone(), cx)
                    }))
                    .into_any_element()
            }
            None => self.install_split(i, plugin, running, cx),
        };

        // Official and the count, and nothing else: which marketplace it is
        // from is the chip above the list.
        let meta: Vec<AnyElement> = [
            plugin
                .official()
                .then(|| div().child("Official").into_any_element()),
            plugin.install_count.map(|count| {
                div()
                    .child(format!("{} installs", compact(count)))
                    .into_any_element()
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        let meta = (!meta.is_empty()).then(|| {
            let mut line = div()
                .h_flex()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(muted);
            for (n, part) in meta.into_iter().enumerate() {
                if n > 0 {
                    line = line.child("·");
                }
                line = line.child(part);
            }
            line
        });

        // *Installed* is a fact, always drawn; *Enable* and *Install* are the
        // row's actions, shown while it is pointed at, the keyboard is on it
        // or one of them runs. The row is a tab stop, so the keyboard reaches
        // them.
        let shown = running || installed.is_some_and(|have| have.in_force(Scope::Local));
        let group = SharedString::from(format!("plugin-available-{i}"));
        let focus = self.offered.get(i).cloned();
        let slot = onehand_ui::hover_slot(group.clone(), shown, control)
            .when_some(focus.clone(), |slot, focus| slot.focus(&focus));
        div()
            .id(SharedString::from(format!("plugin-offered-{}", plugin.id)))
            .group(group)
            .when_some(focus, |row, focus| row.track_focus(&focus))
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(|row| row.border_color(ring))
            .v_flex()
            .w_full()
            .min_w_0()
            .px_2()
            .py_2()
            .gap_1()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(onehand_ui::tokens::CHROME_TEXT)
                            .child(plugin.name.clone()),
                    )
                    .child(slot),
            )
            // Two lines, then an ellipsis. Clipped as well as clamped: a
            // description can hold a word with nowhere to break — a URL — and
            // unclipped that ran past the panel's edge.
            .when(!plugin.description.is_empty(), |row| {
                row.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .overflow_hidden()
                        .text_size(onehand_ui::tokens::CHROME_TEXT)
                        .text_color(muted)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(plugin.description.clone()),
                )
            })
            .children(meta)
            .into_any_element()
    }

    /// *Install ▾*: the press installs at the scope used last, the caret
    /// installs at another and makes it the one used next.
    fn install_split(
        &self,
        i: usize,
        plugin: &Available,
        running: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scope = self.drive.install_scope();
        let busy = self.drive.busy().is_some();
        let install = Change {
            id: plugin.id.clone(),
            scope,
            verb: Verb::Install,
        };
        let main = action(("plugin-install", i))
            .short()
            .quiet(cx)
            .label("Install")
            .tooltip(format!("Install for: {}", scope.meaning()))
            .works(("plugin-install", i), running, cx)
            .refuses(busy.then_some(ONE_AT_A_TIME))
            .on_click(
                cx.listener(move |view, _: &ClickEvent, _, cx| view.change(install.clone(), cx)),
            );
        let caret = action(SharedString::from(format!(
            "plugin-install-scope-{}",
            plugin.id
        )))
        .short_icon()
        .quiet_icon(false, cx)
        .icon(Icon::new(IconName::ChevronDown))
        .named("Install for…")
        .refuses(busy.then_some(ONE_AT_A_TIME));
        let (id, view) = (plugin.id.clone(), cx.entity());
        let menu = menu_below(
            SharedString::from(format!("plugin-install-menu-{}", plugin.id)),
            caret,
            move |menu, _, _| {
                Scope::ALL.into_iter().fold(
                    menu.item(onehand_ui::menu_label("Install for")),
                    |menu, at| {
                        let (id, view) = (id.clone(), view.clone());
                        menu.item(menu_item(at.reach()).checked(at == scope).on_click(
                            move |_, _, cx: &mut App| {
                                view.update(cx, |view, cx| {
                                    view.change(
                                        Change {
                                            id: id.clone(),
                                            scope: at,
                                            verb: Verb::Install,
                                        },
                                        cx,
                                    )
                                })
                            },
                        ))
                    },
                )
            },
        );
        div()
            .h_flex()
            .flex_none()
            .gap_0p5()
            .child(main)
            .child(menu)
            .into_any_element()
    }
}

/// A menu row's press that makes `change`.
fn act(
    view: &Entity<PluginsView>,
    change: Change,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let view = view.clone();
    move |_, _, cx| view.update(cx, |view, cx| view.change(change.clone(), cx))
}

/// Ask before uninstalling, naming who loses it and what goes with it.
///
/// A dialog rather than an armed second press, for the reason the app's other
/// removal asks this way: an armed control looks like one that did nothing.
/// The plugin's saved data is kept (`--keep-data`), and it says so.
fn confirm_uninstall(
    view: &Entity<PluginsView>,
    plugin: &Plugin,
    scope: Scope,
    window: &mut Window,
    cx: &mut App,
) {
    let inventory = &plugin.inventory;
    let parts: Vec<String> = tally(inventory, "MCP server", "MCP servers")
        .into_iter()
        .chain(
            (!inventory.hooks.is_empty()).then(|| counted(inventory.hooks.len(), "hook", "hooks")),
        )
        .collect();
    // A folder past the walk's bound was not read to the end, so the counts
    // are a floor and are said as one.
    let at_least = if inventory.cut { "At least " } else { "" };
    let losing = if parts.is_empty() {
        String::new()
    } else {
        format!(
            " {at_least}{} will no longer be available.",
            parts.join(", ")
        )
    };
    let description = format!(
        "{} is removed from {} ({}).{losing} Its saved data is kept.",
        plugin.name(),
        scope.label(),
        scope.reach().to_lowercase(),
    );
    let title = format!("Uninstall {}?", plugin.name());
    let change = Change {
        id: plugin.id.clone(),
        scope,
        verb: Verb::Uninstall,
    };
    onehand_ui::confirm_on(
        view.clone(),
        onehand_ui::Confirm {
            id: "plugin-uninstall",
            title: title.into(),
            description: description.into(),
            act: "Uninstall",
            ..Default::default()
        },
        window,
        cx,
        move |view, _, cx| view.change(change.clone(), cx),
    );
}
