//! The page's chips for what its agent offers: the model, the effort and the
//! fast switch, read from what a session of that agent last said; and the
//! strip's Plan switch and Permissions level. What is picked here is set on
//! the session before its first prompt.

use super::ChatPane;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement, SharedString,
    Styled, div,
};
use onehand_core::acp::Role;
use onehand_core::chat::Permissions;
use onehand_ui::Named as _;
use onehand_ui::Paint;
use onehand_ui::Quiet as _;
use onehand_ui::Short as _;
use onehand_ui::ShortIcon as _;
use std::path::Path;

/// A group's choices as a chip draws them: its id, the label over its menu,
/// each value with its label, the one in force, and which way it stands where
/// it is a switch.
#[derive(Clone)]
struct Group {
    id: String,
    name: String,
    choices: Vec<(String, String)>,
    current: Option<String>,
    switch: Option<onehand_core::acp::Switch>,
}

impl Group {
    /// The words of the choice in force, else the group's own.
    fn label(&self) -> String {
        (self.current.as_ref())
            .and_then(|value| self.choices.iter().find(|(v, _)| v == value))
            .map_or_else(|| self.name.clone(), |(_, label)| label.clone())
    }
}

/// Where a group's chip stands on the page's row, by how much it is needed
/// there: the one standing last is the first left out.
fn place(role: Role) -> usize {
    match role {
        Role::Model => 0,
        Role::Effort => 1,
        Role::Fast => 2,
    }
}

impl ChatPane {
    /// The chips for `agent`'s offer on the page of `root`: one muted line
    /// while nothing is known of it yet. Short of room they go one by one,
    /// the least needed first, each whole or not at all; the first is down
    /// to its mark before it goes, and its menu holds what the rest do.
    pub(super) fn page_options(
        &self,
        root: &Path,
        agent: &str,
        cx: &mut Context<Self>,
    ) -> Option<onehand_ui::FitRow> {
        let field = self.composer.read(cx).state.focus_handle(cx);
        let row = onehand_ui::fit_row("page-options", field);
        let Some(facts) = crate::state::Shared::global(cx)
            .settings
            .facts_of(agent)
            .cloned()
        else {
            return Some(
                row.part(
                    div()
                        .debug_selector(|| "page-agent-default".into())
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(cx.palette().muted_foreground)
                        .child("Agent's default"),
                ),
            );
        };
        let picks = self.page_picks(root);
        let picked = |id: &str| picks.iter().find(|(g, _)| g == id).map(|(_, v)| v.clone());
        let mut offered: Vec<(usize, Group)> = (facts.options.iter())
            .filter_map(|option| {
                let role = option.role()?;
                let current = picked(&option.id).or_else(|| option.current.clone());
                let switch = match role {
                    Role::Fast => Some(
                        onehand_core::acp::ConfigOption {
                            current: current.clone(),
                            ..option.clone()
                        }
                        .switch()?,
                    ),
                    Role::Model | Role::Effort => None,
                };
                let group = Group {
                    id: option.id.clone(),
                    name: option.name.clone(),
                    choices: (option.choices.iter())
                        .map(|c| (c.value.clone(), c.name.clone()))
                        .collect(),
                    current,
                    switch,
                };
                Some((place(role), group))
            })
            .collect();
        offered.sort_by_key(|(place, _)| *place);
        let groups: Vec<Group> = offered.into_iter().map(|(_, group)| group).collect();
        if groups.is_empty() {
            return None;
        }
        let row = groups
            .iter()
            .enumerate()
            .fold(row, |row, (i, group)| match (&group.switch, i) {
                (Some(switch), _) => row.part(self.fast_chip(root, &group.id, switch.clone(), cx)),
                (None, 0) => row.part_or(
                    self.group_chip(root, group, groups.clone(), cx),
                    self.group_mark(root, group, groups.clone(), cx),
                ),
                (None, _) => row.part(self.group_chip(root, group, vec![group.clone()], cx)),
            });
        Some(row)
    }

