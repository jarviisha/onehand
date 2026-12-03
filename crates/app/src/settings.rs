//! Settings: appearance, this workspace, the agent menu, the connections,
//! the keymap.
//!
//! A page in the agent pane, opened by its rail row and its key, and left the
//! way every page is left.

use crate::shell::Shell;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Div, Entity, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement as _, Styled, Window, div,
};
use onehand_core::config::{AgentSpec, Preset};
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::kit::input::InputState;

mod agents;
pub(crate) mod hosts;
mod pages;
mod projects;
mod telegram;
use agents::agents_page;
pub use agents::draft_after_promote;
pub(crate) use agents::kind_about;
pub use hosts::HostDraft;
use hosts::hosts_page;
use pages::{appearance_page, connections_page, workspace_page};
use projects::projects_page;
pub(crate) use projects::{BUILD_HOSTS_SHOWN, offered as offered_projects, shown as shown_project};
pub use telegram::TelegramDraft;

/// The add/edit form's fields. `editing` is `Some(i)` when an existing agent is
/// being changed and `None` when a new one is being added, so one form serves
/// both without a second "mode" flag to keep in step with it.
pub struct AgentDraft {
    pub editing: Option<usize>,
    /// The built-in agent this is, or `None` for one written out in full.
    pub kind: Option<Preset>,
    pub name: Entity<InputState>,
    pub command: Entity<InputState>,
    pub args: Entity<InputState>,
    pub env: Entity<InputState>,
    /// The adapter version of the entry being edited, which the form has no
    /// field for and so must not drop.
    version: Option<String>,
}

impl AgentDraft {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        let mut draft = Self {
            editing: None,
            kind: None,
            name: cx.new(|cx| InputState::new(window, cx)),
            command: cx.new(|cx| InputState::new(window, cx).placeholder("gemini")),
            args: cx.new(|cx| InputState::new(window, cx).placeholder("--experimental-acp")),
            env: cx.new(|cx| InputState::new(window, cx)),
            version: None,
        };
        draft.set_kind(Some(Preset::ClaudeCode), window, cx);
        draft
    }

    /// Make the form describe `kind`, its placeholders included: an example
    /// written for one agent reads as wrong under another's name.
    pub fn set_kind(&mut self, kind: Option<Preset>, window: &mut Window, cx: &mut App) {
        self.kind = kind;
        let (name, env) = match kind.map(Preset::info) {
            Some(info) => (
                info.shown_name.to_string(),
                format!("{}=~/.{}-work", info.account_var, info.binary),
            ),
            None => ("Gemini".to_string(), "NAME=value".to_string()),
        };
        for (field, hint) in [(&self.name, name), (&self.env, env)] {
            field.update(cx, |s, cx| s.set_placeholder(hint, window, cx));
        }
    }

    /// Load an existing agent into the form for editing.
    pub fn load(&mut self, idx: usize, spec: &AgentSpec, window: &mut Window, cx: &mut App) {
        self.editing = Some(idx);
        self.set_kind(spec.preset(), window, cx);
        self.version = spec.version.clone();
        let env = spec
            .env
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>();
        for (field, value) in [
            (&self.name, spec.name.clone()),
            (&self.command, spec.command.clone()),
            (&self.args, spec.args_line()),
            (&self.env, onehand_core::config::join_args(&env)),
        ] {
            field.update(cx, |s, cx| s.set_value(value, window, cx));
        }
    }

    /// Clear the form back to "adding a new agent".
    pub fn clear(&mut self, window: &mut Window, cx: &mut App) {
        self.editing = None;
        self.set_kind(Some(Preset::ClaudeCode), window, cx);
        self.version = None;
        for field in [&self.name, &self.command, &self.args, &self.env] {
            field.update(cx, |s, cx| s.set_value("", window, cx));
        }
    }

    /// The spec this form describes, or why it cannot be saved yet: the
    /// sentence Save refuses with.
    pub fn to_spec(&self, cx: &App) -> Result<AgentSpec, &'static str> {
        let value = |field: &Entity<InputState>| field.read(cx).value().to_string();
        // Every other entry's name: the one being edited may keep its own.
        let taken = crate::state::Shared::global(cx)
            .settings
            .agents
            .iter()
            .enumerate()
            .filter(|(at, _)| Some(*at) != self.editing)
            .map(|(_, spec)| spec.name.as_str())
            .collect::<Vec<_>>();
        draft_spec(
            self.kind,
            &value(&self.name),
            &value(&self.command),
            &value(&self.args),
            &value(&self.env),
            self.version.clone(),
            &taken,
        )
    }
}

