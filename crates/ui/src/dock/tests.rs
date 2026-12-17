//! The dock as the app drives it: mounts, sizes, drags, zooms and clicks
//! leave the three panels in the boxes a frozen table holds, the sizes read
//! back, the layout changes heard and the panel focused. The table was the
//! library's area, driven the same, while ours agreed with it.

use super::{DockPanel, Side};
use gpui::{
    AnyView, App, AppContext as _, Bounds, Context, Entity, EntityId, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels,
    Point, Render, Styled as _, Subscription, TestAppContext, VisualTestContext, Window, div,
    point, px, size,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A panel that can be hidden, drawn as a box its name finds.
struct Probe {
    name: &'static str,
    focus: FocusHandle,
    shown: bool,
    renders: Rc<Cell<usize>>,
    /// Each width its box was laid out at, in turn.
    widths: Rc<RefCell<Vec<Pixels>>>,
}

impl DockPanel for Probe {
    fn panel_name(&self) -> &'static str {
        self.name
    }

    fn panel_visible(&self, _: &App) -> bool {
        self.shown
    }
}

crate::dock_panel!(Probe);

impl Focusable for Probe {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let name = self.name;
        let widths = self.widths.clone();
        div()
            .size_full()
            .track_focus(&self.focus)
            .debug_selector(move || name.into())
            .child(
                gpui::canvas(
                    move |bounds, _, _| {
                        let mut widths = widths.borrow_mut();
                        if widths.last() != Some(&bounds.size.width) {
                            widths.push(bounds.size.width);
                        }
                    },
                    |_, _, _, _| {},
                )
                .size_full(),
            )
    }
}

/// What the shell asks of a dock, said once for both.
trait Api: Clone + 'static {
    fn make(chat: EntityId, window: &mut Window, cx: &mut App) -> Self;
    fn view(&self) -> AnyView;
    fn heard<T: 'static>(
        &self,
        cx: &mut Context<T>,
        changed: impl Fn(&mut T, &mut Context<T>) + 'static,
    ) -> Subscription;
    fn mount_center(
        &self,
        a: &Entity<Probe>,
        b: &Entity<Probe>,
        w: Pixels,
        window: &mut Window,
        cx: &mut App,
    );
    fn mount_bottom(&self, p: &Entity<Probe>, h: Pixels, window: &mut Window, cx: &mut App);
    fn remove_bottom(&self, window: &mut Window, cx: &mut App);
    fn set_workbench_width(&self, w: Pixels, window: &mut Window, cx: &mut App);
    fn set_size(&self, h: Pixels, window: &mut Window, cx: &mut App);
    fn zoom_in(&self, side: Side, id: EntityId, window: &mut Window, cx: &mut App);
    fn zoom_out(&self, window: &mut Window, cx: &mut App);
    fn refresh(&self, cx: &mut App);
    fn reads(&self, cx: &App) -> Reads;
}

/// What the shell reads back.
#[derive(Debug, PartialEq)]
struct Reads {
    open: bool,
    height: Option<Pixels>,
    drawn: gpui::Size<Pixels>,
    workbench: Option<Pixels>,
    chat: Option<Pixels>,
}

