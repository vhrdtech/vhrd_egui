//! The glow edge (FRM-20): the light follows the pointer and repaints only while it glides, a spin runs until
//! motion is reduced, the body keeps its size, a bare frame has nothing to light, and the frames page picks it.

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotOptions};
use ve_demo::pages::frame::{Axes, Demo, Opts, Playground, Scale};
use ve_frame::{Edge, FrameState, GlowMode, Shape, SizeHints, WidgetFrame};

/// One frame per edge and shape, side by side, and what each drew.
struct Row {
    edges: Vec<(Edge, Shape)>,
    bare: bool,
    states: Vec<FrameState>,
    bodies: Vec<Rect>,
    frames: Vec<Rect>,
}

impl Row {
    fn new(edges: impl IntoIterator<Item = (Edge, Shape)>) -> Self {
        let edges: Vec<_> = edges.into_iter().collect();
        Self {
            states: vec![FrameState::default(); edges.len()],
            edges,
            bare: false,
            bodies: Vec::new(),
            frames: Vec::new(),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        self.bodies.clear();
        self.frames.clear();
        ui.horizontal_top(|ui| {
            for (k, ((edge, shape), state)) in self.edges.iter().zip(&mut self.states).enumerate() {
                // a frame lays itself out top-down: each in a column of its own
                let r = ui
                    .allocate_ui_with_layout(
                        vec2(150.0, 100.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            // one title for every edge: the title's width shapes a hexagon
                            WidgetFrame::new("frame")
                                .id_salt(k)
                                .sizes(SizeHints::new([110.0, 40.0], [110.0, 40.0], [110.0, 40.0]))
                                .shape(*shape)
                                .bare(self.bare)
                                .edge(*edge)
                                .show(ui, state, |ui, _| {
                                    ui.label(edge.label());
                                })
                        },
                    )
                    .inner;
                self.bodies.push(r.body_rect);
                self.frames.push(r.response.rect);
            }
        });
    }
}

const FOLLOW: Edge = Edge::Glow(GlowMode::Follow);
const SPIN: Edge = Edge::Glow(GlowMode::Spin);
const STILL: Edge = Edge::Glow(GlowMode::Still);

/// Frames of 1/60 s with animations on (kittest starts with them off), so a step count measures a glide.
fn harness(row: Row, animated: bool) -> Harness<'static, Row> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(640.0, 140.0))
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(120)
        .build_ui_state(|ui, row: &mut Row| row.ui(ui), row);
    let time = if animated { 1.0 / 12.0 } else { 0.0 };
    h.ctx.all_styles_mut(|s| s.animation_time = time);
    h.hover_at(pos2(630.0, 130.0));
    // a spin never comes to rest: a few frames, not `run`
    h.run_steps(4);
    h
}

fn inside(h: &Harness<'_, Row>, k: usize, at: Vec2) -> Pos2 {
    let frame = h.state().frames[k];
    frame.min + at * frame.size()
}

#[test]
fn the_light_glides_to_the_pointer_and_rests_after() {
    let mut h = harness(Row::new([(FOLLOW, Shape::Rect)]), true);
    let p = inside(&h, 0, vec2(0.8, 0.7));
    h.hover_at(p);
    let steps = h.run();
    // the panel time, 0.18 s at 60 frames a second, with a frame or two of slack either side
    assert!((9..=14).contains(&steps), "glide: {steps} frames");
    // a still pointer asks for nothing more
    assert!(h.run() <= 1, "rests once there");
    let away = pos2(630.0, 130.0);
    h.hover_at(away);
    let back = h.run();
    assert!(
        (9..=14).contains(&back),
        "back to its corner: {back} frames"
    );
}

/// Frames until rest after the pointer moves onto the first frame.
fn settle_after_hover(row: Row, animated: bool) -> u64 {
    let mut h = harness(row, animated);
    h.run();
    let p = inside(&h, 0, vec2(0.8, 0.7));
    h.hover_at(p);
    h.run()
}

#[test]
fn reduced_motion_puts_the_light_there_at_once_and_stops_the_spin() {
    let shapes = |edge| [(edge, Shape::Rect), (edge, Shape::Hex)];
    let plain = settle_after_hover(Row::new(shapes(Edge::Plain)), false);
    for edge in [FOLLOW, SPIN, STILL] {
        let lit = settle_after_hover(Row::new(shapes(edge)), false);
        assert_eq!(lit, plain, "{edge:?}: no frames beyond a plain edge's");
    }
}