/// The agent a form's fields describe, or the sentence Save refuses with.
///
/// A built-in agent needs a name; one written out in full needs its command
/// too. The name must be none of `taken`, since sessions, runs and archives
/// find an agent by its name. The environment is one line of `NAME=value` words through core's
/// argument parser, paired with `join_args` on the way in, so a value holding
/// a space survives being edited; each word splits at its first `=`.
fn draft_spec(
    kind: Option<Preset>,
    name: &str,
    command: &str,
    args: &str,
    env: &str,
    version: Option<String>,
    taken: &[&str],
) -> Result<AgentSpec, &'static str> {
    let (name, command) = (name.trim().to_string(), command.trim().to_string());
    if taken.contains(&name.as_str()) {
        return Err("Another agent has that name");
    }
    if name.is_empty() && kind.is_some() {
        return Err("Name it first");
    }
    if name.is_empty() || (command.is_empty() && kind.is_none()) {
        return Err("Name it and give its command first");
    }
    let env = onehand_core::config::split_args(env)
        .into_iter()
        .map(|word| {
            word.split_once('=')
                .filter(|(key, _)| !key.is_empty())
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .ok_or("Write each variable as NAME=value")
        })
        .collect::<Result<_, _>>()?;
    Ok(match kind {
        Some(preset) => AgentSpec {
            name,
            preset: Some(preset.into()),
            version,
            env,
            ..Default::default()
        },
        None => AgentSpec {
            name,
            command,
            args: onehand_core::config::split_args(args),
            env,
            ..Default::default()
        },
    })
}

/// What deleting an agent does to a form left open on one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DraftShift {
    /// The form is about an agent the deletion did not move.
    Keep,
    /// The agent being edited is the one that went.
    Clear,
    /// The form's agent slid down into the hole above it.
    MoveTo(usize),
}

/// Where a form open on `editing` belongs once the agent at `removed` is gone.
///
/// `AgentDraft::editing` is a *position* in the agent list, and deleting shifts
/// every position after the one removed. Left alone, a form opened on the third
/// agent while the first is deleted goes on pointing at index 2 -- a different
/// agent now, which Save then overwrites. Deleting the agent being edited is
/// worse: the index falls off the end and Save appends, putting back the agent
/// the user had just asked to be rid of.
///
/// A position and not an id because an agent is identified by a name the user
/// writes and renaming one is the whole point of the form. So the rule is to
/// correct the position at the one place the list shifts, and it is pure so
/// that place can be checked without a window.
pub fn draft_shift(editing: Option<usize>, removed: usize) -> DraftShift {
    match editing {
        Some(editing) if editing == removed => DraftShift::Clear,
        Some(editing) if editing > removed => DraftShift::MoveTo(editing - 1),
        Some(_) | None => DraftShift::Keep,
    }
}

/// A setting's line about itself, from a fixed sentence.
pub(crate) fn about(text: &'static str) -> Option<AnyElement> {
    Some(text.into_any_element())
}

/// A page's head: what the page governs, as a badge, and one line saying what
/// it is about. No title: the nav row beside it names the page, or, shown
/// alone, the line over it beside the way back; the head names Settings.
///
/// **The scope is said on every page, in the same place.** What is in here
/// belongs to different reaches -- the app as a whole, or the one workspace
/// this window holds -- and a setting that reads the same either way is one
/// somebody changes believing it is the other.
pub(crate) fn page_head(
    about: &'static str,
    scope: impl Into<SharedString>,
    cx: &App,
) -> impl IntoElement {
    div()
        .h_flex()
        .items_center()
        .gap_2()
        .child(
            onehand_ui::badge(
                scope,
                onehand_ui::Tint {
                    fill: cx.palette().secondary,
                    ink: cx.palette().secondary_foreground,
                },
            )
            .flex_none(),
        )
        .child(
            div()
                .min_w_0()
                .text_xs()
                .text_color(cx.palette().muted_foreground)
                .text_color(onehand_ui::meta_ink(cx))
                .child(about),
        )
}

/// The scope tag for a page whose settings reach every window and workspace.
pub(crate) const APP: &str = "App";