macro_rules! api {
    ($dock:ty) => {
        impl Api for $dock {
            fn make(chat: EntityId, window: &mut Window, cx: &mut App) -> Self {
                <$dock>::new(chat, window, cx)
            }
            fn view(&self) -> AnyView {
                <$dock>::view(self)
            }
            fn heard<T: 'static>(
                &self,
                cx: &mut Context<T>,
                changed: impl Fn(&mut T, &mut Context<T>) + 'static,
            ) -> Subscription {
                self.on_layout_changed(cx, changed)
            }
            fn mount_center(
                &self,
                a: &Entity<Probe>,
                b: &Entity<Probe>,
                w: Pixels,
                window: &mut Window,
                cx: &mut App,
            ) {
                <$dock>::mount_center(self, a, b, w, window, cx)
            }
            fn mount_bottom(
                &self,
                p: &Entity<Probe>,
                h: Pixels,
                window: &mut Window,
                cx: &mut App,
            ) {
                <$dock>::mount_bottom(self, p, h, window, cx)
            }
            fn remove_bottom(&self, window: &mut Window, cx: &mut App) {
                <$dock>::remove_bottom(self, window, cx)
            }
            fn set_workbench_width(&self, w: Pixels, window: &mut Window, cx: &mut App) {
                <$dock>::set_workbench_width(self, w, window, cx)
            }
            fn set_size(&self, h: Pixels, window: &mut Window, cx: &mut App) {
                <$dock>::set_size(self, Side::Bottom, h, window, cx)
            }
            fn zoom_in(&self, side: Side, id: EntityId, window: &mut Window, cx: &mut App) {
                <$dock>::zoom_in(self, side, id, window, cx)
            }
            fn zoom_out(&self, window: &mut Window, cx: &mut App) {
                <$dock>::zoom_out(self, window, cx)
            }
            fn refresh(&self, cx: &mut App) {
                <$dock>::refresh(self, cx)
            }
            fn reads(&self, cx: &App) -> Reads {
                Reads {
                    open: self.is_open(Side::Bottom, cx),
                    height: self.size(Side::Bottom, cx),
                    drawn: self.size_drawn(cx),
                    workbench: self.workbench_width(cx),
                    chat: self.chat_width(cx),
                }
            }
        }
    };
}

api!(super::Dock);

/// The window's view: the dock, counting the layout changes it says.
struct Host<D> {
    dock: D,
    _heard: Option<Subscription>,
}

impl<D: Api> Render for Host<D> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.dock.view())
    }
}

struct Rig<'a, D> {
    dock: D,
    chat: Entity<Probe>,
    workbench: Entity<Probe>,
    terminal: Entity<Probe>,
    changes: Rc<Cell<usize>>,
    cx: &'a mut VisualTestContext,
}

/// What one step leaves.
#[derive(Debug, PartialEq)]
struct Seen {
    reads: Reads,
    boxes: [Option<Bounds<Pixels>>; 3],
    changes: usize,
    focused: Option<&'static str>,
}

impl Seen {
    /// The step as the frozen table writes it: open, height, drawn size,
    /// the workbench's and the chat's widths; each panel's box; the layout
    /// changes heard; the panel focused.
    fn line(&self) -> String {
        let n = |p: Pixels| format!("{:?}", p / px(1.));
        let maybe = |p: Option<Pixels>| p.map_or("-".into(), n);
        let r = &self.reads;
        let boxes: Vec<String> = self
            .boxes
            .iter()
            .map(|b| {
                b.map_or("-".into(), |b| {
                    format!(
                        "{},{},{},{}",
                        n(b.origin.x),
                        n(b.origin.y),
                        n(b.size.width),
                        n(b.size.height)
                    )
                })
            })
            .collect();
        format!(
            "{} {} {}x{} {} {} | {} | {} | {}",
            r.open,
            maybe(r.height),
            n(r.drawn.width),
            n(r.drawn.height),
            maybe(r.workbench),
            maybe(r.chat),
            boxes.join(" "),
            self.changes,
            self.focused.unwrap_or("-"),
        )
    }
}

/// The lines of the frozen table under `[name]`. The table was taken from
/// our dock while the library's area, driven the same, agreed with it.
fn frozen(name: &str) -> Vec<&'static str> {
    let head = format!("[{name}]");
    include_str!("frozen.txt")
        .lines()
        .skip_while(|line| *line != head)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .collect()
}