#[test]
fn a_spin_keeps_repainting_while_motion_is_on() {
    let mut h = harness(Row::new([(STILL, Shape::Rect)]), true);
    h.run();
    assert!(h.run() <= 1, "a still light repaints nothing");
    let mut h = harness(Row::new([(SPIN, Shape::Rect)]), true);
    assert!(h.try_run().is_err(), "a spin never comes to rest");
}

#[test]
fn the_body_keeps_its_size_with_a_glow() {
    let shapes = [Shape::Rect, Shape::Hex];
    let plain = harness(Row::new(shapes.map(|s| (Edge::Plain, s))), false);
    for edge in [FOLLOW, SPIN, STILL] {
        let lit = harness(Row::new(shapes.map(|s| (edge, s))), false);
        assert_eq!(lit.state().bodies, plain.state().bodies, "{edge:?}: body");
        assert_eq!(lit.state().frames, plain.state().frames, "{edge:?}: frame");
    }
}

/// Shapes the last frame painted.
fn shape_count(h: &Harness<'_, Row>) -> usize {
    h.output().shapes.len()
}

#[test]
fn a_glow_paints_over_a_frame_but_a_bare_one_has_nothing_to_light() {
    let plain = harness(Row::new([(Edge::Plain, Shape::Rect)]), false);
    let lit = harness(Row::new([(STILL, Shape::Rect)]), false);
    assert!(
        shape_count(&lit) > shape_count(&plain),
        "the glow adds its rings"
    );
    let mut bare = Row::new([(STILL, Shape::Rect)]);
    bare.bare = true;
    let mut bare_plain = Row::new([(Edge::Plain, Shape::Rect)]);
    bare_plain.bare = true;
    let (bare, bare_plain) = (harness(bare, false), harness(bare_plain, false));
    assert_eq!(
        shape_count(&bare),
        shape_count(&bare_plain),
        "a bare frame: no glow"
    );
}

#[test]
fn the_frames_page_picks_an_edge_and_says_what_each_does() {
    let pg = Playground::with([Demo::new(Opts::ALL, Scale::Medium)]);
    let mut h = Harness::builder()
        .with_size(vec2(1100.0, 500.0))
        .build_ui_state(|ui, pg: &mut Playground| pg.ui(ui), pg);
    h.run();
    assert_eq!(Axes::of(&h.ctx).edge, Edge::Plain);
    h.get_by_label("edge").click();
    h.run();
    h.get_by_label("glow: spin").hover();
    for _ in 0..8 {
        h.step(); // tooltips show after a short delay
    }
    assert!(
        h.query_by_label_contains("runs round the edge").is_some(),
        "the entry's tooltip says what it shows"
    );
    h.get_by_label("glow: spin").click();
    h.run();
    assert_eq!(Axes::of(&h.ctx).edge, SPIN);
}

/// Every glow on both shapes, the first lit from the pointer, at `ppp` in `theme`.
fn glow_snapshot(theme: egui::Theme, ppp: f32, name: &str) {
    let row = Row::new([
        (FOLLOW, Shape::Rect),
        (SPIN, Shape::Rect),
        (STILL, Shape::Rect),
        (FOLLOW, Shape::Hex),
    ]);
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(700.0, 110.0))
        .with_pixels_per_point(ppp)
        .with_theme(theme)
        .build_ui_state(|ui, row: &mut Row| row.ui(ui), row);
    h.run();
    let p = inside(&h, 0, vec2(0.85, 0.75));
    h.hover_at(p);
    h.run();
    h.snapshot_options(name, &SnapshotOptions::new().max_failed_pixels(40));
}

#[test]
fn snapshot_glow_dark_1x() {
    glow_snapshot(egui::Theme::Dark, 1.0, "glow_dark_1x");
}

#[test]
fn snapshot_glow_dark_2x() {
    glow_snapshot(egui::Theme::Dark, 2.0, "glow_dark_2x");
}

#[test]
fn snapshot_glow_light_1x() {
    glow_snapshot(egui::Theme::Light, 1.0, "glow_light_1x");
}

#[test]
fn snapshot_glow_light_2x() {
    glow_snapshot(egui::Theme::Light, 2.0, "glow_light_2x");
}