/// A group of settings on a page, in the library's setting-page shape: a box
/// with an edge at `radius_lg`, its heading and its line about itself at the
/// top inside it, then its settings. A group with no title is the page's
/// first, and its box holds only its settings, the page's head naming them.
pub(crate) fn section(title: Option<&'static str>, about: Option<SharedString>, cx: &App) -> Div {
    let group = div()
        .v_flex()
        .gap_4()
        .w_full()
        .p_4()
        .rounded(cx.palette().radius_lg)
        .border_1()
        .border_color(cx.palette().border);
    match title {
        Some(title) => group.child(group_head(title, about, cx)),
        None => group,
    }
}

/// The page's first group when it has a title of its own: the same box.
pub(crate) fn lead_section(title: &'static str, about: Option<SharedString>, cx: &App) -> Div {
    section(Some(title), about, cx)
}

/// A group's heading, and its line about itself under it.
fn group_head(title: &'static str, about: Option<SharedString>, cx: &App) -> Div {
    div()
        .v_flex()
        .gap_1()
        .child(
            div()
                .text_size(crate::tokens::CHROME_TEXT)
                .font_semibold()
                .child(title),
        )
        .when_some(about, |head, about| {
            head.child(
                div()
                    .text_xs()
                    .text_color(cx.palette().muted_foreground)
                    .child(about),
            )
        })
}

/// One setting, stacked: the UI crate's, where a feature crate's form reaches it
/// too.
pub(crate) use onehand_ui::field;

/// One entry in a list: what it is on the left, what can be done to it on the
/// right. For things of which there are many -- agents, commands -- where the
/// stacked [`field`] would make every entry three lines tall.
///
/// **Its controls go under it before its words give way.** The words keep
/// [`LIST_ROW_WORDS`] at the least; where the row cannot hold that beside
/// its controls, the controls wrap to a line of their own, at its end, rather
/// than squeeze a command line down to a few letters a line.
pub(crate) fn list_row(
    title: impl Into<SharedString>,
    about: Option<AnyElement>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    div()
        .h_flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .w_full()
        .child(
            div()
                .v_flex()
                .gap_0p5()
                .flex_1()
                .min_w(LIST_ROW_WORDS)
                .child(
                    div()
                        .text_size(crate::tokens::CHROME_TEXT)
                        .child(title.into()),
                )
                .children(about.map(|about| {
                    div()
                        .text_xs()
                        .text_color(cx.palette().muted_foreground)
                        .child(about)
                })),
        )
        .child(
            div()
                .flex_none()
                .ml_auto()
                .h_flex()
                .items_center()
                .gap_2()
                .child(control),
        )
}

/// The least a [`list_row`]'s words keep beside its controls: a name and a
/// command line read in words, not letters.
const LIST_ROW_WORDS: gpui::Rems = gpui::rems(12.);

/// The line under a capped list saying how many it left out; nothing when
/// the cap did not bite.
pub(crate) fn more_not_shown(more: usize, cx: &App) -> Option<Div> {
    (more > 0).then(|| {
        div()
            .text_xs()
            .text_color(cx.palette().muted_foreground)
            .child(format!("{more} more not shown"))
    })
}

/// A run of [`list_row`]s, a hairline between each two, as a page's box parts
/// its rows: the entries of one list read as one list, not as loose lines.
pub(crate) fn list_rows(rows: impl IntoIterator<Item = AnyElement>, cx: &App) -> Div {
    crate::page_parts::ruled(
        rows.into_iter()
            .map(|row| div().py_2().child(row).into_any_element()),
        cx,
    )
}

/// Which page Settings is showing.
///
/// A page per group of control, and two of them used to be their own
/// surface: the agent list and the keyboard table were separate
/// dialogs behind separate rail rows, so "where is that setting" had three
/// answers and which one was right depended on which row somebody remembered.
/// One page, one way in, and the rail's footer is one row instead of three.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum SettingsPage {
    /// Appearance first, and it is the default, because it is the only page
    /// here that changes what the app *looks* like and so the one somebody
    /// opening Settings without a specific errand came for.
    #[default]
    Appearance,
    Workspace,
    Agents,
    /// The machines projects run on and build on, declared once for every
    /// workspace, beside the agents that run on them.
    Hosts,
    /// Each project's own settings, one project at a time.
    Projects,
    /// The services outside the checkout, and what reaches onehand from
    /// outside it: a page of its own, since more of them are coming and each
    /// is used by more than one feature. Named for what it holds --
    /// connectors and who each is signed in as -- and not for a protocol.
    Connections,
    Shortcuts,
}

