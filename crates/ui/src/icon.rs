//! Every icon the app draws, by one name. A part names an [`Icon`] and draws
//! it with [`glyph`].
//!
//! Every icon is an SVG checked in under `assets/icons/`, fetched from its
//! pinned upstream by `scripts/sync-icons.sh` as `assets/icons/manifest.toml`
//! lists it, and embedded in the binary. A variant here is a name the window
//! serves, so naming a glyph nobody checked in fails to build rather than
//! drawing nothing. A test loads every icon through the window's assets, and
//! another fails when manifest and registry disagree.
//!
//! A note beside a variant says why that shape was chosen. Many were written
//! when the app drew most glyphs from a UI library's default set; "the bundled
//! set" in them means that set, whose shapes are the plain entries without a
//! note.
//!
//! A `-light` **fork** is there deliberately and once. The stroke weight lives
//! inside the file and no API reaches it, so a glyph drawn much larger than
//! the app draws glyphs anywhere else cannot be made lighter without a second
//! copy of it. The composer's action row is that place: it letters its icons
//! at 1.25rem where the rest of the app draws them at about 0.75rem. The plain
//! copies stay in use at every other call site, so the app carries two weights
//! split by *how big a glyph is drawn*, which is a rule, rather than by which
//! glyph it is, which would be taste.
//!
//! Icons are served under an `onehand/` prefix. The bare `icons/…` paths stay
//! the UI library's, which its own components still reach for.

use gpui::{
    AnyElement, App, Hsla, IntoElement, Radians, Rems, RenderOnce, SharedString, StyleRefinement,
    Styled, Transformation, Window, prelude::FluentBuilder as _, svg,
};

mod assets;

pub use assets::Assets;

/// Path prefix for onehand's own assets inside the merged [`Assets`]
/// source. Must not collide with the library's set at `icons/`.
pub(crate) const PREFIX: &str = "onehand/icons/";

macro_rules! icons {
    (checked_in: [$($variant:ident => $file:literal),* $(,)?] $(,)?) => {
        /// One icon the window serves.
        ///
        /// `dead_code` is allowed for the whole enum on purpose: this is a
        /// *registry* mirroring `assets/icons/manifest.toml` exactly, which is
        /// what `registry_and_manifest_have_the_same_assets` asserts. A
        /// variant with no call site is a curated asset nobody has needed yet.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[allow(dead_code, reason = "a registry mirroring manifest.toml")]
        pub enum Icon {
            $($variant),*
        }

        impl Icon {
            /// Every registered icon, used by the consistency tests.
            #[allow(dead_code, reason = "read by the registry consistency tests")]
            pub const ALL: &'static [Icon] = &[$(Icon::$variant),*];

            /// The checked-in asset name, shared with the source manifest.
            #[cfg(test)]
            pub const fn asset_name(self) -> &'static str {
                match self {
                    $(Icon::$variant => $file),*
                }
            }

            /// The path the window serves this icon at.
            pub fn path(self) -> SharedString {
                match self {
                    $(Icon::$variant => SharedString::from(concat!("onehand/icons/", $file, ".svg"))),*
                }
            }
        }

        /// Resolve a checked-in asset path back to its embedded bytes, for
        /// [`Assets`].
        pub(crate) fn embedded(path: &str) -> Option<&'static [u8]> {
            match path.strip_prefix(PREFIX)?.strip_suffix(".svg")? {
                $($file => Some(include_bytes!(
                    concat!("../../../assets/icons/", $file, ".svg")
                ))),*,
                _ => None,
            }
        }

        /// Every checked-in path this module serves, for `AssetSource::list`.
        pub(crate) fn all_paths() -> Vec<SharedString> {
            vec![$(SharedString::from(concat!("onehand/icons/", $file, ".svg"))),*]
        }
    };
}

