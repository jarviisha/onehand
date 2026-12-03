//! The boxes a person types into, in onehand's own types: a line, a field of
//! several lines and a file's code. Each is a handle to the state the library
//! keeps; a view holds the handle, reads and writes through it and hears what
//! happens in it as a [`BoxEvent`].

use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, SharedString, Subscription,
    Window,
};
use gpui_component::input::{EditorState, InputEvent, InputState, TextareaState};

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

impl From<&InputEvent> for BoxEvent {
    fn from(event: &InputEvent) -> Self {
        match event {
            InputEvent::Change => Self::Change,
            InputEvent::PressEnter { secondary, shift } => Self::Enter {
                secondary: *secondary,
                shift: *shift,
            },
            InputEvent::Focus => Self::Focus,
            InputEvent::Blur => Self::Blur,
        }
    }
}

macro_rules! a_box {
    ($(#[$doc:meta])* $name:ident, $state:ty, $(#[$spec_doc:meta])* $spec:ident) => {
        $(#[$doc])*
        #[derive(Clone)]
        pub struct $name(pub(crate) Entity<$state>);

        $(#[$spec_doc])*
        pub struct $spec($state);

        impl $name {
            /// A new box, set up by `spec`.
            pub fn new(
                window: &mut Window,
                cx: &mut App,
                spec: impl FnOnce($spec) -> $spec,
            ) -> Self {
                Self(cx.new(|cx| spec($spec(<$state>::new(window, cx))).0))
            }

            /// What it holds.
            pub fn value(&self, cx: &App) -> SharedString {
                self.0.read(cx).value()
            }

            /// Hold `text` in place of what it held.
            pub fn set_value(&self, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
                let text = text.into();
                self.0.update(cx, |state, cx| state.set_value(text, window, cx));
            }

            /// What it says while empty.
            pub fn set_placeholder(
                &self,
                words: impl Into<SharedString>,
                window: &mut Window,
                cx: &mut App,
            ) {
                let words = words.into();
                self.0.update(cx, |state, cx| state.set_placeholder(words, window, cx));
            }

            /// Put `text` in at the caret, as typing would.
            pub fn insert(&self, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
                let text = text.into();
                self.0.update(cx, |state, cx| state.insert(text, window, cx));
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
                self.0.update(cx, |state, cx| state.set_selected_range(range, cx));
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
                self.0.update(cx, |state, cx| state.focus(window, cx));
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
                cx.subscribe(&self.0, move |this, _, event: &InputEvent, cx| {
                    heard(this, &BoxEvent::from(event), cx)
                })
            }

            /// [`Self::subscribe`], with the window it is drawn in.
            pub fn subscribe_in<T: 'static>(
                &self,
                window: &Window,
                cx: &mut Context<T>,
                heard: impl Fn(&mut T, &BoxEvent, &mut Window, &mut Context<T>) + 'static,
            ) -> Subscription {
                cx.subscribe_in(&self.0, window, move |this, _, event: &InputEvent, window, cx| {
                    heard(this, &BoxEvent::from(event), window, cx)
                })
            }
        }

        impl $spec {
            /// What it says while empty.
            pub fn placeholder(self, words: impl Into<SharedString>) -> Self {
                Self(self.0.placeholder(words))
            }

            /// What it holds to begin with.
            pub fn default_value(self, text: impl Into<SharedString>) -> Self {
                Self(self.0.default_value(text))
            }
        }

        impl super::Typed for $name {
            fn typed(&self, cx: &App) -> super::Typing {
                super::Typing(self.0.read(cx).text().clone())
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
    InputState,
    /// How a [`TextBox`] is set up.
    TextBoxSpec
);

a_box!(
    /// A field of several lines: a prompt, a description, a note.
    TextArea,
    TextareaState,
    /// How a [`TextArea`] is set up.
    TextAreaSpec
);

impl TextBoxSpec {
    /// Its words drawn as dots: a token, a password.
    pub fn masked(self, masked: bool) -> Self {
        Self(self.0.masked(masked))
    }
}

impl TextAreaSpec {
    /// Growing with its text between `min` and `max` lines.
    pub fn auto_grow(self, min: usize, max: usize) -> Self {
        Self(self.0.auto_grow(min, max))
    }

    /// Enter sends what it holds, Shift+Enter starts a new line.
    pub fn submit_on_enter(self, on: bool) -> Self {
        Self(self.0.submit_on_enter(on))
    }
}

impl TextArea {
    /// Put the caret at `line` and `character`, both from zero.
    pub fn set_cursor(&self, line: u32, character: u32, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |state, cx| {
            state.set_cursor_position(
                gpui_component::input::Position { line, character },
                window,
                cx,
            )
        });
    }
}

/// A file's code, as the Workbench's editor holds it: line numbers on, no
/// soft wrap, highlighted in its language.
#[derive(Clone)]
pub struct CodeBuffer(pub(crate) Entity<EditorState>);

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
            let mut state = EditorState::new(window, cx)
                .language(language)
                .line_number(true)
                .soft_wrap(false);
            state.set_value(text, window, cx);
            state
        }))
    }

    /// What it holds.
    pub fn value(&self, cx: &App) -> SharedString {
        self.0.read(cx).value()
    }

    /// Hold `text` in place of what it held.
    pub fn set_value(&self, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
        let text = text.into();
        self.0
            .update(cx, |state, cx| state.set_value(text, window, cx));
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
        super::Typing(self.0.read(cx).text().clone())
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

/// A [`CodeBuffer`] drawn: on the dock's surface rather than as a form field,
/// at the code size in rems so the panel's zoom reaches it, read only while
/// `locked`.
pub fn code_buffer_view(buffer: &CodeBuffer, locked: bool) -> impl gpui::IntoElement + use<> {
    use gpui::Styled as _;
    gpui_component::input::Editor::new(&buffer.0)
        .readonly(locked)
        .appearance(false)
        .h_full()
        .text_size(crate::tokens::CODE_TEXT)
}
