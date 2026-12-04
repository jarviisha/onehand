//! Every icon the app draws, by one name: the library's bundled shapes the
//! app uses, the shapes it picks from the kit's catalog, and the marks it
//! checks in. A part names an [`Icon`] and draws it with [`glyph`]; nothing
//! outside this crate names the library's own enum.
//!
//! The bundled shapes come from `gpui-kit-assets`' default bundle, the 106
//! SVGs the window serves whole because the library's own components draw
//! them; only the ones the app draws are named here. Three kinds of thing the
//! bundle cannot hold are named too:
//! - A **missing shape**: a glyph the default bundle holds no equivalent of at
//!   all, picked from the kit's complete Lucide catalog by name. The kit embeds
//!   only the ones picked, so each is added one at a time with its reason
//!   beside it, and never merely because a name in `IconName` is unlovely. Its
//!   drawing is the kit's, at the kit's stroke weight, so it stands beside the
//!   library's own glyphs as one of them.
//! - A **brand mark**, which belongs to the product it stands for rather than
//!   to a general-purpose UI kit. Checked in through `assets/icons/manifest.toml`.
//! - A `-light` **fork**, deliberately and once. The stroke weight lives inside
//!   the file and no API reaches it, so a glyph drawn much larger than the app
//!   draws glyphs anywhere else cannot be made lighter without a second copy of
//!   it. The composer's action row is that place: it letters its icons at
//!   1.25rem where the rest of the app draws them at about 0.75rem, and the
//!   upstream stroke of 2 reads as a marker pen at that size. The library's own
//!   copies stay in use at every other call site -- so the app carries two
//!   weights split by *how big a glyph is drawn*, which is a rule, rather than
//!   by which glyph it is, which would be taste. A third weight, or a `-light`
//!   entry whose call site is not drawn oversized, is the door reopening.
//!   Checked in through the manifest, whose sync script rewrites the stroke.
//!
//! A variant here is a name the window serves, so naming a glyph nobody picked
//! fails to build rather than drawing nothing. A missing shape goes in the
//! `icons!` macro's `picked` list and a bundled one not yet named in its
//! `bundled` list; a mark or a fork goes in the manifest, is fetched by
//! `scripts/sync-icons.sh` (which refetches every checked-in SVG, so a hand
//! edit is lost) and is registered in `checked_in`. A test loads every icon
//! through the window's assets, and another fails when manifest and registry
//! disagree.
//!
//! The cost of leaning on the library's names is real and worth naming, since
//! it is paid silently: the library **renames icons when it packages them**
//! (its `close.svg` is Lucide's `x`, its `dash` is `minus`, and its `delete` is
//! the backspace key rather than a waste bin), those names carry no guarantee
//! across the pinned revision being bumped, and an icon that fails to resolve
//! draws nothing at all rather than failing to build. A shipped SVG can also
//! carry a hard-coded stroke (`dash.svg` is `minus` with `stroke="black"`
//! written in, so it vanishes on a dark panel); grepping the bundle for
//! `stroke="black"` and `stroke="#` finds them, today `dash.svg` and
//! `resize-corner.svg`, neither drawn here. Bumping the pin means looking at
//! the app's chrome afterwards and running that grep again.
//!
//! Checked-in assets are served under an `onehand/` prefix so they can never
//! shadow the bundled set at bare `icons/…`, which the library's own components
//! reach for in ~97 places.

use gpui::{
    AnyElement, App, IntoElement, RenderOnce, SharedString, StyleRefinement, Styled, Window,
};
use gpui_component::{IconNamed, Sizable as _};

mod assets;

pub use assets::Assets;

/// Path prefix for onehand's own assets inside the merged [`Assets`]
/// source. Must not collide with the bundled library set at `icons/`.
pub(crate) const PREFIX: &str = "onehand/icons/";