icons! {
    checked_in: [
        ArrowDown => "arrow-down",
        ArrowLeft => "arrow-left",
        ArrowRight => "arrow-right",
        ArrowUp => "arrow-up",
        Bell => "bell",
        Bot => "bot",
        Building2 => "building-2",
        Calendar => "calendar",
        // Find's case toggle, as the code editor's search drew it.
        CaseSensitive => "case-sensitive",
        Check => "check",
        ChevronDown => "chevron-down",
        ChevronLeft => "chevron-left",
        ChevronRight => "chevron-right",
        ChevronUp => "chevron-up",
        CircleCheck => "circle-check",
        CircleX => "circle-x",
        Close => "close",
        Copy => "copy",
        Delete => "delete",
        Ellipsis => "ellipsis",
        EllipsisVertical => "ellipsis-vertical",
        ExternalLink => "external-link",
        File => "file",
        Folder => "folder",
        GalleryVerticalEnd => "gallery-vertical-end",
        Globe => "globe",
        Inbox => "inbox",
        Info => "info",
        LayoutDashboard => "layout-dashboard",
        Loader => "loader",
        LoaderCircle => "loader-circle",
        Maximize => "maximize",
        Minimize => "minimize",
        Minus => "minus",
        Network => "network",
        Palette => "palette",
        PanelBottom => "panel-bottom",
        PanelLeft => "panel-left",
        PanelRight => "panel-right",
        PanelRightClose => "panel-right-close",
        PanelRightOpen => "panel-right-open",
        Pause => "pause",
        Play => "play",
        Plus => "plus",
        Redo => "redo",
        Search => "search",
        Settings => "settings",
        Settings2 => "settings-2",
        SquareTerminal => "square-terminal",
        Star => "star",
        TriangleAlert => "triangle-alert",
        User => "user",
        // The transcript's "Changed" activity group. The bundled set has no
        // pencil of any kind, and its nearest shape is `replace` — a
        // find-and-replace mark, which reads as swapping one box for another
        // rather than as editing a file.
        SquarePen => "square-pen",
        // Splitting a project onto its own branch, in the project row's menu.
        // The bundled set holds no branch, fork or split of any kind — its only
        // git-adjacent drawing is the GitHub brand mark, which names a website
        // rather than the operation.
        GitBranch => "git-branch",
        // A prompt's *Fork from here*, which carries the conversation on in a
        // new session from that point and leaves the original as it is. The
        // branch mark above already means cutting a project onto a branch of
        // its own; the fork mark is the conversation splitting in two.
        GitFork => "git-fork",
        // Staging a file onto the prompt being written. The bundled set holds
        // no clip, pin or paperclip of any kind; the nearest thing it draws is
        // `inbox`, a tray that says mail has arrived — the opposite direction
        // from handing a file to the agent.
        Paperclip => "paperclip",
        // The composer's *Mention a file* menu entry, which inserts an `@`. The
        // bundled set has no at-sign; the nearest mark it draws is `asterisk`,
        // which is a different character, and a button whose whole job is to
        // say which character it types cannot draw another one. This button is
        // also the only route to a mention for anyone whose input method
        // swallows the typed character.
        AtSign => "at-sign",
        // The composer's slash-command button, which inserts a `/`. The bundled
        // set has no slash; its `dash` is a minus sign. Lucide's `command` is
        // not this either — that is the ⌘ modifier key. The enclosed form and
        // not the bare `slash`: at icon size a lone diagonal stroke has no
        // weight beside the paperclip and the at-sign in the same menu, and
        // reads as a separator between the entries.
        SquareSlash => "square-slash",
        // The permission mode's chip under the composer leads with the mark of
        // the setting it belongs to. The bundled set draws no shield, lock or
        // badge of any kind — its `circle-check` says an answer was correct,
        // not that permission is being asked for.
        Shield => "shield",
        // The conversation header's *Close session*, which ends a session while
        // keeping every word of it. Every mark the bundled set has for ending
        // something is an × — which says "dismiss this", and beside two dock
        // toggles reads as closing a panel. The exit-door arrow is the mark apps
        // use for ending a session, and unlike a power mark it does not read as
        // quitting the whole app.
        LogOut => "log-out",
        // The running line's mark while the agent works: a pulse, which says
        // something is alive without turning. The bundled set's nearest marks
        // are its loaders, which are spinners.
        Activity => "activity",
        // The running line's mark while the agent writes its answer. The
        // bundled set draws no pen of any kind; `square-pen` already marks a
        // turn's changed files.
        PenLine => "pen-line",
        // A subagent's line in the transcript: work handed down a level. The
        // bundled set's only mark for it is `bot`, a robot face, which gives
        // the line a character the rest of the transcript does not have.
        CornerDownRight => "corner-down-right",
        // The Shortcuts entry in Settings' nav. The bundled set draws no
        // keyboard or key of any kind; its nearest shapes are `square-terminal`,
        // the terminal the app already has a dock for, and `asterisk`.
        Keyboard => "keyboard",
        // The rail's *Issues* row, which opens the Issues page. The bundled set
        // draws no issue mark: its nearest shapes are `circle-check`, which says
        // something passed, and `inbox`, which the *Tasks* row already wears.
        CircleDot => "circle-dot",
        // The Issues page's *Refresh*. The bundled set draws no refresh mark:
        // its nearest shapes are `redo`, which reads as stepping an edit
        // forward, and `loader-circle`, which already means running.
        RefreshCw => "refresh-cw",
        // Find's replace toggle, as the code editor's search drew it.
        Replace => "replace",
        // The Hosts entry in Settings' nav: a machine that is not this one.
        // The bundled set draws no machine of any kind; its nearest shapes are
        // `network`, which the Connections row beside it wears, and
        // `square-terminal`, the dock this window already has.
        Server => "server",
        // The rail's status marks and row actions. The bundled set draws no
        // hand, no bare circle, no archive box, no stop square and no filter:
        // its nearest shapes are `circle-check` and `circle-x`, which already
        // mean done and dismiss; `pause`, which says the turn would resume; and
        // `inbox`, which the Tasks row wears. Needs input is a raised hand, idle
        // an empty circle, Stop a square, Archive a box, and the sessions filter
        // the filter lines.
        Hand => "hand",
        Circle => "circle",
        // The header's button to a lead's workers. The bundled set draws no
        // people of any kind; its nearest, `bot`, already marks an agent that
        // controls onehand.
        Users => "users",
        Archive => "archive",
        Square => "square",
        ListFilter => "list-filter",
        // The composer's *Fast* control, drawn as its mark alone and lit while
        // fast mode is on. The bundled set draws no bolt, zap or flash: its
        // nearest shapes are `loader-circle`, which already means running, and
        // `star`, which reads as a favourite.
        Zap => "zap",
        // A session waiting for its host's busy sessions to finish: a state
        // that moves on by itself after a while. The bundled set draws no
        // clock or timer, and its circle is already idle's mark.
        Hourglass => "hourglass",
        // A host project or session out of reach of its host, attached again
        // by itself. The bundled set draws no plug, cloud or signal of any
        // kind; its `triangle-alert` is a failure, which this is not.
        Unplug => "unplug",
        // An offloaded project whose code its host holds, its writers here
        // off until the host's sessions finish. The bundled set draws no lock
        // or key of any kind; its `eye-off` says hidden, which this is not.
        Lock => "lock",
        // An offloaded project on a branch whose host made commits this
        // machine has not merged yet. The branch mark already means cutting a
        // project onto a branch; what waits on the person is the merge.
        GitMerge => "git-merge",
        ArrowUpLight => "arrow-up-light",
        PlusLight => "plus-light",
    ],
}

