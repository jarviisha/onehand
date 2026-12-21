//! The boxes a person types into, in onehand's own types: a line, a field of
//! several lines and a file's code, each a handle to a [`FieldState`] of our
//! own; a view holds the handle, reads and writes through it and hears what happens
//! in it as a [`BoxEvent`].

use super::state::{FieldState, Mode};
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, SharedString, Subscription,
    Window,
};

/// The key context a focused field is in, which the keymap names to keep its
/// own bindings from taking a key a field needs.
pub const INPUT_CONTEXT: &str = "Input";

/// What happens in a box that its view hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxEvent {
    /// Its text changed by text put in outright (a composed word sends none;
    /// read a box as it is typed with [`on_typed`](super::on_typed)).
    Change,
    /// Enter pressed in it, with the secondary modifier or Shift held or not.
    Enter { secondary: bool, shift: bool },
    /// It took the keyboard.
    Focus,
    /// It gave the keyboard up.
    Blur,
}

macro_rules! a_box {
    ($(#[$doc:meta])* $name:ident, $mode:expr, $(#[$spec_doc:meta])* $spec:ident) => {
        $(#[$doc])*
        #[derive(Clone)]
        pub struct $name(pub(crate) Entity<FieldState>);

        $(#[$spec_doc])*
        pub struct $spec(FieldState);

        impl $name {
            /// A new box, set up by `spec`.
            pub fn new(
                window: &mut Window,
                cx: &mut App,
                spec: impl FnOnce($spec) -> $spec,
            ) -> Self {
                Self(cx.new(|cx| spec($spec(FieldState::new($mode, window, cx))).0))
            }

            /// What it holds.
            pub fn value(&self, cx: &App) -> SharedString {
                self.0.read(cx).value()
            }

            /// Hold `text` in place of what it held.
            pub fn set_value(&self, text: impl Into<SharedString>, _: &mut Window, cx: &mut App) {
                let text = text.into();
                self.0.update(cx, |state, cx| state.set_value(&text, cx));
            }

            /// What it says while empty, for a test to read.
            #[cfg(any(test, feature = "test-support"))]
            pub fn placeholder(&self, cx: &App) -> SharedString {
                self.0.read(cx).placeholder.clone()
            }

            /// Say `words` while empty.
            pub fn set_placeholder(
                &self,
                words: impl Into<SharedString>,
                _: &mut Window,
                cx: &mut App,
            ) {
                let words = words.into();
                self.0.update(cx, |state, cx| {
                    state.placeholder = words;
                    cx.notify();
                });
            }

            /// Put `text` in at the caret, as typing would.
            pub fn insert(&self, text: impl Into<SharedString>, _: &mut Window, cx: &mut App) {
                let text = text.into();
                self.0.update(cx, |state, cx| state.insert(&text, cx));
            }


            /// Hold `text` as an input method holds a word it is composing, for a
            /// test of a part that reads the box as it is typed.
            #[cfg(any(test, feature = "test-support"))]
            pub fn compose(&self, text: &str, window: &mut Window, cx: &mut App) {
                use gpui::EntityInputHandler as _;
                self.0.update(cx, |state, cx| {
                    state.replace_and_mark_text_in_range(None, text, None, window, cx)
                });
            }

            /// Where the caret is, in bytes from the start.
            pub fn cursor(&self, cx: &App) -> usize {
                self.0.read(cx).cursor()
            }

            /// Select `range`, in bytes; an empty range puts the caret there.
            pub fn select(&self, range: std::ops::Range<usize>, cx: &mut App) {
                self.0.update(cx, |state, cx| state.select(range, cx));
            }

            /// Its identity, to key what is kept per box.
            pub fn id(&self) -> gpui::EntityId {
                self.0.entity_id()
            }

            /// Put `text` in as typing would, for a test of a part that
            /// reads the box.
            #[cfg(any(test, feature = "test-support"))]
            pub fn type_text(&self, text: &str, window: &mut Window, cx: &mut App) {
                use gpui::EntityInputHandler as _;
                self.0.update(cx, |state, cx| state.replace_text_in_range(None, text, window, cx));
            }

            /// Give it the keyboard.
            pub fn focus(&self, window: &mut Window, cx: &mut App) {
                let focus = self.0.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
            }

            /// Its focus, for a part that asks whether the keyboard is in it.
            pub fn focus_handle(&self, cx: &App) -> FocusHandle {
                self.0.read(cx).focus_handle(cx)
            }

            /// Hear what happens in it.
            pub fn subscribe<T: 'static>(
                &self,
                cx: &mut Context<T>,
                heard: impl Fn(&mut T, &BoxEvent, &mut Context<T>) + 'static,
            ) -> Subscription {
                cx.subscribe(&self.0, move |this, _, event: &BoxEvent, cx| heard(this, event, cx))
            }

            /// [`Self::subscribe`], with the window it is drawn in.
            pub fn subscribe_in<T: 'static>(
                &self,
                window: &Window,
                cx: &mut Context<T>,
                heard: impl Fn(&mut T, &BoxEvent, &mut Window, &mut Context<T>) + 'static,
            ) -> Subscription {
                cx.subscribe_in(&self.0, window, move |this, _, event: &BoxEvent, window, cx| {
                    heard(this, event, window, cx)
                })
            }
        }

        impl $spec {
            /// What it says while empty.
            pub fn placeholder(mut self, words: impl Into<SharedString>) -> Self {
                self.0.placeholder = words.into();
                self
            }

            /// What it holds to begin with.
            pub fn default_value(mut self, text: impl Into<SharedString>) -> Self {
                self.0.set_default(&text.into());
                self
            }
        }

        impl super::Typed for $name {
            fn typed(&self, cx: &App) -> super::Typing {
                super::Typing(self.0.read(cx).text.clone())
            }

            fn observe<T: 'static>(
                &self,
                cx: &mut Context<T>,
                mut changed: impl FnMut(&mut T, &Self, &mut Context<T>) + 'static,
            ) -> Subscription {
                cx.observe(&self.0, move |this, entity, cx| changed(this, &Self(entity), cx))
            }

            fn observe_in<T: 'static>(
                &self,
                window: &mut Window,
                cx: &mut Context<T>,
                mut changed: impl FnMut(&mut T, &Self, &mut Window, &mut Context<T>) + 'static,
            ) -> Subscription {
                cx.observe_in(&self.0, window, move |this, entity, window, cx| {
                    changed(this, &Self(entity), window, cx)
                })
            }
        }
    };
}