impl<D: Api> Rig<'_, D> {
    fn draw(&mut self) {
        self.cx.run_until_parked();
        for _ in 0..3 {
            self.cx.update(|window, _| window.refresh());
            self.cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    fn act(&mut self, act: impl FnOnce(&D, &mut Window, &mut App)) {
        let dock = self.dock.clone();
        self.cx.update(|window, cx| act(&dock, window, cx));
        self.draw();
    }

    fn show(&mut self, which: &Entity<Probe>, shown: bool) {
        let (which, dock) = (which.clone(), self.dock.clone());
        self.cx.update(|_, cx| {
            which.update(cx, |probe, cx| {
                probe.shown = shown;
                cx.notify();
            });
            dock.refresh(cx);
        });
        self.draw();
    }

    fn drag(&mut self, from: Point<Pixels>, through: &[Point<Pixels>]) {
        let none = Modifiers::default();
        self.cx.simulate_mouse_down(from, MouseButton::Left, none);
        self.draw();
        for &to in through {
            self.cx
                .simulate_mouse_move(to, Some(MouseButton::Left), none);
            self.draw();
        }
        let end = *through.last().unwrap_or(&from);
        self.cx.simulate_mouse_up(end, MouseButton::Left, none);
        self.draw();
    }

    fn click(&mut self, at: Point<Pixels>) {
        self.cx.simulate_click(at, Modifiers::default());
        self.draw();
    }

    fn bounds(&mut self, name: &'static str) -> Option<Bounds<Pixels>> {
        self.cx.debug_bounds(name)
    }

    fn seen(&mut self) -> Seen {
        let dock = self.dock.clone();
        let reads = self.cx.update(|_, cx| dock.reads(cx));
        let boxes = ["chat", "workbench", "terminal"].map(|name| self.bounds(name));
        let probes = [&self.chat, &self.workbench, &self.terminal].map(Clone::clone);
        let focused = self.cx.update(|window, cx| {
            probes
                .iter()
                .find(|probe| probe.read(cx).focus.is_focused(window))
                .map(|probe| probe.read(cx).name)
        });
        Seen {
            reads,
            boxes,
            changes: self.changes.get(),
            focused,
        }
    }
}

fn rig<D: Api>(cx: &mut TestAppContext) -> Rig<'_, D> {
    let made = |name: &'static str, cx: &mut App| {
        cx.new(|cx| Probe {
            name,
            focus: cx.focus_handle(),
            shown: true,
            renders: Rc::default(),
            widths: Rc::default(),
        })
    };
    let chat = cx.update(|cx| made("chat", cx));
    let workbench = cx.update(|cx| made("workbench", cx));
    let terminal = cx.update(|cx| made("terminal", cx));
    let changes = Rc::new(Cell::new(0));
    let chat_id = chat.entity_id();
    let counted = changes.clone();
    let (host, cx) = cx.add_window_view(move |window, cx| {
        let dock = D::make(chat_id, window, cx);
        let heard = dock.heard(cx, move |_: &mut Host<D>, _| counted.set(counted.get() + 1));
        Host {
            dock,
            _heard: Some(heard),
        }
    });
    let dock = cx.update(|_, cx| host.read(cx).dock.clone());
    cx.simulate_resize(size(px(1400.), px(900.)));
    let (a, b, t) = (chat.clone(), workbench.clone(), terminal.clone());
    cx.update(|window, cx| {
        dock.mount_center(&a, &b, px(500.), window, cx);
        dock.mount_bottom(&t, px(200.), window, cx);
    });
    let mut rig = Rig {
        dock,
        chat,
        workbench,
        terminal,
        changes,
        cx,
    };
    rig.draw();
    // As the shell does on every frame once the area is measured: until then
    // the conversation's slot has no size, and the two docks share the centre
    // differently (the library's let the Workbench's slot grow).
    rig.act(|dock, window, cx| dock.set_workbench_width(px(500.), window, cx));
    rig
}

/// `play` on the dock in a window of its own; every step as the frozen
/// table's section `name` says.
fn as_frozen(cx: &mut TestAppContext, name: &str, play: impl Fn(&mut dyn Player) -> Vec<Seen>) {
    let drawn: Vec<String> = play(&mut rig::<super::Dock>(cx))
        .iter()
        .map(Seen::line)
        .collect();
    let frozen = frozen(name);
    for (step, (drawn, frozen)) in drawn.iter().zip(&frozen).enumerate() {
        assert_eq!(drawn, frozen, "[{name}] step {step}");
    }
    assert_eq!(drawn.len(), frozen.len(), "[{name}]");
}

/// A rig of either dock, as `play` drives it.
trait Player {
    fn seen(&mut self) -> Seen;
    fn act(&mut self, act: Act);
}