impl SettingsPage {
    pub const ALL: [Self; 7] = [
        Self::Appearance,
        Self::Workspace,
        Self::Agents,
        Self::Hosts,
        Self::Projects,
        Self::Connections,
        Self::Shortcuts,
    ];

    /// The name in the nav and at the head of the page, which are one string on
    /// purpose: a nav that says one word and a heading that says another leaves
    /// the reader working out whether they landed where they clicked.
    fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Workspace => "Workspace",
            Self::Agents => "Agents",
            Self::Hosts => "Hosts",
            Self::Projects => "Projects",
            Self::Connections => "Connections",
            Self::Shortcuts => "Shortcuts",
        }
    }

    /// The mark leading its nav row.
    fn icon(self) -> onehand_ui::Glyph {
        match self {
            Self::Appearance => onehand_ui::glyph(Icon::Palette),
            Self::Workspace => onehand_ui::glyph(Icon::Building2),
            Self::Agents => onehand_ui::glyph(Icon::Bot),
            Self::Hosts => onehand_ui::glyph(onehand_ui::Icon::Server),
            Self::Projects => onehand_ui::glyph(Icon::Folder),
            Self::Connections => onehand_ui::glyph(Icon::Network),
            Self::Shortcuts => onehand_ui::glyph(onehand_ui::Icon::Keyboard),
        }
    }
}

/// A row of the Settings page's own list: a step under a list row, as an
/// editor's settings index stands, since the page beside it carries the weight.
const NAV_ROW_H: gpui::Rems = gpui::rems(1.625);

/// One row in the nav column.
///
/// A div and not the app's button wrapper, for the reason the rail's rows are:
/// a full-width [`onehand_ui::kit::button::Button`] centres its own content and
/// that is not style-refinable from outside, so a column of them reads as a row
/// of banners rather than as a list. Each leads with its page's mark on the
/// rail's own icon column, so the column reads as the same kind of list the
/// rail beside it is.
///
/// A page's row in the nav: a tab stop, ringed while the keyboard holds it,
/// which Enter or Space presses as a click does.
fn nav_row(
    page: SettingsPage,
    current: SettingsPage,
    handle: &Entity<Shell>,
    (focus, window, beside): (&FocusHandle, &Window, bool),
    cx: &App,
) -> Div {
    let ring = focus.is_focused(window) && window.last_input_was_keyboard();
    let handle = handle.clone();
    #[expect(
        clippy::disallowed_methods,
        reason = "a settings page's row in its list, made by hand, which no shared builder draws"
    )]
    let row = div()
        .id(page.label())
        .h_flex()
        .items_center()
        .gap_2()
        .w_full()
        .h(NAV_ROW_H)
        .px_2()
        .rounded(cx.palette().radius)
        .cursor_pointer()
        .relative()
        .track_focus(focus)
        .text_size(crate::tokens::CHROME_TEXT);

    // A list row as the rail's page rows are, in their fills and inks: the
    // chosen fill in its own ink, the rest muted at rest, the mark in one slot
    // down the column.
    div().w_full().child(
        crate::rail::page_fill(row, page == current, cx)
            .child(onehand_ui::mark_slot(page.icon().beside_chrome()))
            .child(page.label())
            .on_click(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                let focus = handle.update(cx, |shell, cx| {
                    shell.show_settings_page(page, cx);
                    shell.settings_focus()
                });
                // Where the nav and the page show one at a time, the row is
                // about to leave the frame: the keyboard goes with the page
                // it showed. Beside the page, it stays on the nav.
                if !beside {
                    focus.focus(window, cx);
                }
            })
            .children(ring.then(|| crate::rail::key_ring(cx))),
    )
}

/// The width of Settings' nav column: its longest name beside its mark.
const NAV_W: gpui::Rems = gpui::rems(13.5);