    /// What the chips for `agent` on `root`'s page show, as picks: each
    /// group's value picked here, else the one the agent last had in force,
    /// where it is one of its choices. The model first, since what else is
    /// offered may follow it.
    pub(super) fn page_shown_picks(
        &self,
        root: &Path,
        agent: &str,
        cx: &App,
    ) -> Vec<(String, String)> {
        let Some(facts) = crate::state::Shared::global(cx).settings.facts_of(agent) else {
            return Vec::new();
        };
        let picks = self.page_picks(root);
        let picked = |id: &str| picks.iter().find(|(g, _)| g == id).map(|(_, v)| v.clone());
        let mut shown: Vec<(String, String)> = Vec::new();
        for option in &facts.options {
            let role = option.role();
            if role.is_none() {
                continue;
            }
            let value = picked(&option.id).or_else(|| option.current.clone());
            let offered = value.filter(|value| option.choices.iter().any(|c| &c.value == value));
            if let Some(value) = offered {
                let pick = (option.id.clone(), value);
                match role {
                    Some(Role::Model) => shown.insert(0, pick),
                    Some(Role::Effort | Role::Fast) | None => shown.push(pick),
                }
            }
        }
        shown
    }

    /// A picker naming `group`'s choice in force, over the choices of `offers`.
    fn group_chip(
        &self,
        root: &Path,
        group: &Group,
        offers: Vec<Group>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = format!("page-group-{}", group.id);
        let trigger = onehand_ui::picker(
            SharedString::from(format!("{id}-trigger")),
            group.label(),
            false,
            onehand_ui::ControlSize::Short,
            cx,
        );
        offers_menu(id, trigger, root, offers, cx)
    }

    /// [`Self::group_chip`] as its mark alone, where its words do not fit.
    fn group_mark(
        &self,
        root: &Path,
        group: &Group,
        offers: Vec<Group>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = format!("page-group-{}-mark", group.id);
        let trigger = crate::controls::action(SharedString::from(format!("{id}-trigger")))
            .quiet_icon(false, cx)
            .short_icon()
            .icon(onehand_ui::Icon::Settings2)
            .named(format!("{}: {}", group.name, group.label()));
        offers_menu(id, trigger, root, offers, cx)
    }

    /// The fast switch: its bolt, lit while on, a press flipping it.
    fn fast_chip(
        &self,
        root: &Path,
        id: &str,
        switch: onehand_core::acp::Switch,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (pane, at, gid) = (cx.entity().downgrade(), root.to_path_buf(), id.to_string());
        crate::controls::action("page-fast")
            .short_icon()
            .quiet(cx)
            .icon(crate::chat::composer::bolt(switch.on, cx))
            .tooltip("Fast")
            .debug_selector(|| "page-fast".into())
            .on_click(move |_, _, cx: &mut App| {
                let _ = pane.update(cx, |pane: &mut Self, cx| {
                    pane.pick_on_page(&at, &gid, switch.flip_to.clone(), cx);
                });
            })
            .into_any_element()
    }
}

/// `trigger` opening the choices of `offers`, each group under its name, a
/// press setting that one on `root`'s page.
fn offers_menu(
    id: String,
    trigger: onehand_ui::Action,
    root: &Path,
    offers: Vec<Group>,
    cx: &mut Context<ChatPane>,
) -> AnyElement {
    let (pane, at) = (cx.entity().downgrade(), root.to_path_buf());
    super::page_draft::page_menu(SharedString::from(id), trigger, true, move |menu, _, _| {
        // Longer than a small window is tall, with every group in it.
        let menu = menu.scrollable(true);
        offers.iter().enumerate().fold(menu, |menu, (i, group)| {
            let menu = match i {
                0 => menu,
                _ => menu.separator(),
            };
            let menu = menu.item(crate::controls::menu_label(group.name.clone()));
            group.choices.iter().fold(menu, |menu, (value, label)| {
                let (pane, at, gid, value) =
                    (pane.clone(), at.clone(), group.id.clone(), value.clone());
                menu.item(
                    crate::controls::menu_item(label.clone())
                        .checked(group.current.as_ref() == Some(&value))
                        .on_click(move |_, _, cx: &mut App| {
                            let _ = pane.update(cx, |pane: &mut ChatPane, cx| {
                                pane.pick_on_page(&at, &gid, value.clone(), cx);
                            });
                        }),
                )
            })
        })
    })
    .into_any_element()
}