/// What a step does.
enum Act {
    Width(Pixels),
    Height(Pixels),
    Show(&'static str, bool),
    /// The centre's divider dragged by `dx` in two moves.
    DragDivider(Pixels),
    /// The dock's edge dragged by `dy` in two moves.
    DragEdge(Pixels),
    Zoom(Side, &'static str),
    ZoomOut,
    Remove,
    Mount(Pixels),
    /// A click in the gap left of a panel's box.
    ClickGap(&'static str),
}

impl<D: Api> Player for Rig<'_, D> {
    fn seen(&mut self) -> Seen {
        Rig::seen(self)
    }

    fn act(&mut self, act: Act) {
        let probe = |rig: &Self, name: &str| match name {
            "chat" => rig.chat.clone(),
            "workbench" => rig.workbench.clone(),
            _ => rig.terminal.clone(),
        };
        match act {
            Act::Width(w) => self.act(|dock, window, cx| dock.set_workbench_width(w, window, cx)),
            Act::Height(h) => self.act(|dock, window, cx| dock.set_size(h, window, cx)),
            Act::Show(name, shown) => {
                let which = probe(self, name);
                self.show(&which, shown)
            }
            Act::DragDivider(dx) => {
                let right = self.bounds("workbench").expect("drawn").left();
                // The slot starts a gap and a hairline before its panel.
                let seam = right - self.region_gap() - px(1.);
                let at = |x| point(x, px(300.));
                self.drag(at(seam - px(2.)), &[at(seam + dx / 2.), at(seam + dx)]);
            }
            Act::DragEdge(dy) => {
                let top = self.bounds("terminal").expect("drawn").top();
                let edge = top - self.region_gap() - px(1.);
                let at = |y| point(px(700.), y);
                self.drag(at(edge + px(2.)), &[at(edge + dy / 2.), at(edge + dy)]);
            }
            Act::Zoom(side, name) => {
                let id = probe(self, name).entity_id();
                self.act(|dock, window, cx| dock.zoom_in(side, id, window, cx))
            }
            Act::ZoomOut => self.act(|dock, window, cx| dock.zoom_out(window, cx)),
            Act::Remove => self.act(|dock, window, cx| dock.remove_bottom(window, cx)),
            Act::Mount(h) => {
                let terminal = self.terminal.clone();
                self.act(|dock, window, cx| dock.mount_bottom(&terminal, h, window, cx))
            }
            Act::ClickGap(name) => {
                let left = self.bounds(name).expect("drawn");
                let at = point(left.left() - px(2.), left.center().y);
                self.click(at)
            }
        }
    }
}

impl<D: Api> Rig<'_, D> {
    fn region_gap(&mut self) -> Pixels {
        self.cx
            .update(|window, _| crate::tokens::REGION_GAP.to_pixels(window.rem_size()))
    }
}

fn steps(rig: &mut dyn Player, acts: Vec<Act>) -> Vec<Seen> {
    let mut seen = vec![rig.seen()];
    for act in acts {
        rig.act(act);
        seen.push(rig.seen());
    }
    seen
}

#[gpui::test]
fn the_centre_lays_out_and_hides_as_the_table_says(cx: &mut TestAppContext) {
    cx.update(crate::init);
    as_frozen(cx, "centre", |rig| {
        steps(
            rig,
            vec![
                Act::Width(px(600.)),
                Act::Width(px(600.)),
                Act::Show("workbench", false),
                Act::Show("workbench", true),
                Act::Show("chat", false),
                Act::Show("chat", true),
                Act::Width(px(380.)),
            ],
        )
    });
}

#[gpui::test]
fn the_dividers_and_the_dock_drag_as_the_table_says(cx: &mut TestAppContext) {
    cx.update(crate::init);
    as_frozen(cx, "drag", |rig| {
        steps(
            rig,
            vec![
                Act::Width(px(600.)),
                Act::DragDivider(px(-80.)),
                Act::DragDivider(px(200.)),
                Act::DragDivider(px(-2000.)),
                Act::DragEdge(px(-150.)),
                Act::DragEdge(px(400.)),
                Act::DragEdge(px(-2000.)),
            ],
        )
    });
}

#[gpui::test]
fn the_dock_sizes_and_remounts_as_the_table_says(cx: &mut TestAppContext) {
    cx.update(crate::init);
    as_frozen(cx, "sizes", |rig| {
        steps(
            rig,
            vec![
                Act::Height(px(300.)),
                Act::Height(px(300.)),
                Act::Height(px(50.)),
                Act::Remove,
                Act::Remove,
                Act::Mount(px(250.)),
                Act::Mount(px(250.)),
            ],
        )
    });
}

#[gpui::test]
fn a_zoom_fills_the_area_as_the_table_says(cx: &mut TestAppContext) {
    cx.update(crate::init);
    as_frozen(cx, "zoom", |rig| {
        steps(
            rig,
            vec![
                Act::Zoom(Side::Center, "chat"),
                Act::ZoomOut,
                Act::Zoom(Side::Bottom, "terminal"),
                Act::Zoom(Side::Center, "terminal"),
                Act::Remove,
                Act::Mount(px(200.)),
                Act::Show("chat", false),
                Act::Zoom(Side::Center, "chat"),
                Act::Show("chat", true),
                Act::Zoom(Side::Center, "workbench"),
                Act::Zoom(Side::Center, "chat"),
                Act::ZoomOut,
            ],
        )
    });
}

#[gpui::test]
fn a_press_in_a_box_gap_focuses_its_panel_as_the_table_says(cx: &mut TestAppContext) {
    cx.update(crate::init);
    as_frozen(cx, "gap", |rig| {
        steps(
            rig,
            vec![
                Act::ClickGap("workbench"),
                Act::ClickGap("terminal"),
                Act::ClickGap("chat"),
            ],
        )
    });
}

/// The dock drawn again draws the conversation again, and every other panel
/// from its last frame, as the library's area did.
#[gpui::test]
fn only_the_conversation_is_drawn_live(cx: &mut TestAppContext) {
    cx.update(crate::init);
    fn redrawn<D: Api>(cx: &mut TestAppContext) -> [usize; 3] {
        let rig = rig::<D>(cx);
        let probes = [&rig.chat, &rig.workbench, &rig.terminal].map(Clone::clone);
        let counts = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| probes.each_ref().map(|probe| probe.read(cx).renders.get()))
        };
        let before = counts(rig.cx);
        let dock = rig.dock.clone();
        rig.cx.update(|_, cx| dock.refresh(cx));
        rig.cx.update(|window, cx| window.draw(cx).clear(cx));
        let after = counts(rig.cx);
        [0, 1, 2].map(|i| after[i] - before[i])
    }
    let ours = redrawn::<super::Dock>(cx);
    assert!(ours[0] > 0 && ours[1..] == [0, 0], "{ours:?}");
}