/// Settings: appearance, this workspace, the agent menu, the connections, the
/// keymap.
///
/// **A page, not a modal.** It is somewhere to be: opened by its rail row and
/// its key, left by a session, another page, a key or a dock, as every page is,
/// and found again as it was. Esc does nothing on it, the page shown alone
/// included: that is a place on the page, not a layer over it. Inside a field,
/// Esc is the field's.
///
/// **A nav column and a page, not one scroll.** What is in here belongs to
/// three different scopes -- the theme is app-wide, the name and the storage
/// binding are this workspace's, the agent list is every workspace's -- and
/// stacked in one column the only thing saying so was a row of `text_xs`
/// labels. A page per scope is the shape that says it without a sentence.
///
/// **Side by side only while there is room for both.** The nav is a list and
/// the page its detail: where the room under the head cannot hold the nav
/// beside a readable page, one shows at a time, the page under a way back
/// naming Settings. The room is measured, never the window: the rail and the
/// pane's zoom take from it apart from the window.
///
/// **There is no footer, and no control here sits away from what it acts on.**
/// Settings apply as they are made, and a write that fails says so in a toast.
///
/// **Drawn by a view of its own** ([`SettingsView`]) rather than built inside
/// the shell's render: every page reads the shell, and the shell is the entity
/// being updated for as long as its own render runs, so reading it from there
/// is a panic. A child view renders after the shell's render has returned.
pub struct SettingsView {
    shell: gpui::WeakEntity<Shell>,
    /// The width under the head as last laid out, in rems. Infinite until
    /// measured, so the first frame draws the two side by side.
    width: onehand_ui::Measured,
    /// Where the nav and the page show one at a time, whether the page shows
    /// rather than the nav. Which half shows at a width is the view's alone;
    /// which page is picked is the shell's, kept in both layouts.
    page_alone: bool,
    /// The nav rows' focus, in [`SettingsPage::ALL`]'s order: a tab stop
    /// each, Enter or Space showing its page.
    nav_focus: [FocusHandle; SettingsPage::ALL.len()],
}

impl SettingsView {
    pub fn new(shell: gpui::WeakEntity<Shell>, cx: &mut App) -> Self {
        Self {
            shell,
            width: onehand_ui::unmeasured(),
            page_alone: false,
            nav_focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
        }
    }

    /// A page was picked, so where only one half shows, it is the page.
    pub(crate) fn show_page(&mut self, cx: &mut Context<Self>) {
        self.page_alone = true;
        cx.notify();
    }
}

impl gpui::Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(handle) = self.shell.upgrade() else {
            return div().into_any_element();
        };
        let side_by_side = onehand_ui::fits_beside(NAV_W, self.width.get());
        // Falling to one at a time with the keyboard inside the page keeps
        // the page: drawing the nav instead would take what holds the
        // keyboard out of the frame, and the keyboard out of Settings with
        // it. Focus inside Settings but neither on its own handle nor on a
        // nav row is inside the page, as the last frame drew it.
        let focus = handle.read(cx).settings_focus();
        let on_nav = self.nav_focus.iter().any(|f| f.is_focused(window));
        if !side_by_side
            && !self.page_alone
            && focus.contains_focused(window, cx)
            && !focus.is_focused(window)
            && !on_nav
        {
            self.page_alone = true;
        }
        // A nav row holding the keyboard keeps the nav drawn: pressing one
        // hands the keyboard to the page before the nav can go.
        if !side_by_side && on_nav {
            self.page_alone = false;
        }
        let shown = match (side_by_side, self.page_alone) {
            (true, _) => Halves::Both,
            (false, true) => Halves::Page,
            (false, false) => Halves::Nav,
        };
        let view = cx.entity();
        let measure = onehand_ui::measure_width(self.width.clone(), view.downgrade());
        settings(
            &handle,
            &view,
            shown,
            measure,
            (&self.nav_focus, window),
            cx,
        )
    }
}

/// Which of the nav and the page are drawn.
enum Halves {
    Both,
    Nav,
    Page,
}