a_box!(
    /// A box of one line: a name, a search, a command.
    TextBox,
    Mode::Line,
    /// How a [`TextBox`] is set up.
    TextBoxSpec
);

a_box!(
    /// A field of several lines: a prompt, a description, a note.
    TextArea,
    Mode::Area {
        grow: None,
        submit_on_enter: false
    },
    /// How a [`TextArea`] is set up.
    TextAreaSpec
);

impl TextBoxSpec {
    /// Its words drawn as dots: a token, a password.
    pub fn masked(mut self, masked: bool) -> Self {
        self.0.masked = masked;
        self
    }
}

impl TextAreaSpec {
    /// Growing with its text between `min` and `max` lines.
    pub fn auto_grow(mut self, min: usize, max: usize) -> Self {
        if let Mode::Area { grow, .. } = &mut self.0.mode {
            *grow = Some((min, max));
        }
        self
    }

    /// Enter sends what it holds, Shift+Enter starts a new line.
    pub fn submit_on_enter(mut self, on: bool) -> Self {
        if let Mode::Area {
            submit_on_enter, ..
        } = &mut self.0.mode
        {
            *submit_on_enter = on;
        }
        self
    }
}

impl TextArea {
    /// Put the caret at `line` and `character`, both from zero.
    pub fn set_cursor(&self, line: u32, character: u32, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |state, cx| {
            state.set_cursor(line as usize, character as usize, window, cx)
        });
    }
}

/// A file's code, as the Workbench's editor holds it: line numbers on, no
/// soft wrap, highlighted in its language.
#[derive(Clone)]
pub struct CodeBuffer(pub(crate) Entity<FieldState>);

impl CodeBuffer {
    /// A buffer holding `text`, highlighted as `language`.
    pub fn new(
        text: impl Into<SharedString>,
        language: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let (text, language) = (text.into(), language.into());
        Self(cx.new(|cx| {
            let mut state = FieldState::new(Mode::Code, window, cx);
            state.set_default(&text);
            state.hold_code(&language, cx);
            state
        }))
    }

    /// What it holds.
    pub fn value(&self, cx: &App) -> SharedString {
        self.0.read(cx).value()
    }

    /// Hold `text` in place of what it held.
    pub fn set_value(&self, text: impl Into<SharedString>, _: &mut Window, cx: &mut App) {
        let text = text.into();
        self.0.update(cx, |state, cx| state.set_value(&text, cx));
    }

    /// Its focus.
    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.0.read(cx).focus_handle(cx)
    }

    /// Hold `text` as an input method holds a word it is composing, for a
    /// test of a part that reads the box as it is typed.
    #[cfg(any(test, feature = "test-support"))]
    pub fn compose(&self, text: &str, window: &mut Window, cx: &mut App) {
        use gpui::EntityInputHandler as _;
        self.0.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, text, None, window, cx)
        });
    }
}

impl super::Typed for CodeBuffer {
    fn typed(&self, cx: &App) -> super::Typing {
        super::Typing(self.0.read(cx).text.clone())
    }

    fn observe<T: 'static>(
        &self,
        cx: &mut Context<T>,
        mut changed: impl FnMut(&mut T, &Self, &mut Context<T>) + 'static,
    ) -> Subscription {
        cx.observe(&self.0, move |this, entity, cx| {
            changed(this, &Self(entity), cx)
        })
    }

    fn observe_in<T: 'static>(
        &self,
        window: &mut Window,
        cx: &mut Context<T>,
        mut changed: impl FnMut(&mut T, &Self, &mut Window, &mut Context<T>) + 'static,
    ) -> Subscription {
        cx.observe_in(&self.0, window, move |this, entity, window, cx| {
            changed(this, &Self(entity), window, cx)
        })
    }
}

/// A [`CodeBuffer`] drawn: on the surface under it rather than as a form
/// field, at the code size in rems so the panel's zoom reaches it, in the
/// monospace family, read only while `locked`.
pub fn code_buffer_view(buffer: &CodeBuffer, locked: bool) -> impl gpui::IntoElement + use<> {
    CodeView {
        state: buffer.0.clone(),
        locked,
    }
}

/// What [`code_buffer_view`] makes.
#[derive(gpui::IntoElement)]
pub(crate) struct CodeView {
    state: Entity<FieldState>,
    locked: bool,
}

impl gpui::RenderOnce for CodeView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl gpui::IntoElement {
        use crate::Paint as _;
        use gpui::{ParentElement as _, Styled as _};
        let locked = self.locked;
        self.state.update(cx, |state, cx| {
            if state.read_only != locked {
                state.read_only = locked;
                cx.notify();
            }
        });
        gpui::div()
            .size_full()
            .text_size(crate::tokens::CODE_TEXT)
            .font_family(cx.palette().mono_font_family.clone())
            .child(self.state)
    }
}