/// A move with no button pressed is a release the dock never heard, as when
/// its edge was not drawn at the time: the drag ends there, heard once, and
/// later moves resize nothing. The library's area kept following.
#[gpui::test]
fn a_move_with_no_button_lets_go_of_the_dock_edge(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let mut rig = rig::<super::Dock>(cx);
    let top = rig.bounds("terminal").expect("drawn").top();
    let edge = top - rig.region_gap() - px(1.);
    let at = |y| point(px(700.), y);
    let none = Modifiers::default();
    let changes = rig.changes.get();
    rig.cx
        .simulate_mouse_down(at(edge + px(2.)), MouseButton::Left, none);
    rig.draw();
    for dy in [px(-50.), px(-100.)] {
        rig.cx
            .simulate_mouse_move(at(edge + dy), Some(MouseButton::Left), none);
        rig.draw();
    }
    let dragged = rig.bounds("terminal");
    assert_ne!(dragged.map(|b| b.top()), Some(top), "the edge moved");
    for dy in [px(-200.), px(-300.)] {
        rig.cx.simulate_mouse_move(at(edge + dy), None, none);
        rig.draw();
    }
    assert_eq!(rig.bounds("terminal"), dragged);
    assert_eq!(rig.changes.get(), changes + 1);
    // GPUI's drag let go too: the next press drags at once, no click first.
    assert!(!rig.cx.update(|_, cx| cx.has_active_drag()));
    let edge = dragged.expect("drawn").top() - rig.region_gap() - px(1.);
    rig.cx
        .simulate_mouse_down(at(edge + px(2.)), MouseButton::Left, none);
    rig.draw();
    for dy in [px(30.), px(60.)] {
        rig.cx
            .simulate_mouse_move(at(edge + dy), Some(MouseButton::Left), none);
        rig.draw();
    }
    assert_ne!(rig.bounds("terminal"), dragged, "the edge moved again");
    rig.cx
        .simulate_mouse_up(at(edge + px(60.)), MouseButton::Left, none);
    rig.draw();
    assert_eq!(rig.changes.get(), changes + 2);
}