/// An icon placed bare, as [`glyph`] draws it at rest.
impl IntoElement for Icon {
    type Element = <Glyph as IntoElement>::Element;

    fn into_element(self) -> Self::Element {
        glyph(self).into_element()
    }
}

/// An icon drawn: `icon` as tall as the text around it, in the ink it
/// inherits, until its role says otherwise.
pub fn glyph(icon: Icon) -> Glyph {
    glyph_at(icon.path())
}

/// An icon drawn from the SVG the window serves at `path`, for a mark named
/// by data rather than by the app (the kind of a step of work).
pub fn glyph_at(path: impl Into<SharedString>) -> Glyph {
    Glyph {
        path: path.into(),
        style: StyleRefinement::default(),
        step: None,
        turned: None,
    }
}

/// How tall a glyph stands beside a line of text.
#[derive(Clone, Copy)]
enum Step {
    Meta,
    Chrome,
    /// Held at a control's own icon size.
    At(Rems),
}

/// What [`glyph`] draws.
#[derive(Clone, IntoElement)]
pub struct Glyph {
    path: SharedString,
    style: StyleRefinement,
    step: Option<Step>,
    turned: Option<Radians>,
}

impl Glyph {
    /// Beside a line of meta text, as tall as that line: a mark in a row's
    /// facts, a state's mark in a list, a chevron in a trail.
    pub fn beside_meta(mut self) -> Self {
        self.step = Some(Step::Meta);
        self
    }

