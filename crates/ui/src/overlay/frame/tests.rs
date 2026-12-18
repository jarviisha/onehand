//! The window's frame: its room, its line and where a press resizes.

use super::{HIT, LINE, SHADOW_ROOM, content_insets, insets, resize_edge, zones};
use gpui::{Decorations, Edges, Pixels, ResizeEdge, Tiling, point, px, size};

fn tiled(top: bool, right: bool, bottom: bool, left: bool) -> Tiling {
    Tiling {
        top,
        right,
        bottom,
        left,
    }
}

fn client(tiling: Tiling) -> Decorations {
    Decorations::Client { tiling }
}

/// The system's decorations leave no room; ours leave the shadow's room on
/// each side not tiled, the room the platform was told if it was.
#[test]
fn the_frame_leaves_room_on_each_side_not_tiled() {
    assert_eq!(insets(Decorations::Server, Some(px(20.))), Edges::default());
    assert_eq!(content_insets(Decorations::Server, None), Edges::default());
    assert_eq!(
        insets(client(Tiling::default()), None),
        Edges::all(SHADOW_ROOM)
    );
    assert_eq!(
        insets(client(Tiling::default()), Some(px(7.))),
        Edges::all(px(7.))
    );
    assert_eq!(insets(client(Tiling::tiled()), None), Edges::default());
    let left = insets(client(tiled(false, false, false, true)), Some(px(20.)));
    assert_eq!(
        left,
        Edges {
            top: px(20.),
            right: px(20.),
            bottom: px(20.),
            left: px(0.),
        }
    );
    let inside = content_insets(client(tiled(true, false, false, false)), Some(px(20.)));
    assert_eq!(
        inside,
        Edges {
            top: px(0.),
            right: px(20.) + LINE,
            bottom: px(20.) + LINE,
            left: px(20.) + LINE,
        }
    );
    assert_eq!(
        content_insets(client(Tiling::tiled()), None),
        Edges::default()
    );
    assert_eq!(
        content_insets(client(Tiling::default()), Some(px(20.))),
        Edges::all(px(20.) + LINE)
    );
}

const WINDOW: gpui::Size<Pixels> = size(px(800.), px(600.));

fn edge_at(x: f32, y: f32, tiling: Tiling) -> Option<ResizeEdge> {
    resize_edge(
        point(px(x), px(y)),
        WINDOW,
        Edges::all(px(20.)),
        &tiling,
        HIT,
    )
}

/// A press within the band astride a line not tiled resizes from it, a
/// corner before its edges; nowhere else, and never from a tiled side.
#[test]
fn a_press_on_the_line_resizes_from_that_edge() {
    let free = Tiling::default();
    for (x, y, edge) in [
        (20., 20., Some(ResizeEdge::TopLeft)),
        (780., 20., Some(ResizeEdge::TopRight)),
        (20., 580., Some(ResizeEdge::BottomLeft)),
        (780., 580., Some(ResizeEdge::BottomRight)),
        (400., 16., Some(ResizeEdge::Top)),
        (400., 24., Some(ResizeEdge::Top)),
        (400., 15., None),
        (400., 25., None),
        (400., 584., Some(ResizeEdge::Bottom)),
        (16., 300., Some(ResizeEdge::Left)),
        (784., 300., Some(ResizeEdge::Right)),
        (400., 300., None),
        // Along a line's length only, not out into the shadow beyond it.
        (10., 300., None),
        (400., 5., None),
        (795., 20., None),
        (800., 300., None),
        (17., 17., Some(ResizeEdge::TopLeft)),
        (15., 15., None),
    ] {
        assert_eq!(edge_at(x, y, free), edge, "at {x}, {y}");
    }
    let top_tiled = tiled(true, false, false, false);
    assert_eq!(edge_at(400., 20., top_tiled), None);
    assert_eq!(edge_at(20., 20., top_tiled), Some(ResizeEdge::Left));
    assert_eq!(edge_at(20., 300., Tiling::tiled()), None);
}

/// Each side not tiled shows its resize pointer along it, the corners last
/// so they stand over the edges; tiled all round, none.
#[test]
fn the_resize_pointers_stand_astride_each_free_line() {
    let at = Edges::all(px(20.));
    let all = zones(WINDOW, at, &Tiling::default(), HIT);
    let edges: Vec<ResizeEdge> = all.iter().map(|(edge, _)| *edge).collect();
    assert_eq!(
        edges,
        [
            ResizeEdge::Top,
            ResizeEdge::Bottom,
            ResizeEdge::Left,
            ResizeEdge::Right,
            ResizeEdge::TopLeft,
            ResizeEdge::TopRight,
            ResizeEdge::BottomLeft,
            ResizeEdge::BottomRight,
        ]
    );
    let top = all[0].1;
    assert_eq!(top.origin, point(px(16.), px(16.)));
    assert_eq!(top.size, size(px(768.), px(8.)));
    let bottom_right = all[7].1;
    assert_eq!(bottom_right.origin, point(px(776.), px(576.)));
    assert_eq!(bottom_right.size, size(px(8.), px(8.)));
    // Each zone hears what a press there resizes from.
    for (edge, bounds) in &all {
        let centre = bounds.center();
        let corner = matches!(
            edge,
            ResizeEdge::TopLeft
                | ResizeEdge::TopRight
                | ResizeEdge::BottomLeft
                | ResizeEdge::BottomRight
        );
        if corner {
            assert_eq!(
                resize_edge(centre, WINDOW, at, &Tiling::default(), HIT),
                Some(*edge)
            );
        }
    }
    assert!(zones(WINDOW, at, &Tiling::tiled(), HIT).is_empty());
    let left_tiled = zones(WINDOW, at, &tiled(false, false, false, true), HIT);
    assert_eq!(left_tiled.len(), 5);
}

/// With the system's decorations the frame draws its content as it is.
#[gpui::test]
fn the_systems_decorations_draw_the_content_alone(cx: &mut gpui::TestAppContext) {
    use gpui::{InteractiveElement as _, Styled as _};
    struct Page;
    impl gpui::Render for Page {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            super::Frame::new(gpui::div().debug_selector(|| "content".into()).size_full())
        }
    }
    cx.update(crate::init);
    let window = cx.add_window(|_, _| Page);
    let cx = gpui::VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let content = cx.debug_bounds("content").expect("drawn");
    #[expect(clippy::disallowed_methods, reason = "the content fills the window")]
    let viewport = cx.update(|window, _| window.viewport_size());
    assert_eq!(content.origin, point(px(0.), px(0.)));
    assert_eq!(content.size, viewport);
}