/// The shell beside its rail: every frame it asks for the Workbench's slot
/// at the width wanted, from the area as last measured, as the app does.
struct Railed<D> {
    dock: D,
    rail: crate::SplitState,
}

impl<D: Api> Render for Railed<D> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.dock.set_workbench_width(px(400.), window, cx);
        crate::h_resizable("rail-split")
            .with_state(&self.rail)
            .child(
                crate::split_panel()
                    .size(px(200.))
                    .size_range(px(150.)..px(400.))
                    .fixed()
                    .child(div()),
            )
            .child(crate::split_panel().child(div().size_full().child(self.dock.view())))
    }
}

/// Every width the Workbench is drawn at while the rail's divider is dragged
/// from 200 to 300 and back, a frame at a time.
fn widths_through_a_rail_drag<D: Api>(cx: &mut TestAppContext) -> (Vec<Pixels>, Vec<Pixels>) {
    let made = |name: &'static str, cx: &mut App| {
        cx.new(|cx| Probe {
            name,
            focus: cx.focus_handle(),
            shown: true,
            renders: Rc::default(),
            widths: Rc::default(),
        })
    };
    let chat = cx.update(|cx| made("chat", cx));
    let workbench = cx.update(|cx| made("workbench", cx));
    let chat_id = chat.entity_id();
    let (host, cx) = cx.add_window_view(move |window, cx| Railed {
        dock: D::make(chat_id, window, cx),
        rail: crate::SplitState::new(cx),
    });
    cx.simulate_resize(size(px(1400.), px(900.)));
    let dock = cx.update(|_, cx| host.read(cx).dock.clone());
    let (a, b) = (chat.clone(), workbench.clone());
    cx.update(|window, cx| dock.mount_center(&a, &b, px(400.), window, cx));
    let frames = |cx: &mut VisualTestContext| {
        for _ in 0..4 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.run_until_parked();
        }
    };
    frames(cx);
    workbench.read_with(cx, |probe, _| probe.widths.borrow_mut().clear());
    chat.read_with(cx, |probe, _| probe.widths.borrow_mut().clear());
    let none = Modifiers::default();
    let at = |x| point(px(x), px(300.));
    cx.simulate_mouse_down(at(199.), MouseButton::Left, none);
    frames(cx);
    for x in [210., 230., 260., 300., 280., 240., 205.] {
        cx.simulate_mouse_move(at(x), Some(MouseButton::Left), none);
        frames(cx);
    }
    cx.simulate_mouse_up(at(205.), MouseButton::Left, none);
    frames(cx);
    let widths = |probe: &Entity<Probe>, cx: &mut VisualTestContext| {
        probe.read_with(cx, |probe, _| probe.widths.borrow().clone())
    };
    (widths(&workbench, cx), widths(&chat, cx))
}

/// Dragging the rail's divider moves only the conversation: the Workbench
/// keeps the width the shell asks for on every frame. The library's area let
/// the Workbench's slot take each change first, for a frame, and back.
#[gpui::test]
fn the_workbench_keeps_its_width_while_the_rail_is_dragged(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (workbench, chat) = widths_through_a_rail_drag::<super::Dock>(cx);
    assert!(chat.len() > 1, "the drag moved the conversation: {chat:?}");
    assert!(workbench.len() <= 1, "the Workbench moved: {workbench:?}");
}
