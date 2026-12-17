//! Two scoped shells in one `egui::Context` (CHR-39): the main window's, and a second one drawn in an immediate
//! viewport of its own, as an app with a window per document does. A fake renderer stands in for eframe's: it
//! runs the child viewport's pass inside the root's, with input the test queues and its AccessKit tree kept, so
//! the test drives the child window as a person would. Each shell keeps its own panel widths and floating
//! widgets, and a close of the child window reaches only the child's shell.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use egui::accesskit::{Node, NodeId, Role, TreeUpdate};
use egui::{
    Event, Modifiers, PointerButton, Pos2, RawInput, Rect, ViewportBuilder, ViewportEvent,
    ViewportId, ViewportInfo, pos2, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_app::{Shell, Slots};
use ve_widget::context::Context;

/// The child window's viewport.
const CHILD: &str = "project window";
/// The child window's size.
const CHILD_SIZE: egui::Vec2 = vec2(1100.0, 500.0);
const STEP_DT: f64 = 1.0 / 60.0;

/// What the test and the fake renderer share about the child window.
#[derive(Default)]
struct Child {
    /// Input for the child's coming passes, one entry a pass.
    queued: Vec<Vec<Event>>,
    /// Ask the child window to close in its next pass, as its title bar's close button does.
    close: bool,
    /// The child's AccessKit tree as its passes updated it, by node.
    nodes: HashMap<NodeId, Node>,
    /// The root of that tree.
    root: Option<NodeId>,
    /// Passes run, for the child's clock.
    passes: u32,
}

impl Child {
    /// Takes in the nodes a pass changed.
    fn apply(&mut self, update: TreeUpdate) {
        if let Some(tree) = update.tree {
            self.root = Some(tree.root);
        }
        self.nodes.extend(update.nodes);
    }

    /// Every node of the tree now, from its root.
    fn live(&self) -> Vec<(NodeId, &Node)> {
        let mut out = Vec::new();
        let mut stack: Vec<NodeId> = self.root.into_iter().collect();
        while let Some(id) = stack.pop() {
            if let Some(node) = self.nodes.get(&id) {
                out.push((id, node));
                stack.extend(node.children().iter().rev());
            }
        }
        out
    }
}

/// The app: the main window's shell, and the project window's shell drawn in its own viewport.
#[derive(Default)]
struct Host {
    main: Option<Shell>,
    project: Option<Shell>,
    main_closing: bool,
    project_closing: bool,
}

/// Runs a child viewport's pass in place, as eframe's renderer does, with the queued input.
fn install_renderer(child: Rc<RefCell<Child>>) {
    egui::Context::set_immediate_viewport_renderer(move |ctx, mut viewport| {
        let (events, close, passes) = {
            let mut c = child.borrow_mut();
            let events = if c.queued.is_empty() {
                Vec::new()
            } else {
                c.queued.remove(0)
            };
            c.passes += 1;
            (events, std::mem::take(&mut c.close), c.passes)
        };
        let rect = Rect::from_min_size(Pos2::ZERO, CHILD_SIZE);
        let mut info = ViewportInfo {
            inner_rect: Some(rect),
            outer_rect: Some(rect),
            native_pixels_per_point: Some(1.0),
            focused: Some(true),
            ..ViewportInfo::default()
        };
        if close {
            info.events.push(ViewportEvent::Close);
        }
        let input = RawInput {
            viewport_id: viewport.ids.this,
            viewports: std::iter::once((viewport.ids.this, info)).collect(),
            screen_rect: Some(rect),
            time: Some(f64::from(passes) * STEP_DT),
            predicted_dt: STEP_DT as f32,
            events,
            ..RawInput::default()
        };
        let mut out = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
        // Textures are the root's renderer's: nothing here uploads them.
        out.textures_delta.clear();
        if let Some(update) = out.platform_output.accesskit_update {
            child.borrow_mut().apply(update);
        }
    });
}

fn harness() -> (Harness<'static, Host>, Rc<RefCell<Child>>) {
    let child = Rc::new(RefCell::new(Child::default()));
    install_renderer(child.clone());
    let mut h = Harness::builder()
        .with_size(vec2(1100.0, 500.0))
        .build_ui_state(
            |ui, host: &mut Host| {
                // eframe draws immediate viewports in windows of their own; egui's default embeds them.
                ui.ctx().set_embed_viewports(false);
                let main = host.main.get_or_insert_with(|| {
                    let options = crate::options().scope("main");
                    Shell::with_load(ui.ctx(), None, Context::new(Box::new(())), options)
                });
                host.main_closing |= main.show(ui, Slots::new()).closing;
                let (project, closing) = (&mut host.project, &mut host.project_closing);
                ui.ctx().show_viewport_immediate(
                    ViewportId::from_hash_of(CHILD),
                    ViewportBuilder::default().with_title("Project"),
                    |ui, _| {
                        let project = project.get_or_insert_with(|| {
                            let options = crate::options().scope("project");
                            Shell::with_load(ui.ctx(), None, Context::new(Box::new(())), options)
                        });
                        *closing |= project.show(ui, Slots::new()).closing;
                    },
                );
            },
            Host::default(),
        );
    h.run();
    (h, child)
}

/// Runs `n` passes of the root, each with one of the child's.
fn steps(h: &mut Harness<'_, Host>, n: usize) {
    for _ in 0..n {
        h.step();
    }
}

/// The child's node labelled `label`, the last one in its tree with `role` when given.
fn child_node(
    child: &Rc<RefCell<Child>>,
    label: &str,
    role: Option<Role>,
) -> Option<(NodeId, Node)> {
    let c = child.borrow();
    c.live()
        .into_iter()
        .rfind(|(_, n)| n.label() == Some(label) && role.is_none_or(|r| n.role() == r))
        .map(|(id, n)| (id, n.clone()))
}

/// The centre of the lowest of the child's nodes labelled `label`.
fn child_lowest(child: &Rc<RefCell<Child>>, label: &str) -> Pos2 {
    let c = child.borrow();
    let b = c
        .live()
        .into_iter()
        .filter(|(_, n)| n.label() == Some(label))
        .filter_map(|(_, n)| n.bounds())
        .max_by(|a, b| a.y0.total_cmp(&b.y0))
        .unwrap_or_else(|| panic!("no {label} in the project window"));
    pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
}

/// The centre of the child's node labelled `label`.
fn child_at(child: &Rc<RefCell<Child>>, label: &str, role: Option<Role>) -> Pos2 {
    let (_, node) = child_node(child, label, role)
        .unwrap_or_else(|| panic!("no {label} in the project window"));
    let b = node.bounds().expect("a node with bounds");
    pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
}

/// A primary click at `p` in the child window, a pass for the move, the press and the release.
fn child_click(h: &mut Harness<'_, Host>, child: &Rc<RefCell<Child>>, p: Pos2) {
    let button = |pressed| Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    child.borrow_mut().queued.extend([
        vec![Event::PointerMoved(p)],
        vec![button(true)],
        vec![button(false)],
    ]);
    steps(h, 6);
}

/// A drag in the child window from `from` by `by`.
fn child_drag(h: &mut Harness<'_, Host>, child: &Rc<RefCell<Child>>, from: Pos2, by: egui::Vec2) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    child.borrow_mut().queued.extend([
        vec![Event::PointerMoved(from)],
        vec![button(from, true)],
        vec![Event::PointerMoved(from + by)],
        vec![button(from + by, false)],
    ]);
    steps(h, 6);
}