fn settings(
    handle: &Entity<Shell>,
    view: &Entity<SettingsView>,
    shown: Halves,
    measure: impl IntoElement,
    (nav_focus, window): (&[FocusHandle; SettingsPage::ALL.len()], &Window),
    cx: &App,
) -> AnyElement {
    let handle = handle.clone();
    let current = handle.read(cx).settings_page();
    let focus = handle.read(cx).settings_focus();
    let nav = SettingsPage::ALL
        .into_iter()
        .zip(nav_focus)
        .map(|(page, focus)| {
            let beside = matches!(shown, Halves::Both);
            nav_row(page, current, &handle, (focus, window, beside), cx).into_any_element()
        })
        .collect::<Vec<_>>();
    let page = || match current {
        SettingsPage::Appearance => appearance_page(&handle, cx),
        SettingsPage::Workspace => workspace_page(&handle, cx),
        SettingsPage::Agents => agents_page(&handle, cx),
        SettingsPage::Hosts => hosts_page(&handle, cx),
        SettingsPage::Projects => projects_page(&handle, cx),
        SettingsPage::Connections => connections_page(&handle, cx),
        SettingsPage::Shortcuts => handle.read(cx).keymap_editor().into_any_element(),
    };
    let halves = match shown {
        Halves::Both => div()
            .size_full()
            .h_flex()
            .items_start()
            .child(settings_nav(nav, false, cx))
            .child(settings_body(page(), None)),
        Halves::Nav => div().size_full().child(settings_nav(nav, true, cx)),
        Halves::Page => {
            let (view, back_to) = (view.clone(), focus.clone());
            let back = onehand_ui::back_link("settings-back", "Settings", cx).on_click(
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    view.update(cx, |view, cx| {
                        view.page_alone = false;
                        cx.notify();
                    });
                    // The link goes with the page it led: the keyboard stays
                    // on Settings rather than on what is no longer drawn.
                    back_to.focus(window, cx);
                },
            );
            // Beside the nav, its row named the page; shown alone, the way
            // back leads and the page's name follows it.
            let named = div()
                .debug_selector(|| "settings-back".into())
                .h_flex()
                .items_center()
                .gap_2()
                .child(back)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::tokens::CHROME_TEXT)
                        .font_semibold()
                        .child(current.label()),
                );
            div()
                .size_full()
                .flex()
                .child(settings_body(page(), Some(named)))
        }
    };

    div()
        // A command acting on a region this page hides (the Workbench editor's
        // save) excludes it, so a key typed here never reaches what is not on
        // screen.
        .key_context("Settings")
        // The keyboard lands here when Settings opens: on the whole page, not
        // its nav, which is not drawn while the page shows alone. The handle
        // is the shell's because this is rebuilt every frame -- one made here
        // would be a new handle each time.
        .track_focus(&focus)
        .size_full()
        .v_flex()
        // Named in its own head, as every other page is, the pane's header
        // above it left bare. The head runs the pane's width, so its name
        // starts on the nav's edge.
        .child(crate::page_parts::page_top(
            None,
            [crate::page_parts::page_head(
                "Settings",
                Some("How onehand looks and works, kept in onehand.toml".into_any_element()),
                Vec::new(),
                cx,
            )
            .into_any_element()],
        ))
        // The room the two share, measured whatever it holds: its width is
        // the pane's, never its content's.
        .child(
            div()
                .debug_selector(|| "settings-room".into())
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(measure)
                .child(halves),
        )
        .into_any_element()
}

/// The nav column: a row per page, and the build at its foot. `alone`, it
/// takes the whole room, as a list shown without its detail does.
fn settings_nav(nav: Vec<AnyElement>, alone: bool, cx: &App) -> impl IntoElement {
    let muted = cx.palette().muted_foreground;
    div()
        .id("settings-nav")
        .debug_selector(|| "settings-nav".into())
        .v_flex()
        .gap_0p5()
        .flex_none()
        .h_full()
        .py_6()
        .map(|nav| match alone {
            true => nav.w_full().px_8(),
            false => nav.w(NAV_W).pl_8(),
        })
        .children(nav)
        // The build, at the foot of the nav: it is about the app
        // rather than about any one page.
        .child(div().flex_1())
        .child(
            div()
                .px_2()
                .text_xs()
                .text_color(muted)
                .child(format!("onehand {}", env!("CARGO_PKG_VERSION"))),
        )
}

/// The page beside the nav, or in its place under `named`, the way back.
fn settings_body(page: AnyElement, named: Option<Div>) -> impl IntoElement {
    // A reading measure, so a wide window does not stretch a field across
    // it, centred in whatever room is left.
    let measure = |child: AnyElement| {
        div().h_flex().justify_center().w_full().child(
            div()
                .v_flex()
                .w_full()
                .max_w(crate::tokens::PAGE_PROSE)
                .child(child),
        )
    };
    let alone = named.is_some();
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .v_flex()
        // The way back stands over the scroll, as the nav stands beside it:
        // reachable from the bottom of a long page.
        .when_some(named, |body, named| {
            body.child(div().px_8().pt_6().child(measure(named.into_any_element())))
        })
        .child(
            // The page scrolls, not the frame: the keymap is longer than
            // any window.
            div()
                .id("settings-page")
                .debug_selector(|| "settings-page".into())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px_8()
                .map(|scroll| match alone {
                    true => scroll.pt_4().pb_6(),
                    false => scroll.py_6(),
                })
                .child(measure(page)),
        )
}

#[cfg(test)]
mod tests;