impl ChatPane {
    /// The page's *Plan* switch, for an agent with one: a check and the
    /// selected step while on, a press flipping it.
    pub(super) fn page_plan_chip(&self, root: &Path, cx: &mut Context<Self>) -> Option<AnyElement> {
        let agent = self.page_agent(root, cx)?;
        let agents = &crate::state::Shared::global(cx).settings.agents;
        onehand_core::config::native_of(agents, &agent)?;
        let on = self.page_plan();
        let pane = cx.entity().downgrade();
        Some(
            crate::controls::action("page-plan")
                .secondary()
                .short()
                .selected(on)
                .when(on, |chip| {
                    chip.icon(onehand_ui::glyph(onehand_ui::Icon::Check))
                })
                .label("Plan")
                .tooltip(match on {
                    true => "Plan is on: the agent plans before it changes anything",
                    false => "Plan is off. Press to have the agent plan before it changes anything",
                })
                .debug_selector(|| "page-plan".into())
                .on_click(move |_, _, cx: &mut App| {
                    let _ = pane.update(cx, |pane: &mut Self, cx| pane.set_page_plan(!on, cx));
                })
                .into_any_element(),
        )
    }

    /// The level a session sent from `root`'s page answers its cards at: the
    /// project's default; *Manual* on a host's page, whose host answers the
    /// folder's cards itself (its chip is the host's switch).
    pub(super) fn page_permissions(
        &self,
        root: &Path,
        cx: &App,
    ) -> onehand_core::chat::Permissions {
        match self.empty.as_ref().filter(|project| project.host.is_some()) {
            None => crate::projects::of(root, cx)
                .map(|project| project.permissions)
                .unwrap_or_default(),
            Some(project) => Permissions::of_host_switch(project.bypass == Some(true)),
        }
    }

    /// The page's *Permissions* chip: on this machine, the project's default;
    /// on a host, the host's own answering of the folder's cards, once the
    /// host has said how it stands.
    pub(super) fn page_permissions_chip(
        &self,
        root: &Path,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let project = self.empty.as_ref()?;
        let (level, choices, heading) = match &project.host {
            None => (
                self.page_permissions(root, cx),
                &Permissions::ALL[..],
                "Permissions, this project's default".to_string(),
            ),
            Some(host) => (
                host_permissions(project.bypass)?,
                &Permissions::ON_A_HOST[..],
                format!("Permissions, this folder on {host}"),
            ),
        };
        let on_host = project.host.is_some();
        // What each level means on the agent the page starts; on a host, what
        // the host does with the folder's cards.
        let native = match on_host {
            true => None,
            false => self.page_agent(root, cx).and_then(|agent| {
                let agents = &crate::state::Shared::global(cx).settings.agents;
                onehand_core::config::native_of(agents, &agent)
            }),
        };
        let at = root.to_path_buf();
        let pane = cx.entity().downgrade();
        let choices = choices.to_vec();
        let chip = super::page_draft::page_menu(
            "page-permissions",
            onehand_ui::picker(
                "page-permissions-trigger",
                format!("Permissions: {}", level.label()),
                false,
                onehand_ui::ControlSize::Short,
                cx,
            ),
            false,
            move |mut menu, _, _| {
                menu = menu.item(crate::controls::menu_label(heading.clone()));
                for choice in &choices {
                    let (at, pane, choice) = (at.clone(), pane.clone(), *choice);
                    menu = menu.item(
                        crate::controls::menu_item(format!(
                            "{} · {}",
                            choice.label(),
                            choice.means(native)
                        ))
                        .checked(choice == level)
                        .on_click(move |_, window, cx: &mut App| match on_host {
                            // The host keeps the folder's switch.
                            true => {
                                let _ = pane.update(cx, |pane: &mut Self, cx| {
                                    pane.set_host_bypass(choice == Permissions::Bypass, window, cx)
                                });
                            }
                            false => crate::projects::set_permissions(&at, choice, cx),
                        }),
                    );
                }
                menu
            },
        )
        // Its menu opens from its right edge, so it stays over the page rather
        // than running past the pane.
        .anchor(gpui::Anchor::TopRight)
        .into_any_element();
        // At the strip's end, on whichever line it stands when the strip wraps.
        Some(
            div()
                .flex()
                .min_w_0()
                .ml_auto()
                .child(chip)
                .into_any_element(),
        )
    }
}

/// The host's switch for a folder as a level; none until the host has said.
pub(super) fn host_permissions(bypass: Option<bool>) -> Option<Permissions> {
    bypass.map(Permissions::of_host_switch)
}