    /// Beside a line of chrome text, as tall as that line: a row's lead
    /// mark, a chip's mark.
    pub fn beside_chrome(mut self) -> Self {
        self.step = Some(Step::Chrome);
        self
    }

    /// At `size` whatever else sized it: an icon inside a control, which the
    /// control's size sets.
    pub(crate) fn at(mut self, size: Rems) -> Self {
        self.step = Some(Step::At(size));
        self
    }

    /// Turned by `angle`, as a disclosure's arrow turns while its block is
    /// open, moving nothing beside it.
    pub fn turned(mut self, angle: Radians) -> Self {
        self.turned = Some(angle);
        self
    }
}

impl Styled for Glyph {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Glyph {
    /// The glyph takes the ink set on it, else the ink of the text around it,
    /// and a step's height over any size set on it.
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let text = window.text_style();
        let text_size = text.font_size.to_pixels(window.rem_size());
        let sized = self.style.size.width.is_some() || self.style.size.height.is_some();
        let ink = ink(&self.style, text.color);
        let mut svg = svg();
        *svg.style() = self.style;
        svg.flex_shrink_0()
            .text_color(ink)
            .when(!sized, |this| this.size(text_size))
            .when_some(self.step, |this, step| match step {
                Step::Meta => this.size_3(),
                Step::Chrome => this.size_3p5(),
                Step::At(size) => this.size(size),
            })
            .path(self.path)
            .when_some(self.turned, |this, angle| {
                this.with_transformation(Transformation::rotate(angle))
            })
    }
}

/// A glyph's ink: the one set on it, else `inherited`.
fn ink(style: &StyleRefinement, inherited: Hsla) -> Hsla {
    style.text.color.unwrap_or(inherited)
}

impl From<Icon> for Glyph {
    fn from(icon: Icon) -> Self {
        glyph(icon)
    }
}

/// A glyph handed to one of the library's own parts, which takes its icon.
impl From<Glyph> for gpui_component::Icon {
    fn from(glyph: Glyph) -> Self {
        use gpui_component::Sizable as _;
        let set_ink = glyph.style.text.color;
        let mut icon = gpui_component::Icon::empty().path(glyph.path);
        *icon.style() = glyph.style;
        let icon = match set_ink {
            Some(ink) => icon.text_color(ink),
            None => icon,
        };
        let icon = match glyph.step {
            Some(Step::Meta) => icon.xsmall(),
            Some(Step::Chrome) => icon.small(),
            Some(Step::At(size)) => gpui::Styled::size(icon, size),
            None => icon,
        };
        match glyph.turned {
            Some(angle) => icon.rotate(angle),
            None => icon,
        }
    }
}

impl From<Glyph> for AnyElement {
    fn from(glyph: Glyph) -> Self {
        glyph.into_any_element()
    }
}

#[cfg(test)]
mod tests;
