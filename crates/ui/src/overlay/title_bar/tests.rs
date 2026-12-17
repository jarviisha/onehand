use super::{Control, control_look, fill, title_bar};
use crate::Paint as _;
use gpui::{
    AppContext as _, Bounds, Context, Hsla, InteractiveElement as _, IntoElement, Modifiers,
    MouseButton, ParentElement as _, Pixels, Render, Rgba, Styled as _, TestAppContext,
    VisualTestContext, Window, div, linear_color_stop, linear_gradient, point, px, size,
};

/// Parts laid in a bar as the app lays its own: a start that grows, a
/// middle, an end; the bar's line taken off and its top padded.
fn parts() -> [gpui::AnyElement; 3] {
    [
        div()
            .debug_selector(|| "start".into())
            .flex_1()
            .h_full()
            .into_any_element(),
        div()
            .debug_selector(|| "middle".into())
            .w(px(200.))
            .h(px(20.))
            .into_any_element(),
        div()
            .debug_selector(|| "end".into())
            .w(px(60.))
            .h(px(20.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .into_any_element(),
    ]
}

struct Ours;

impl Render for Ours {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(title_bar().border_b_0().pt_1p5().children(parts()))
    }
}

fn open<V: Render>(
    cx: &mut TestAppContext,
    view: impl FnOnce() -> V + 'static,
) -> &mut VisualTestContext {
    cx.update(crate::init);
    let window = crate::add_root_window(cx, move |_, cx| cx.new(|_| view()));
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.simulate_resize(size(px(900.), px(600.)));
    cx.run_until_parked();
    cx
}

fn laid(cx: &mut VisualTestContext) -> Vec<Option<Bounds<Pixels>>> {
    ["start", "middle", "end"]
        .into_iter()
        .map(|part| cx.debug_bounds(part))
        .collect()
}

/// The bar lays its parts where gpui-component's bar laid them: the start
/// grown from the bar's inset, the middle and the end after it, each held
/// to the bar's middle. Taken on Linux while the two agreed; another
/// platform's own controls move them, so there only that they are laid.
#[gpui::test]
fn the_bar_lays_its_parts_as_the_table_says(cx: &mut TestAppContext) {
    let ours = laid(open(cx, || Ours));
    assert!(ours.iter().all(Option::is_some), "{ours:?}");
    #[cfg(target_os = "linux")]
    {
        let at = |x: f32, y: f32, w: f32, h: f32| {
            Some(Bounds::new(point(px(x), px(y)), size(px(w), px(h))))
        };
        assert_eq!(
            ours,
            [
                at(12., 6., 628., 28.),
                at(640., 10., 200., 20.),
                at(840., 10., 60., 20.)
            ]
        );
    }
}

#[gpui::test]
#[should_panic(expected = "not implemented")]
fn a_press_then_a_move_moves_the_window(cx: &mut TestAppContext) {
    let cx = open(cx, || Ours);
    let at = cx.debug_bounds("start").expect("drawn").center();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(
        at + point(px(5.), px(0.)),
        MouseButton::Left,
        Modifiers::none(),
    );
}

#[gpui::test]
fn a_move_with_no_press_or_a_press_on_a_part_moves_nothing(cx: &mut TestAppContext) {
    let cx = open(cx, || Ours);
    let start = cx.debug_bounds("start").expect("drawn").center();
    cx.simulate_mouse_move(start, None, Modifiers::none());
    cx.simulate_mouse_move(start + point(px(5.), px(0.)), None, Modifiers::none());
    // The end stops its press before the bar, as the app's toggles do.
    let end = cx.debug_bounds("end").expect("drawn").center();
    cx.simulate_mouse_down(end, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(
        end + point(px(5.), px(0.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    // A press and its release with no move between.
    cx.simulate_click(start, Modifiers::none());
}

#[gpui::test]
#[should_panic(expected = "not implemented")]
fn a_double_click_zooms_the_window(cx: &mut TestAppContext) {
    let cx = open(cx, || Ours);
    let at = cx.debug_bounds("middle").expect("drawn").center();
    cx.simulate_event(gpui::MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 2,
    });
}

#[gpui::test]
fn the_compositors_decorations_draw_no_controls(cx: &mut TestAppContext) {
    let cx = open(cx, || Ours);
    assert!(cx.debug_bounds("start").is_some());
    let decorated = cx.update(|window, _| {
        matches!(
            window.window_decorations(),
            gpui::Decorations::Client { .. }
        )
    });
    assert!(!decorated, "the test window is decorated by its platform");
    // Close is drawn whenever any control is.
    assert!(cx.debug_bounds("window-control-close").is_none());
}

#[test]
fn the_fill_blends_the_page_into_its_top() {
    let (bar, page) = (Hsla::black(), Hsla::white());
    let top = Hsla::from(Rgba {
        r: 0.45,
        g: 0.45,
        b: 0.45,
        a: 1.,
    });
    assert_eq!(
        fill(bar, page),
        linear_gradient(180., linear_color_stop(top, 0.), linear_color_stop(bar, 1.))
    );
}

#[gpui::test]
fn the_controls_take_the_palettes_colours(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for mode in [crate::Mode::Light, crate::Mode::Dark] {
        cx.update(|cx| {
            crate::set_mode(mode, None, cx);
            let p = cx.palette();
            assert_eq!(
                control_look(Control::Close, &p),
                (p.danger, p.danger_foreground, p.danger_active)
            );
            assert_eq!(
                control_look(Control::Minimize, &p),
                (
                    p.secondary_hover,
                    p.secondary_foreground,
                    p.secondary_active
                )
            );
        });
    }
}

/// Each control's mark is one the window serves, and each its own.
#[test]
fn every_control_draws_a_mark_the_window_serves() {
    use gpui::AssetSource as _;
    let controls = [
        Control::Minimize,
        Control::Restore,
        Control::Maximize,
        Control::Close,
    ];
    for control in controls {
        let path = control.mark().path();
        let served = crate::Assets.load(&path).ok().flatten();
        assert!(served.is_some_and(|bytes| !bytes.is_empty()), "{path}");
    }
    let marks: std::collections::HashSet<_> = controls
        .iter()
        .map(|control| control.mark().path())
        .collect();
    assert_eq!(marks.len(), controls.len());
}