macro_rules! icons {
    (
        bundled: [$($bundled:ident),* $(,)?],
        picked: [$($picked:ident),* $(,)?],
        checked_in: [$($variant:ident => $file:literal),* $(,)?] $(,)?
    ) => {
        gpui_kit_assets::icon_assets!(pub(crate) Picked, [$($picked),*]);

        /// One icon the window serves: a bundled shape, a picked one or a
        /// checked-in mark.
        ///
        /// `dead_code` is allowed for the whole enum on purpose: this is a
        /// *registry*, and its checked-in half mirrors
        /// `assets/icons/manifest.toml` exactly — which is what
        /// `registry_and_manifest_have_the_same_assets` asserts. A variant with
        /// no call site is a curated asset nobody has needed yet, not a mistake;
        /// dropping it to satisfy the lint would break the mirror the test
        /// checks and leave a shipped SVG unreachable.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[allow(dead_code, reason = "a registry mirroring manifest.toml")]
        pub enum Icon {
            $($bundled,)*
            $($picked,)*
            $($variant),*
        }

        impl Icon {
            /// Every registered icon, used by the consistency tests.
            #[allow(dead_code, reason = "read by the registry consistency tests")]
            pub const ALL: &'static [Icon] = &[$(Icon::$bundled,)* $(Icon::$picked,)* $(Icon::$variant),*];

            /// The checked-in asset name, shared with the source manifest, or
            /// `None` for a glyph picked from the kit.
            #[cfg(test)]
            pub const fn asset_name(self) -> Option<&'static str> {
                match self {
                    $(Icon::$bundled => None,)*
                    $(Icon::$picked => None,)*
                    $(Icon::$variant => Some($file)),*
                }
            }
        }

        impl IconNamed for Icon {
            fn path(self) -> SharedString {
                match self {
                    $(Icon::$bundled => gpui_component::IconName::$bundled.path(),)*
                    $(Icon::$picked => gpui_kit_assets::IconName::$picked.path(),)*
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
    bundled: [
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        ArrowUp,
        Bell,
        Bot,
        Building2,
        Calendar,
        Check,
        ChevronDown,
        ChevronLeft,
        ChevronRight,
        ChevronUp,
        CircleCheck,
        Close,
        Copy,
        Delete,
        Ellipsis,
        EllipsisVertical,
        ExternalLink,
        File,
        Folder,
        GalleryVerticalEnd,
        Globe,
        Inbox,
        Info,
        LayoutDashboard,
        Loader,
        LoaderCircle,
        Maximize,
        Minimize,
        Minus,
        Network,
        Palette,
        PanelBottom,
        PanelLeft,
        PanelRight,
        PanelRightClose,
        PanelRightOpen,
        Pause,
        Play,
        Plus,
        Redo,
        Search,
        Settings,
        Settings2,
        SquareTerminal,
        Star,
        TriangleAlert,
        User,
    ],
    picked: [
        // The transcript's "Changed" activity group. The bundled set has no
        // pencil of any kind, and its nearest shape is `replace` — a
        // find-and-replace mark, which reads as swapping one box for another
        // rather than as editing a file.
        SquarePen,
        // Splitting a project onto its own branch, in the project row's menu.
        // The bundled set holds no branch, fork or split of any kind — its only
        // git-adjacent drawing is the GitHub brand mark, which names a website
        // rather than the operation.
        GitBranch,
        // A prompt's *Fork from here*, which carries the conversation on in a
        // new session from that point and leaves the original as it is. The
        // branch mark above already means cutting a project onto a branch of
        // its own; the fork mark is the conversation splitting in two.
        GitFork,
        // Staging a file onto the prompt being written. The bundled set holds
        // no clip, pin or paperclip of any kind; the nearest thing it draws is
        // `inbox`, a tray that says mail has arrived — the opposite direction
        // from handing a file to the agent.
        Paperclip,
        // The composer's *Mention a file* menu entry, which inserts an `@`. The
        // bundled set has no at-sign; the nearest mark it draws is `asterisk`,
        // which is a different character, and a button whose whole job is to
        // say which character it types cannot draw another one. This button is
        // also the only route to a mention for anyone whose input method
        // swallows the typed character.
        AtSign,
        // The composer's slash-command button, which inserts a `/`. The bundled
        // set has no slash; its `dash` is a minus sign. Lucide's `command` is
        // not this either — that is the ⌘ modifier key. The enclosed form and
        // not the bare `slash`: at icon size a lone diagonal stroke has no
        // weight beside the paperclip and the at-sign in the same menu, and
        // reads as a separator between the entries.
        SquareSlash,
        // The permission mode's chip under the composer leads with the mark of
        // the setting it belongs to. The bundled set draws no shield, lock or
        // badge of any kind — its `circle-check` says an answer was correct,
        // not that permission is being asked for.
        Shield,
        // The conversation header's *Close session*, which ends a session while
        // keeping every word of it. Every mark the bundled set has for ending
        // something is an × — which says "dismiss this", and beside two dock
        // toggles reads as closing a panel. The exit-door arrow is the mark apps
        // use for ending a session, and unlike a power mark it does not read as
        // quitting the whole app.
        LogOut,
        // The running line's mark while the agent works: a pulse, which says
        // something is alive without turning. The bundled set's nearest marks
        // are its loaders, which are spinners.
        Activity,
        // The running line's mark while the agent writes its answer. The
        // bundled set draws no pen of any kind; `square-pen` already marks a
        // turn's changed files.
        PenLine,
        // A subagent's line in the transcript: work handed down a level. The
        // bundled set's only mark for it is `bot`, a robot face, which gives
        // the line a character the rest of the transcript does not have.
        CornerDownRight,
        // The Shortcuts entry in Settings' nav. The bundled set draws no
        // keyboard or key of any kind; its nearest shapes are `square-terminal`,
        // the terminal the app already has a dock for, and `asterisk`.
        Keyboard,
        // The rail's *Issues* row, which opens the Issues page. The bundled set
        // draws no issue mark: its nearest shapes are `circle-check`, which says
        // something passed, and `inbox`, which the *Tasks* row already wears.
        CircleDot,
        // The Issues page's *Refresh*. The bundled set draws no refresh mark:
        // its nearest shapes are `redo`, which reads as stepping an edit
        // forward, and `loader-circle`, which already means running.
        RefreshCw,
        // The Hosts entry in Settings' nav: a machine that is not this one.
        // The bundled set draws no machine of any kind; its nearest shapes are
        // `network`, which the Connections row beside it wears, and
        // `square-terminal`, the dock this window already has.
        Server,
        // The rail's status marks and row actions. The bundled set draws no
        // hand, no bare circle, no archive box, no stop square and no filter:
        // its nearest shapes are `circle-check` and `circle-x`, which already
        // mean done and dismiss; `pause`, which says the turn would resume; and
        // `inbox`, which the Tasks row wears. Needs input is a raised hand, idle
        // an empty circle, Stop a square, Archive a box, and the sessions filter
        // the filter lines.
        Hand,
        Circle,
        // The header's button to a lead's workers. The bundled set draws no
        // people of any kind; its nearest, `bot`, already marks an agent that
        // controls onehand.
        Users,
        Archive,
        Square,
        ListFilter,
        // The composer's *Fast* control, drawn as its mark alone and lit while
        // fast mode is on. The bundled set draws no bolt, zap or flash: its
        // nearest shapes are `loader-circle`, which already means running, and
        // `star`, which reads as a favourite.
        Zap,
        // A session waiting for its host's busy sessions to finish: a state
        // that moves on by itself after a while. The bundled set draws no
        // clock or timer, and its circle is already idle's mark.
        Hourglass,
        // A host project or session out of reach of its host, attached again
        // by itself. The bundled set draws no plug, cloud or signal of any
        // kind; its `triangle-alert` is a failure, which this is not.
        Unplug,
        // An offloaded project whose code its host holds, its writers here
        // off until the host's sessions finish. The bundled set draws no lock
        // or key of any kind; its `eye-off` says hidden, which this is not.
        Lock,
        // An offloaded project on a branch whose host made commits this
        // machine has not merged yet. The branch mark already means cutting a
        // project onto a branch; what waits on the person is the merge.
        GitMerge,
    ],
    checked_in: [
        ArrowUpLight => "arrow-up-light",
        PlusLight => "plus-light",
    ],
}

impl Icon {
    /// The path the window serves this icon at.
    pub fn path(self) -> SharedString {
        IconNamed::path(self)
    }
}

/// An icon placed bare, as [`glyph`] draws it at rest.
impl IntoElement for Icon {
    type Element = <Glyph as IntoElement>::Element;

    fn into_element(self) -> Self::Element {
        glyph(self).into_element()
    }
}

/// An icon drawn: `icon` at the library's default size, in the ink it
/// inherits, until its role says otherwise.
pub fn glyph(icon: Icon) -> Glyph {
    Glyph(gpui_component::Icon::new(icon))
}

/// An icon drawn from the SVG the window serves at `path`, for a mark named
/// by data rather than by the app (the kind of a step of work).
pub fn glyph_at(path: impl Into<SharedString>) -> Glyph {
    Glyph(gpui_component::Icon::empty().path(path))
}

/// What [`glyph`] draws.
#[derive(IntoElement)]
pub struct Glyph(gpui_component::Icon);

impl Glyph {
    /// Beside a line of meta text, as tall as that line: a mark in a row's
    /// facts, a state's mark in a list, a chevron in a trail.
    pub fn beside_meta(self) -> Self {
        Self(self.0.xsmall())
    }

    /// Beside a line of chrome text, as tall as that line: a row's lead
    /// mark, a chip's mark.
    pub fn beside_chrome(self) -> Self {
        Self(self.0.small())
    }

    /// Turned by `angle`, as a disclosure's arrow turns while its block is
    /// open, moving nothing beside it.
    pub fn turned(self, angle: gpui::Radians) -> Self {
        Self(self.0.rotate(angle))
    }
}

impl Styled for Glyph {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl RenderOnce for Glyph {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

impl From<Icon> for Glyph {
    fn from(icon: Icon) -> Self {
        glyph(icon)
    }
}

impl From<Glyph> for gpui_component::Icon {
    fn from(glyph: Glyph) -> Self {
        glyph.0
    }
}

impl From<Glyph> for AnyElement {
    fn from(glyph: Glyph) -> Self {
        glyph.into_any_element()
    }
}

#[cfg(test)]
mod tests;