/// The x of the left panel's resize handle in the main window.
fn main_edge(h: &Harness<'_, Host>) -> f32 {
    h.get_by_label("Resize Navigation").rect().center().x
}

/// Both side panels resize on their own; the same widget pops out of each shell's tiles, and a resize of one
/// floating window leaves the other as it was: their window ids are apart.
#[test]
fn two_shells_keep_their_panels_and_floating_widgets_apart() {
    let (mut h, child) = harness();
    let main_start = main_edge(&h);
    let child_start = child_at(&child, "Resize Navigation", None).x;

    let from = pos2(main_start, 300.0);
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    h.hover_at(from + vec2(80.0, 0.0));
    h.step();
    h.drop_at(from + vec2(80.0, 0.0));
    h.run();
    child_drag(&mut h, &child, pos2(child_start, 300.0), vec2(-40.0, 0.0));
    let main_now = main_edge(&h);
    let child_now = child_at(&child, "Resize Navigation", None).x;
    assert!(
        (main_now - main_start - 80.0).abs() <= 2.0,
        "main grew: {main_now}"
    );
    assert!(
        (child_start - child_now - 40.0).abs() <= 2.0,
        "the project window's shrank on its own: {child_now}"
    );

    // The lower widget of the main window pops out through its menu.
    let menu = h
        .query_all_by_label("☰")
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("a widget menu");
    menu.click();
    h.run();
    h.get_by_label("Pop out as a window").click();
    h.run();
    // And the same one of the project window, through its own.
    let menu = child_lowest(&child, "☰");
    child_click(&mut h, &child, menu);
    let entry = child_at(&child, "Pop out as a window", Some(Role::Button));
    child_click(&mut h, &child, entry);

    let floating = |s: &Shell| s.frames().filter(|f| f.placement.floating).count();
    let host = h.state();
    let (main, project) = (
        host.main.as_ref().expect("made"),
        host.project.as_ref().expect("made"),
    );
    assert_eq!(floating(main), 1, "one floating widget in the main shell");
    assert_eq!(floating(project), 1, "one in the project shell");
    // The same parts of the two shells have egui ids apart: AccessKit's node id is the widget's egui id.
    for label in [
        "Resize Navigation",
        "Search or run a command",
        "resize corner",
        "Left panel",
    ] {
        // The consumer's full id holds the tree's own node id in its upper half.
        let main_id =
            NodeId((u128::from(h.get_by_label(label).accesskit_node().id()) >> 64) as u64);
        let (child_id, _) = child_node(&child, label, None)
            .unwrap_or_else(|| panic!("no {label} in the project window"));
        assert_ne!(main_id, child_id, "{label}: one id in both windows");
    }
    assert!((main_edge(&h) - main_now).abs() < 1.0, "the widths held");

    let before = h.get_by_label("resize corner").rect().center();
    let corner = child_at(&child, "resize corner", None);
    child_drag(&mut h, &child, corner, vec2(-150.0, -80.0));
    h.run();
    let moved = child_at(&child, "resize corner", None) - corner;
    assert!(
        (moved - vec2(-150.0, -80.0)).length() <= 2.0,
        "the project window's floating widget shrank: {moved:?}"
    );
    let main_corner = h.get_by_label("resize corner").rect().center();
    assert_eq!(main_corner, before, "the main window's kept its size");
}

/// A close of the project window closes only the project's shell; the main window's stays.
#[test]
fn closing_the_child_window_reaches_only_its_shell() {
    let (mut h, child) = harness();
    child.borrow_mut().close = true;
    steps(&mut h, 3);
    assert!(h.state().project_closing, "the project shell closes");
    assert!(!h.state().main_closing, "the main one does not");
    assert!(h.query_by_label("Quit Shell demo?").is_none());
}
