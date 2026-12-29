//! The sandbox app: a `ve_settle::World` with real `ve_frame` widgets on
//! its bodies (`ve_settle::frames`, SETL-7), the frame playground's demo
//! widgets on the `ve_backdrop` grid, a slider on every parameter and a
//! debug overlay (SETL-2). Two scenes: rectangles and hexagons. It has no
//! shell: where every OS window runs by itself (Wayland), a frame sent to a
//! new one stays inside the main window.
//!
//! The headless tests in `tests/it/settle.rs` drive it like a person, so everything they read is `pub`.
//!
//! Run: `cargo run -p ve_demo -- --page settle`

/// The frame playground's demo widgets: one widget, every option of the frame.
pub use super::frame as playground;

use egui::{
    Align2, Button, CentralPanel, Color32, FontId, Frame, Id, Panel, Pos2, ScrollArea, Sense,
    Slider, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};
use playground::{Demo, Opts, Scale};
use ve_backdrop::{Backdrop, Lit};
use ve_frame::{Applied, FloatLook, FrameAction, LandMode, Shape, Slot, SlotId};
use ve_settle::frames::{Frames, LandAt, LayOut, Seat, View};
use ve_settle::{Axis, BodyId, Params, Poly, Rect, Settling, Side, Vec2, World};
use ve_theme::segments::{Segment, Segments, picture};
use ve_theme::{Tokens, UiExt as _};

fn to_pos(v: Vec2) -> Pos2 {
    pos2(v.x, v.y)
}

fn to_vec(v: Vec2) -> egui::Vec2 {
    vec2(v.x, v.y)
}

fn to_rect(r: Rect) -> egui::Rect {
    egui::Rect::from_min_max(to_pos(r.min), to_pos(r.max))
}

fn from_pos(p: Pos2) -> Vec2 {
    Vec2::new(p.x, p.y)
}

fn from_rect(r: egui::Rect) -> Rect {
    Rect {
        min: from_pos(r.min),
        max: from_pos(r.max),
    }
}

/// The widgets the sandbox starts with: enough demo frames of one shape to
/// fill the width and run past the bottom of the window (the bottom wall is
/// open, the arena scrolls).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// Rectangular frames: with and without sides, footer and size switch,
    /// in three scales.
    Rectangles,
    /// Hexagonal frames: with side bars, with wings and plain; they nest.
    Hexagons,
}

impl Scene {
    /// Both, in the order of the tabs.
    pub const ALL: [Scene; 2] = [Scene::Rectangles, Scene::Hexagons];

    /// The parameters the scene starts with.
    pub fn params(self) -> Params {
        let mut p = Params::default();
        p.walls.bottom = false;
        // gravity packs the frames; a home would hold each where it was seeded
        p.home_stiffness = 0.0;
        // without a home to brake it, what a landing widget pushes away must not fly on
        p.max_speed = p.glide_speed;
        // gravity packs the stack: a push goes outward, down the whole of it
        p.push_out = true;
        p
    }

    /// The name on its tab.
    pub fn name(self) -> &'static str {
        match self {
            Scene::Rectangles => "Rectangles",
            Scene::Hexagons => "Hexagons",
        }
    }

    /// The `n`-th demo widget of this scene: the `n`-th of its shape in
    /// [`mixed`].
    pub fn demo(self, n: u32) -> Demo {
        let hex = self == Scene::Hexagons;
        // the n-th of that shape in the mixed list, which repeats every twelve
        let of_shape: Vec<u32> = (0..12).filter(|k| mixed(*k).opts.hex == hex).collect();
        mixed(of_shape[n as usize % of_shape.len()])
    }
}

/// How much of the arena's area a scene fills with widgets: more
/// than one window, so it runs past the bottom.
const FULL_FILL: f32 = 1.8;
/// The arena has at least this size before the scene is seeded.
const SEED_SIZE: egui::Vec2 = vec2(480.0, 320.0);
/// The area of an average demo frame, points², for the scene's count.
const FRAME_AREA: f32 = 300.0 * 200.0;

/// The `n`-th demo widget of the frames playground's mix: rectangles and
/// hexagons of the three scales, with and without sides, side bars, wings,
/// footer and size switch, mixed so that neighbours differ.
pub fn mixed(n: u32) -> Demo {
    const L: u8 = 1; // LED
    const I: u8 = 2; // info
    const S: u8 = 4; // size switch
    const M: u8 = 8; // menu
    const F: u8 = 16; // footer
    const X: u8 = 32; // sides
    const ALL: u8 = L | I | S | M | F | X;
    let kinds = [
        (ALL, false, Scale::Medium, false),
        (L | I | S | M, false, Scale::Tiny, false),
        (ALL, true, Scale::Medium, false),
        (L | I | S | M | F, false, Scale::Big, false),
        (L | I | S | M, true, Scale::Tiny, false),
        (I | S | M | X, false, Scale::Medium, false),
        (L | I | S | M | F, true, Scale::Medium, true),
        (L | I | M, false, Scale::Medium, false),
        (ALL, false, Scale::Tiny, false),
        (L | I | S | M, true, Scale::Medium, false),
        (S | M | F, false, Scale::Medium, false),
        (ALL, true, Scale::Big, false),
    ];
    let (bits, hex, scale, wings) = kinds[n as usize % kinds.len()];
    let demo = Demo::new(Opts::from_bits(bits, hex), scale);
    if wings { demo.with_wings() } else { demo }
}

/// What the layout has to know about a demo widget.
pub fn seat(demo: &Demo) -> Seat {
    let shape = if demo.opts.hex {
        Shape::Hex
    } else {
        Shape::Rect
    };
    let hints = demo.scale.hints();
    // without a size switch: the room the playground's rows give it
    let seat = Seat::new(demo.title())
        .shape(shape)
        .room(ve_frame::outer_width(hints.nom.x));
    if demo.opts.sizes {
        seat.hints(hints)
    } else {
        seat
    }
}

/// Which layers of the debug overlay are drawn.
pub struct Overlay {
    /// Wireframes: each body's rectangle, minimum size and id.
    pub bodies: bool,
    /// Arrows: gravity, home spring, velocity; dots at contacts.
    pub forces: bool,
    /// Squeeze as a tint and a percentage.
    pub tension: bool,
    /// Home spots and the line from each body to its own.
    pub homes: bool,
    /// Corners being pulled onto other corners.
    pub snaps: bool,
    /// The collision shapes the solver sees: pillows with their bulge, and
    /// which body gives way (SETL-9).
    pub shapes: bool,
    /// Pitch marks along every edge and the walls (SETL-10).
    pub grid: bool,
    /// Vertices pulled to line up with a neighbour or a wall, and the
    /// edges that pull has moved (SETL-12).
    pub pulls: bool,
}

impl Overlay {
    /// Every layer on, or every layer off.
    fn all(on: bool) -> Self {
        Self {
            bodies: on,
            forces: on,
            tension: on,
            homes: on,
            snaps: on,
            shapes: on,
            grid: on,
            pulls: on,
        }
    }
}

/// The sandbox app state.
pub struct Sandbox {
    /// The simulation.
    pub world: World,
    /// The framed widgets on its bodies.
    pub frames: Frames<Demo>,
    /// How a floating frame sets itself off, and what happens when one is
    /// put back out of view.
    pub look: FloatLook,
    pub land: LandMode,
    /// A frame in the layout folds to its header too (`WidgetFrame::fold_in_grid`), on here to show the folded
    /// body; off, as one of our host apps has it, only a floating window folds (SETL-44).
    pub fold: bool,
    /// The background behind the frames, and whether it is drawn.
    pub backdrop: Backdrop,
    pub backdrop_on: bool,
    /// What the frames fed the backdrop last frame.
    pub lit: Vec<Lit>,
    /// The last thing a frame's menu did.
    pub message: String,
    /// The scene grows to the right instead of down: gravity
    /// pulls left, the right wall is open and the bottom one closed, and
    /// the arena scrolls sideways.
    pub sideways: bool,
    /// How far the arena is scrolled to the right, points (a world that
    /// is open on the right grows there).
    pub scroll_x: f32,
    /// Framed widgets still to be seeded: they are measured and laid
    /// out with the next frame, before they are shown.
    due: usize,
    /// Frame and solver times of the last seconds.
    pub perf: Perf,
    /// What the solver took in the last frame, milliseconds.
    solver_ms: f32,
    /// The parameter whose slider is under the pointer: its effect is
    /// drawn in the world.
    pub effect: Option<Effect>,
    /// Draw the effect of the slider hovered last also after the pointer
    /// has left it.
    pub pin_effect: bool,
    /// Stepping is stopped; "Step" runs single steps.
    pub paused: bool,
    /// The widget the buttons act on.
    pub selected: Option<BodyId>,
    /// Debug overlay layers.
    pub overlay: Overlay,
    /// A widget dropped after a drag makes that place its home.
    pub rehome_on_drop: bool,
    /// The world settles all the time (on by default here: the sandbox shows the physics), else it holds and
    /// "Tidy up" settles it once (SETL-38).
    pub settle_always: bool,
    /// What "Push neighbours" new widgets start with (on by default here; off in a frame's own default).
    pub push_default: bool,
    /// The area the bodies live in, in screen points: the visible part.
    /// The world's coordinates are screen points with the arena scrolled
    /// to the top.
    pub arena: egui::Rect,
    /// The widgets it starts with; Reset seeds them again.
    pub scene: Scene,
    /// How far the arena is scrolled down, points (the scene runs past the
    /// bottom of the window).
    pub scroll: f32,
    seeded: bool,
    /// The arena area (points²) the scene was filled for; when the
    /// window grows past it, more widgets are added.
    filled_for: f32,
    seq: u32,
    rng: u32,
    /// What the sandbox was given since Rec was pressed, frame by frame,
    /// and the world as it was then (SETL-24): Stop (or F9 again) writes it
    /// under /tmp, and `tests/it/settle.rs` replays such a file. `None`: not
    /// recording.
    pub recording: Option<Recording>,
    /// Rec or Stop was pressed: carried out at the start of the next frame.
    toggle_rec: bool,
    /// A world to set up with the next frame, as a recording started it.
    restore: Option<Snapshot>,
    /// Where to scroll the arena to with the next frame (a restored world).
    restore_scroll: Option<egui::Vec2>,
    /// A replay from a snapshot waits for [`Sandbox::start_replay`]: the
    /// frames a test harness runs while it is built are not the recording's.
    replay_held: bool,
    /// Replaying a recording: the world's step of each frame, in order.
    pub replay_dt: Option<std::collections::VecDeque<f32>>,
    /// This frame's input, until its world step is known.
    taking: Option<RecFrame>,
    /// The last recording saved, and when (egui's clock), for the toast and
    /// the Simulation section.
    pub last_saved: Option<(String, f64)>,
}

impl Sandbox {
    /// The app as eframe starts it: theme installed, the rectangles scene
    /// seeded on the first frame.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_scene(cc, Scene::Rectangles)
    }

    /// The app starting with `scene`.
    pub fn with_scene(cc: &eframe::CreationContext<'_>, scene: Scene) -> Self {
        ve_theme::setup(&cc.egui_ctx);
        cc.egui_ctx
            .all_styles_mut(|style| style.interaction.selectable_labels = false);
        Self::build(cc.wgpu_render_state.as_ref(), scene)
    }

    /// The sandbox as a page of the demo: the app's theme and labels are the shell's.
    pub fn on(start: &super::Start, scene: Scene) -> Self {
        Self::build(start.gpu.as_ref(), scene)
    }

    fn build(gpu: Option<&eframe::egui_wgpu::RenderState>, scene: Scene) -> Self {
        // the shader when eframe runs on wgpu, the CPU painter otherwise
        let backdrop = match gpu {
            Some(render_state) => Backdrop::with_wgpu(render_state),
            None => Backdrop::new(),
        };
        Self {
            world: World::new(Rect::default(), scene.params()).with_settling(Settling::Always),
            frames: Frames::new(),
            look: FloatLook::default(),
            land: LandMode::default(),
            fold: true,
            backdrop,
            backdrop_on: true,
            lit: Vec::new(),
            message: String::new(),
            sideways: false,
            scroll_x: 0.0,
            due: 0,
            perf: Perf::default(),
            solver_ms: 0.0,
            effect: None,
            pin_effect: false,
            paused: false,
            selected: None,
            // the frames are the picture there; the layers are a click away
            overlay: Overlay::all(false),
            rehome_on_drop: true,
            settle_always: true,
            push_default: true,
            arena: egui::Rect::NOTHING,
            scene,
            scroll: 0.0,
            seeded: false,
            filled_for: 0.0,
            seq: 0,
            rng: 0x2545_f491,
            recording: None,
            toggle_rec: false,
            restore: None,
            restore_scroll: None,
            replay_held: false,
            replay_dt: None,
            taking: None,
            last_saved: None,
        }
    }

    /// Press Rec or Stop (as the button and F9 do): carried out at the start
    /// of the next frame.
    pub fn toggle_recording(&mut self) {
        self.toggle_rec = true;
    }

    /// Start recording: the world as it is now goes into the recording, and
    /// the sandbox sets itself up from that same snapshot, so a replay starts
    /// from exactly where this one does (speeds and what is under way, a
    /// widget lifted or gliding, start from rest in both).
    fn start_recording(&mut self, ctx: &egui::Context) {
        let snapshot = self.snapshot();
        self.restore = Some(snapshot.clone());
        self.recording = Some(Recording {
            scene: self.scene.name().to_owned(),
            pixels_per_point: ctx.pixels_per_point(),
            snapshot: Some(snapshot),
            frames: Vec::new(),
        });
    }

    /// The world as it is: parameters, scroll, and every widget in it with
    /// its frame state, body, and pin. Floating widgets are left out.
    pub fn snapshot(&self) -> Snapshot {
        let widgets = self
            .frames
            .dock
            .iter()
            .filter(|slot| !slot.frame.placement.floating)
            .filter_map(|slot| {
                let body = self.world.body(self.frames.body(slot.id)?)?;
                let r = body.rect;
                // what is saved of the frame's state, as a replay reads it back
                let frame = serde_json::to_value(slot.frame)
                    .and_then(serde_json::from_value)
                    .unwrap_or_default();
                Some(SnapWidget {
                    widget: slot.widget.clone(),
                    frame,
                    rect: [r.min.x, r.min.y, r.max.x, r.max.y],
                    pinned: body.pinned,
                })
            })
            .collect();
        Snapshot {
            params: *self.world.params(),
            sideways: self.sideways,
            scroll: [self.scroll_x, self.scroll],
            seq: self.seq,
            rng: self.rng,
            widgets,
        }
    }

    /// Replay `rec`: its world steps, and its world from the start (a
    /// recording without a snapshot starts at the scene's start).
    pub fn replay(&mut self, rec: &Recording) {
        self.replay_dt = Some(rec.frames.iter().map(|f| f.dt).collect());
        if let Some(snapshot) = &rec.snapshot {
            self.restore = Some(snapshot.clone());
            self.seeded = true;
            self.replay_held = true;
        }
    }

    /// Start a replay from a snapshot: the next frame is the recording's first.
    pub fn start_replay(&mut self) {
        self.replay_held = false;
    }

    /// Write the recording to a new file under /tmp; its path, or why not.
    pub fn save_recording(&self) -> Result<std::path::PathBuf, String> {
        let rec = self.recording.as_ref().ok_or("not recording")?;
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let path = std::env::temp_dir().join(format!("ve_settle-recording-{secs}.json"));
        let json = serde_json::to_string(rec).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }

    /// Where a world point is on the screen.
    pub fn screen_pos(&self, v: Vec2) -> Pos2 {
        to_pos(v) - vec2(self.scroll_x, self.scroll)
    }

    /// Where a world rectangle is on the screen.
    pub fn screen_rect(&self, r: Rect) -> egui::Rect {
        to_rect(r).translate(vec2(-self.scroll_x, -self.scroll))
    }

    /// The world point under a screen point.
    pub fn world_pos(&self, p: Pos2) -> Vec2 {
        from_pos(p + vec2(self.scroll_x, self.scroll))
    }

    /// How tall the arena's content is: the window, or down to the lowest
    /// widget when they run past it.
    pub fn content_height(&self) -> f32 {
        let lowest = self
            .world
            .bodies()
            .iter()
            .map(|b| b.rect.max.y)
            .fold(self.arena.max.y, f32::max);
        lowest + self.world.params().gap - self.arena.min.y
    }

    /// How wide the arena's content is: the window, or out to the
    /// rightmost widget when the world is open there and they run past it.
    pub fn content_width(&self) -> f32 {
        let p = self.world.params();
        if p.walls.right {
            return self.arena.width();
        }
        let far = self.world.bodies().iter().map(|b| b.rect.max.x);
        far.fold(self.arena.max.x, f32::max) + p.gap - self.arena.min.x
    }

    /// The farthest the arena can be scrolled down.
    pub fn max_scroll(&self) -> f32 {
        (self.content_height() - self.arena.height()).max(0.0)
    }

    /// A small deterministic generator: the sandbox replays the same way
    /// every time, which the tests rely on.
    fn random(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// Add the next demo widget in its frame with its middle at the world
    /// point `at` (or at a spot picked inside the walls).
    pub fn add_frame(&mut self, at: Option<Pos2>) -> BodyId {
        let at = at.unwrap_or_else(|| {
            let (rx, ry) = (self.random() % 1000, self.random() % 1000);
            let inner = to_rect(self.world.bounds()).shrink(60.0);
            pos2(
                inner.min.x + inner.width().max(0.0) * rx as f32 / 1000.0,
                inner.min.y + inner.height().max(0.0) * ry as f32 / 1000.0,
            )
        });
        let demo = self.scene.demo(self.seq);
        self.seq += 1;
        let seat = seat(&demo);
        let slot = self.frames.add(&mut self.world, demo, seat, from_pos(at));
        if let Some(s) = self.frames.dock.get_mut(slot) {
            s.frame.push = self.push_default;
        }
        let id = self.frames.body(slot).unwrap_or(BodyId(0));
        self.selected = Some(id);
        id
    }

    /// How the world settles: all the time, or held with "Tidy up" (SETL-38).
    pub fn settling(&self) -> Settling {
        if self.settle_always {
            Settling::Always
        } else {
            Settling::Hold
        }
    }

    /// The parameters the scene starts with, and "Default parameters"
    /// goes back to: the scene's, turned a quarter when it grows sideways.
    pub fn defaults(&self) -> Params {
        let mut p = self.scene.params();
        if self.sideways {
            p.gravity_side = Some(Side::Left);
            p.walls.bottom = true;
            p.walls.right = false;
        }
        p
    }

    /// How many widgets the scene holds, floating frames included.
    pub fn count(&self) -> usize {
        self.frames.dock.len() + self.due
    }

    /// Forget every framed widget and keep the switches of the layout.
    /// Before the world is made anew.
    fn drop_frames(&mut self) {
        self.frames.clear(&mut self.world);
    }

    /// Carry out what a frame's menu picked.
    pub fn apply(&mut self, id: SlotId, action: FrameAction) {
        let title = self.frames.dock.get(id).map(|s| s.widget.title());
        let title = title.unwrap_or_default();
        self.message = match self.frames.apply(id, action.clone()) {
            Applied::Moved | Applied::Opened(_) => format!("{title}: {action:?}"),
            Applied::Gone => return,
            Applied::Tidy(toward) => format!("{title}: tidy up, {}", toward.label()),
            Applied::Close => {
                self.frames.remove(&mut self.world, id);
                format!("{title}: closed")
            }
            Applied::Send(machine) => format!("{title}: not sent, no way to {machine} here"),
        };
    }

    fn remove_selected(&mut self) {
        if let Some(id) = self.selected.take() {
            if let Some(slot) = self.frames.slot(id) {
                self.frames.remove(&mut self.world, slot);
            }
            self.world.remove(id);
        }
    }

    /// Remove every widget and keep everything else (parameters, scene,
    /// overlay): an empty arena to build a case in by hand.
    pub fn clear(&mut self) {
        self.drop_frames();
        self.world =
            World::new(from_rect(self.arena), *self.world.params()).with_settling(self.settling());
        (self.scroll, self.scroll_x, self.due) = (0.0, 0.0, 0);
        self.selected = None;
        // Nothing is seeded or topped up again until Reset.
        self.seeded = true;
        self.filled_for = f32::INFINITY;
    }

    pub fn reset(&mut self) {
        self.drop_frames();
        self.world =
            World::new(from_rect(self.arena), self.defaults()).with_settling(self.settling());
        (self.scroll, self.scroll_x, self.due) = (0.0, 0.0, 0);
        self.selected = None;
        self.seq = 0;
        self.seeded = false;
        self.filled_for = 0.0;
    }

    /// The first widgets of the scene: enough to fill [`FULL_FILL`]
    /// windows, measured and laid out with the next frame
    /// ([`Sandbox::seed_frames`]).
    fn seed(&mut self) {
        self.seeded = true;
        let a = self.arena;
        self.filled_for = a.width() * a.height();
        self.due += self.full_count(a);
        self.selected = None;
    }

    /// How many widgets fill [`FULL_FILL`] arenas of this size.
    fn full_count(&self, arena: egui::Rect) -> usize {
        ((arena.width() * arena.height() * FULL_FILL) / FRAME_AREA)
            .ceil()
            .clamp(8.0, 120.0) as usize
    }

    /// The window grew (a tiling window manager sizes it after the first
    /// frame, or the user did): add widgets until the scene fills
    /// [`FULL_FILL`] of the new arena again.
    fn top_up(&mut self) {
        let a = self.arena;
        let area = a.width() * a.height();
        if area <= self.filled_for * 1.05 {
            return;
        }
        self.filled_for = area;
        // measured and laid out with the next frame (`seed_frames`)
        self.due += self.full_count(a).saturating_sub(self.count());
    }

    /// Set the world up as `snapshot` has it, before it is shown (Rec, or a
    /// replay's start): every widget measured and put at its body's place and
    /// size, pinned as it was, the parameters as they were (at once, no
    /// ramp), scrolled as it was.
    fn restore_frames(
        &mut self,
        ui: &mut Ui,
        mut draw: impl FnMut(&mut Ui, &mut Slot<Demo>) -> Option<FrameAction>,
        snapshot: Snapshot,
    ) {
        self.drop_frames();
        self.world =
            World::new(from_rect(self.arena), snapshot.params).with_settling(self.settling());
        (self.sideways, self.seq, self.rng) = (snapshot.sideways, snapshot.seq, snapshot.rng);
        (self.seeded, self.due, self.selected) = (true, 0, None);
        self.filled_for = self.arena.width() * self.arena.height();
        self.restore_scroll = Some(vec2(snapshot.scroll[0], snapshot.scroll[1]));
        for w in snapshot.widgets {
            let r = Rect {
                min: Vec2::new(w.rect[0], w.rect[1]),
                max: Vec2::new(w.rect[2], w.rect[3]),
            };
            let seat = seat(&w.widget);
            let slot = self.frames.add(&mut self.world, w.widget, seat, r.center());
            if let Some(s) = self.frames.dock.get_mut(slot) {
                s.frame = w.frame;
                s.frame.placement = Default::default();
                // (recordings were made before "Push neighbours": every frame pushed)
                s.frame.push = self.push_default;
            }
            self.frames.measure(ui, slot, &mut draw);
            self.frames.place(&mut self.world, slot, r.center());
            if let Some(body) = self.frames.body(slot) {
                self.world.set_limits(body, r.size(), r.size());
                self.world.put(body, r.center(), r.size());
                self.world.set_pinned(body, w.pinned);
            }
        }
        self.frames.hold_picks();
    }

    /// The framed widgets that are due, before they are shown once: each
    /// is added, its frame measured out of sight in all its sizes, then
    /// they are laid out in rows that fit at their normal size; what a
    /// row has left over goes to its frames that have a wide form (as the
    /// layout would pick, one after the other), and each body is put
    /// right under what lies above it. So the scene opens at its sizes
    /// and nearly at rest, instead of growing into shape.
    fn seed_frames(
        &mut self,
        ui: &mut Ui,
        mut draw: impl FnMut(&mut Ui, &mut Slot<Demo>) -> Option<FrameAction>,
    ) {
        let count = std::mem::take(&mut self.due);
        let a = self.arena;
        let mut fresh = Vec::new();
        for _ in 0..count {
            let body = self.add_frame(Some(a.center_top() + vec2(0.0, 60.0)));
            if let Some(slot) = self.frames.slot(body) {
                self.frames.measure(ui, slot, &mut draw);
                fresh.push(slot);
            }
        }
        // Hexagons are packed cell by cell, each where it lies face to face with what is there nearest
        // gravity's wall: they nest as a honeycomb (SETL-28). Gravity alone packs them tip to tip.
        let (hexes, fresh): (Vec<SlotId>, Vec<SlotId>) = fresh.into_iter().partition(|&slot| {
            self.frames
                .dock
                .get(slot)
                .is_some_and(|s| seat(&s.widget).shape == Shape::Hex)
        });
        // each at its size first, then one by one into their cells
        let bodies: Vec<BodyId> = hexes.iter().filter_map(|&s| self.frames.body(s)).collect();
        for &slot in &hexes {
            self.frames
                .place(&mut self.world, slot, Vec2::new(a.center().x, a.center().y));
        }
        for slot in hexes {
            let Some(body) = self.frames.body(slot) else {
                continue;
            };
            let next = bodies.iter().position(|&b| b == body).map_or(0, |i| i + 1);
            let Some(at) = self.world.pack_cell(body, &bodies[next..]) else {
                continue;
            };
            self.frames.place(&mut self.world, slot, at);
        }
        // the rest in rows (columns sideways) that fit, laid out by the library (SETL-29)
        let opts = LayOut {
            columns: self.sideways,
            widen: self.frames.auto_pick,
        };
        self.frames.lay_out(&mut self.world, &fresh, opts);
        self.selected = None;
    }

    /// Pause or resume, and a single step while paused.
    fn run_buttons(&mut self, ui: &mut Ui) {
        let (name, icon) = if self.paused {
            ("Resume", picture::PLAY)
        } else {
            ("Pause", picture::PAUSE)
        };
        let pause = Segment::text(
            name,
            "Stop or continue stepping the world. While paused, Step runs one fixed step at a time.",
        );
        let running = (!self.paused).then_some("Pause first: a running world steps by itself");
        let step = Segment::text("Step", "Run exactly one fixed step.").off_because(running);
        let picked = Segments::new("settle-run")
            .actions([
                ("run", pause.with_picture(icon).holding("Resume")),
                ("step", step.with_picture(picture::STEP)),
            ])
            .show(ui)
            .picked;
        match picked {
            Some("run") => self.paused = !self.paused,
            Some(_) => {
                self.world.wake();
                self.world.step();
            }
            None => {}
        }
    }

    fn controls(&mut self, ui: &mut Ui) {
        ui.section_header(
            "Simulation",
            "Run, stop and single-step the solver, and change the set of widgets.",
        );
        ui.horizontal_wrapped(|ui| {
            self.run_buttons(ui);
            if ui
                .button("Add widget")
                .on_hover_text("Add the scene's next demo widget at a spot inside the arena; it lands lifted and the others make room. Double-clicking empty arena adds one there.")
                .clicked()
            {
                self.add_frame(None);
            }
            let chosen = self.selected.is_some();
            let none = "Not available: no widget is selected. Click one first.";
            if ui
                .add_enabled(chosen, Button::new("Remove selected"))
                .on_hover_text("Remove the selected widget; the others close the hole.")
                .on_disabled_hover_text(none)
                .clicked()
            {
                self.remove_selected();
            }
        });
        if let Some((path, _)) = self.last_saved.clone() {
            ui.horizontal(|ui| {
                ui.weak("Last recording:")
                    .on_hover_text("The recording saved last (Rec, then Stop; or F9 twice). A test replays it: VE_SETTLE_REPLAY=<file> cargo test -p ve_settle --test sandbox replay -- --nocapture");
                ve_basics::copyable_label(ui, path.clone());
                if ui
                    .small_button("Copy")
                    .on_hover_text("Copy the path to the clipboard.")
                    .clicked()
                {
                    ui.ctx().copy_text(path);
                }
            });
        }
        ui.horizontal(|ui| {
            if ui
                .button("Homes here")
                .on_hover_text("Make every widget's current place its home spot.")
                .clicked()
            {
                self.world.adopt_homes();
            }
            if ui
                .danger_button(
                    "Clear scene",
                    "Remove every widget and keep the parameters: an empty arena to build a case in by hand (Add widget, double-click the arena); Reset seeds the scene again",
                )
                .clicked()
            {
                self.clear();
            }
            if ui
                .danger_button(
                    "Reset",
                    "Remove every widget, put the parameters back to the scene's defaults and seed the scene's widgets again",
                )
                .clicked()
            {
                self.reset();
            }
        });
        if ui
            .button("Default parameters")
            .on_hover_text("Put every parameter back to the scene's defaults (the walls and gravity it started with); the widgets stay. The change comes in over a quarter second and no widget keeps more speed than a glide, so nothing is thrown about.")
            .clicked()
        {
            let defaults = self.defaults();
            self.world.set_params(defaults);
        }
        self.frame_controls(ui);
        ui.check(&mut self.rehome_on_drop, "Drop sets home")
            .on_hover_text("A dragged widget makes the place it is dropped its home spot. Off: it is pulled back to its old home.");
        ui.horizontal(|ui| {
            let r = ui.check(&mut self.settle_always, "Settle all the time").on_hover_text(
                "On: gravity, corner snaps and vertex pulls act all the time, as in a physics toy. Off (an app's default): widgets stay where they are put, and \"Tidy up\" settles the world once.",
            );
            if r.changed() {
                let settling = self.settling();
                self.world.set_settling(settling);
            }
            let mut picked = None;
            ui.add_enabled_ui(!self.settle_always, |ui| {
                ui.menu_button("Tidy up", |ui| picked = ve_frame::tidy_ui(ui))
                    .response
                    .on_hover_text("Settle once toward a side: gravity that way and the pulls act until everything rests, then the widgets stay put again.")
                    .on_disabled_hover_text("Not needed: the world settles all the time (\"Settle all the time\" is on).");
            });
            if let Some(toward) = picked {
                self.frames.tidy_up(&mut self.world, toward);
            }
        });
        ui.check(&mut self.push_default, "New widgets push their neighbours")
            .on_hover_text("What \"Push neighbours\" in the ☰ menu of a new widget starts with. On: dragged onto others or growing, it pushes them aside. Off: it stops at their edge and nothing else moves.");

        self.status(ui);

        ui.section_header("Overlay", "Debug drawing on top of the widgets.");
        ui.check(&mut self.pin_effect, "Keep the hovered parameter shown")
            .on_hover_text("Every slider below shows what it does in the world while the pointer is on it: gravity as a field of arrows, homes as springs, the gap, the snap and attraction ranges as circles, pressure as a heat tint, the grid as lines. On: the one hovered last stays shown after the pointer has left, to watch it while doing something else.");
        ui.check(&mut self.overlay.bodies, "Bodies")
            .on_hover_text("Each body's rectangle, its minimum size (inner outline) and its id. Lifted bodies (just added, dragged, dropped on others) are drawn in the info colour.");
        ui.check(&mut self.overlay.forces, "Forces")
            .on_hover_text("Arrows from each body's middle: gravity, the home spring's pull, the sideways push of slanted contacts (a bulged widget sliding off) and the grid's pull (points/s², drawn at 1/25), and velocity (points/s, drawn at 1/10). Dots mark the contacts of the last step, bigger for deeper ones.");
        ui.check(&mut self.overlay.tension, "Tension")
            .on_hover_text("Squeezed bodies get a warning tint and the share of their size that is squeezed off, in percent.");
        ui.check(&mut self.overlay.homes, "Home spots")
            .on_hover_text(
                "A cross at each home spot and a line to its body: the stretch of the home spring.",
            );
        ui.check(&mut self.overlay.snaps, "Corner snaps")
            .on_hover_text("A ring on every corner that is being pulled onto a corner of another widget or of the walls, and a line to where it is pulled. The ring fills as the corner gets there; a filled dot is a corner in place.");
        ui.check(&mut self.overlay.shapes, "Collision shapes")
            .on_hover_text("The shape the solver sees where it differs from the rectangle: a pressed widget's edges bulge in the middle (a pillow), with its bulge in points. The one that gives way and slides out of its row or column is drawn thicker and marked \"yields\". Calm widgets are plain rectangles.");
        ui.check(&mut self.overlay.grid, "Grid pitch")
            .on_hover_text("Ticks every grid pitch along each widget's edges, from its top left corner, and along the walls from their corner. Touching widgets are pulled to line their ticks up (when grid stiffness is above 0).");
        ui.check(&mut self.overlay.pulls, "Vertex pulls")
            .on_hover_text("Vertex attraction at work. Pulling: a ring on the corner and an arrow to where it is pulled (green). Locked: a filled square (accent colour), the corner is there and held until the two are pulled clearly apart. For every edge the pull has moved, a line where the edge would be without it, with the points it grew (+) or shrank (-).");

        self.param_sliders(ui);
    }

    /// The switches of the frames on the bodies.
    fn frame_controls(&mut self, ui: &mut Ui) {
        ui.section_header(
            "Frames",
            "How the ve_frame widgets on the bodies of the world behave.",
        );
        ui.check(&mut self.frames.auto_pick, "Layout picks sizes")
                .on_hover_text("A frame whose size switch is on auto is shown in the size the layout picks: one step wider (min, nom, wide) when its row has the room for it, one step down when it is pressed. One frame changes at a time. Off: frames on auto keep the size they have.");
        ui.check(&mut self.frames.ghosts, "Ghost slots")
                .on_hover_text("A widget popped out as a window keeps its body in the world, drawn as a dashed ghost; click it to put the widget back. Off: its body leaves the world and the others close up.");
        ui.check(&mut self.frames.stretch_hexagons, "Hexagons stretch to line up")
                .on_hover_text("Vertex attraction may resize a hexagon by up to its range (Attraction range) to line its faces up with its neighbours'. Off: hexagons keep the size their hints give and line up by sliding along each other's faces only. Experimental (SETL-20): a hexagon at a wall and one nested under it can take turns growing and sliding until the world cools.");
        let mut window = self.frames.land_at == LandAt::Window;
        ui.check(&mut window, "Land where the window is")
                .on_hover_text("A floating widget put back into the layout lands where its window was, like a drop. Off: it returns to the place it left.");
        self.frames.land_at = if window { LandAt::Window } else { LandAt::Home };
        let mut follow = self.land == LandMode::Follow;
        ui.check(&mut follow, "Follow")
                .on_hover_text("When a widget is put back at a place that is scrolled out of view. On: the view scrolls there. Off: the view stays and a marker on its edge points at the widget; click the marker to go there.");
        self.land = if follow {
            LandMode::Follow
        } else {
            LandMode::Stay
        };
        let mut fold = self.fold;
        ui.check(&mut fold, "Fold in the layout")
                .on_hover_text("A frame in the layout gets the fold arrow in its header and folds to it, its body as small as the header. Off: only a floating window folds; in the layout the arrow would hide the content and leave its room empty. Changing it seeds the scene again (every header changes).");
        if fold != self.fold {
            self.fold = fold;
            self.reset();
        }
        let mut sideways = self.sideways;
        ui.check(&mut sideways, "Grow to the right")
                .on_hover_text("Turn the scene a quarter: gravity pulls left, the left, top and bottom walls are hard edges, the right side is open and the arena scrolls sideways as the world grows there. Off: gravity pulls up, the bottom is open and it scrolls down. Changing it seeds the scene again.");
        if sideways != self.sideways {
            self.sideways = sideways;
            self.reset();
        }
        ui.check(&mut self.backdrop_on, "Backdrop")
                .on_hover_text("The ve_backdrop grid behind the frames: light gathers around them, more around the floating ones and the one on top.");
        ui.check(&mut self.backdrop.settings.glass, "Glass")
                .on_hover_text("The backdrop's emulated transparency: a dimmed copy of the desktop wallpaper under the grid.");
        ui.weak(&self.message)
            .on_hover_text("The last thing a frame's menu did.");
    }

    /// The scenes, as tabs above the arena.
    fn tabs(&mut self, ui: &mut Ui) {
        let mut picked = None;
        ui.horizontal(|ui| {
            for scene in Scene::ALL {
                let tip = match scene {
                    Scene::Rectangles => "Rectangular frames: with and without sides, footer and size switch, in three scales.",
                    Scene::Hexagons => "Hexagonal frames: with side bars, with wings and plain; they nest.",
                };
                if ui
                    .selectable_label(self.scene == scene, scene.name())
                    .on_hover_text(format!("{tip} Enough to fill the width and run past the bottom of the window. Picking a tab seeds the scene again."))
                    .clicked()
                {
                    picked = Some(scene);
                }
            }
        });
        if let Some(scene) = picked {
            self.scene = scene;
            self.reset();
        }
    }

    /// Frames per second and the frame times of the last ten seconds.
    fn speed(&self, ui: &mut Ui) {
        ui.section_header(
            "Speed",
            "How long frames take: the last ten seconds, in milliseconds.",
        );
        let Some(s) = self.perf.stats() else {
            ui.weak("no frames counted yet")
                .on_hover_text("Frame times show once two frames have been drawn.");
            return;
        };
        ui.horizontal(|ui| {
            ui.monospace(format!("fps {:>6.1}  frames {:>4}", s.fps, s.frames))
                .on_hover_text("Frames per second: 1000 over the mean frame time of the last ten seconds, and how many frames that is. A frame longer than 250 ms is the app waiting (at rest it draws nothing) and is not counted.");
            let (profile, why) = if cfg!(debug_assertions) {
                ("debug", "A debug build (the dev profile: our code at opt-level 1, the dependencies at 3): slower than a release build. For real numbers run it with --release: cargo run --release -p ve_settle --example sandbox -- frames")
            } else {
                ("release", "A release build: these are the real numbers.")
            };
            ui.monospace(profile).on_hover_text(why);
        });
        let times = self.perf.frame_times();
        let accent = ui.tokens().colors.accent;
        ui.add(ve_dash::Sparkline::new(&times).height(36.0).color(accent))
            .on_hover_text(format!(
                "Frame time, milliseconds, oldest on the left: the last {:.0} s of frames that were drawn ({} of them). Lower is faster; a spike is one slow frame.",
                Perf::SECS,
                s.frames
            ));
        ui.monospace(format!("min {:>5.1}  p50 {:>5.1}  max {:>5.1}", s.min, s.p50, s.max))
            .on_hover_text("Frame time in milliseconds: the fastest frame, the median (half of the frames were faster) and the slowest of the last ten seconds.");
        ui.monospace(format!("p95 {:>5.1}  p99 {:>5.1}", s.p95, s.p99))
            .on_hover_text("Frame time in milliseconds that 95 % and 99 % of the frames stayed under: the slow tail, which is what stutter feels like.");
        ui.monospace(format!("solver p50 {:>5.2}  max {:>5.2}", s.solver_p50, s.solver_max))
            .on_hover_text("Time the physics steps of one frame took, milliseconds: median and slowest of the last ten seconds. 0 while the world is at rest: no step runs then. The rest of a frame is drawing.");
    }

    fn status(&mut self, ui: &mut Ui) {
        self.speed(ui);
        ui.section_header("State", "What the world is doing right now.");
        let w = &self.world;
        let lifted = w.bodies().iter().filter(|b| b.lifted).count();
        let state = if w.is_at_rest() {
            "at rest "
        } else if self.paused {
            "paused  "
        } else {
            "settling"
        };
        ui.monospace(format!("{state}  step {:>7}", w.steps()))
            .on_hover_text("At rest: nothing moved for a while, so no steps run until something changes. Step: fixed steps taken since the start.");
        ui.monospace(format!("bodies {:>3}  lifted {:>2}", w.bodies().len(), lifted))
            .on_hover_text("Bodies in the world, and how many of them are lifted (floating above the others until they touch nothing).");
        ui.monospace(format!(
            "overlap {:>6.2}  move {:>6.2}",
            w.max_overlap(),
            w.last_move()
        ))
        .on_hover_text("Overlap: the deepest overlap between two solid bodies, points (stays 0). Move: the farthest any body's edge moved in the last step, points.");
    }

    fn param_sliders(&mut self, ui: &mut Ui) {
        let mut p = *self.world.params();
        ui.section_header("Forces", "What pulls on the bodies.");
        ui.horizontal(|ui| {
            ui.label("Gravity toward")
                .on_hover_text("The side gravity pulls every body to.");
            let sides = [
                (None, "none", "No gravity: only homes and contacts act."),
                (Some(Side::Top), "top", "Bodies fall up, the dash default."),
                (Some(Side::Bottom), "bottom", "Bodies fall down."),
                (Some(Side::Left), "left", "Bodies fall to the left."),
                (Some(Side::Right), "right", "Bodies fall to the right."),
            ];
            for (side, name, tip) in sides {
                ui.selectable_value(&mut p.gravity_side, side, name)
                    .on_hover_text(tip);
            }
        });
        knob(
            ui,
            "gravity",
            &mut p.gravity,
            0.0..=3000.0,
            "Gravity's acceleration, points/s².",
        );
        knob(
            ui,
            "home stiffness",
            &mut p.home_stiffness,
            0.0..=300.0,
            "The spring pulling each body to its home spot, 1/s²: acceleration per point of distance. 0 turns homes off. At rest a free body hangs gravity / stiffness points from its home.",
        );
        knob(
            ui,
            "home drift",
            &mut p.home_drift,
            0.0..=5.0,
            "How fast a home spot follows its body, 1/s. 0 keeps homes fixed; above 0 a body pushed away for long makes the new place its home.",
        );
        knob(
            ui,
            "damping",
            &mut p.damping,
            0.0..=40.0,
            "Share of speed lost per second, 1/s. Low: bodies swing around their home; high: they creep.",
        );
        knob(
            ui,
            "drag",
            &mut p.drag,
            0.0..=0.5,
            "Drag that grows with speed, 1/point, on what is faster than 120 points/s: like friction on a table, a widget pushed aside or let go stops within a short way, while the slow drift under gravity does not change. At 0.05 (the default) a widget pushed aside runs on about 62 points after the push; 0 is a glass table (about 113).",
        );

        ui.section_header("Contacts", "How bodies meet each other and the walls.");
        knob(
            ui,
            "gap",
            &mut p.gap,
            0.0..=24.0,
            "Free space kept between bodies and to the walls, points.",
        );
        knob(
            ui,
            "tension",
            &mut p.tension,
            0.0..=1.0,
            "How readily bodies give when there is no room: the share of an overlap that cannot be pushed away which squeezing takes per pass. 0 is rigid; bodies then stick out past the walls.",
        );
        knob(
            ui,
            "restore",
            &mut p.restore,
            0.0..=10.0,
            "How fast a squeezed body gets its size back, 1/s. Against tension this sets how much stays squeezed when room is short.",
        );
        ui.horizontal(|ui| {
            ui.label("Walls")
                .on_hover_text("Which sides of the arena hold bodies in.");
            for side in Side::ALL {
                let mut closed = p.walls.has(side);
                ui.check(&mut closed, format!("{side:?}").to_lowercase())
                    .on_hover_text(
                        "Closed: bodies stay inside this side. Open: they pass through it.",
                    );
                p.walls.set(side, closed);
            }
        });

        ui.section_header(
            "Corner snapping",
            "Sticking points on the corners: a corner near a corner of another widget or of the walls is pulled onto it, so panels line up.",
        );
        knob(
            ui,
            "snap range",
            &mut p.snap_range,
            0.0..=80.0,
            "How near a corner has to be to another corner to be pulled onto it, points. 0 turns corner snapping off.",
        );
        knob(
            ui,
            "snap stiffness",
            &mut p.snap_stiffness,
            0.0..=6000.0,
            "How hard a corner is pulled into line, 1/s² (critically damped). What is left of a misalignment at rest is about the other pulls over this: gravity 600 against 1500 leaves 0.4 points.",
        );

        ui.section_header(
            "Vertex attraction",
            "Corners pull on nearby corners and edges of other widgets and on the walls, and the pull resizes the widget: panels of nearly the same size end with flush edges, small gaps are filled.",
        );
        knob(
            ui,
            "attract range",
            &mut p.attract_range,
            0.0..=80.0,
            "How near an edge has to be to what it could line up with (a neighbour's edge that ends at one of its corners, an edge or a wall it faces) to be pulled there, points. Also the most an edge is moved. 0 turns vertex attraction off.",
        );
        knob(
            ui,
            "attract strength",
            &mut p.attract_strength,
            0.0..=60.0,
            "How fast an edge closes in on what it is pulled to: the share of the distance per second, 1/s. 0 turns vertex attraction off.",
        );

        ui.section_header(
            "Outlines",
            "Bodies with a convex outline (hexagons, triangles): how they sit on each other.",
        );
        knob(
            ui,
            "friction",
            &mut p.friction,
            0.0..=4.0,
            "How steep a slanted edge holds a tile that gravity presses onto it (the slope's tangent). 2 holds on a hexagon's 60° edges, so nested tiles stay where they sat down; 0 is ice: tiles slide along every slope and wedge each other apart.",
        );
        knob(
            ui,
            "nest range",
            &mut p.nest_range,
            0.0..=200.0,
            "How far a hexagon let go on its own glides into a free cell, points: a place where it lies face to face with a neighbour (in a notch of the honeycomb first), the gap apart, in nothing. Its middle moves at most this far, at a glide, over the others. 0 lets it go where it is dropped. A group dragged together is let go where it is.",
        );

        ui.section_header(
            "Pillow",
            "Under pressure a widget's edges bulge in the middle, so widgets pressed too hard in a row or column slide off each other: one moves to the next row or column instead of all being crushed.",
        );
        knob(
            ui,
            "bulge at rest",
            &mut p.bulge_rest,
            0.0..=20.0,
            "How far the middle of each edge stands out with no pressure, points. 0 keeps a calm row lined up exactly; above 0 every contact is a ridge.",
        );
        knob(
            ui,
            "bulge from",
            &mut p.bulge_from,
            0.0..=20.0,
            "Pressure below which nothing bulges, points of squeeze. A stack resting under gravity keeps a little and must stay plain rectangles.",
        );
        knob(
            ui,
            "bulge gain",
            &mut p.bulge_gain,
            0.0..=5.0,
            "Points of bulge per point of pressure beyond \"bulge from\" (the squeeze a widget has, or would have if it could give). 0 turns the pillow off: widgets are squeezed as before.",
        );
        knob(
            ui,
            "bulge max",
            &mut p.bulge_max,
            0.0..=60.0,
            "The most an edge bulges, points; never more than a quarter of the edge's length.",
        );
        knob(
            ui,
            "bulge speed",
            &mut p.bulge_speed,
            10.0..=1000.0,
            "How fast the bulge follows the pressure, points/s.",
        );

        ui.section_header(
            "Grid",
            "Touching widgets are pulled to line their edges up at whole steps of one pitch, like studs meshing: a washboard along each contact that grows as they slow down.",
        );
        knob(
            ui,
            "grid pitch",
            &mut p.grid_pitch,
            4.0..=96.0,
            "The grid step, points. Edges along a contact are pulled to whole steps apart; a widget against a wall to whole steps from the walls' corner.",
        );
        knob(
            ui,
            "grid stiffness",
            &mut p.grid_stiffness,
            0.0..=3000.0,
            "How hard edges are pulled onto grid steps, 1/s² near a step (strongest a quarter pitch off). 0 turns the grid off.",
        );

        ui.check(&mut p.push_out, "Push outward")
            .on_hover_text("In a world open away from gravity (the bottom wall open, gravity up): a contact along gravity's axis moves only the widget farther out, by the whole of it, so a push runs down a whole stack at once and nothing is pushed toward gravity's wall. Off: both widgets give half. On in the sandbox's scenes, where gravity packs the frames and there are no homes.");
        ui.section_header("Motion", "Speeds, so that things glide and never jump.");
        knob(
            ui,
            "grow speed",
            &mut p.grow_speed,
            20.0..=2000.0,
            "How fast a body's size follows the size its content wants, points/s.",
        );
        knob(
            ui,
            "glide speed",
            &mut p.glide_speed,
            50.0..=3000.0,
            "How fast bodies glide out from under a dragged or just added one, and back inside walls that moved, points/s.",
        );
        knob(
            ui,
            "max speed",
            &mut p.max_speed,
            100.0..=6000.0,
            "Speed limit for every body, points/s.",
        );

        ui.section_header("Solver", "Precision, rest and the time step.");
        let mut rate = (1.0 / p.dt).round();
        knob(
            ui,
            "steps per second",
            &mut rate,
            30.0..=480.0,
            "Fixed steps per second of simulated time. Each frame runs as many as fit into it.",
        );
        p.dt = 1.0 / rate.max(1.0);
        let slider = ui.add(Slider::new(&mut p.iterations, 1..=64).text("iterations"));
        shows(ui, &slider, Effect::of("iterations"));
        slider.on_hover_text(effect_tip("iterations", "Contact solver passes per step, at most. More passes resolve longer chains of bodies in one step."));
        let slider = ui.add(
            Slider::new(&mut p.rest_eps, 0.0005..=0.5)
                .logarithmic(true)
                .text("rest threshold"),
        );
        shows(ui, &slider, Effect::of("rest threshold"));
        slider.on_hover_text(effect_tip(
            "rest threshold",
            "A step in which nothing moved more than this many points is calm.",
        ));
        let slider = ui.add(Slider::new(&mut p.rest_steps, 1..=240).text("rest steps"));
        shows(ui, &slider, Effect::of("rest steps"));
        slider.on_hover_text(effect_tip(
            "rest steps",
            "This many calm steps in a row put the world to rest.",
        ));
        self.world.set_params(p);
    }

    fn arena_ui(&mut self, ui: &mut Ui) {
        let tokens = ui.tokens();
        let arena = ui.available_rect_before_wrap();
        self.arena = arena;
        // the slider under the pointer, if it has something to show here
        let hovered: Option<Option<Effect>> = ui.data_mut(|d| d.remove_temp(Effect::id()));
        let hovered = hovered.flatten();
        if hovered.is_some() || !self.pin_effect {
            self.effect = hovered;
        }
        // first, so everything else is drawn on top; filled once the frames are laid out
        let backdrop = self
            .backdrop_on
            .then(|| self.backdrop.reserve(ui.painter()));
        ui.allocate_rect(arena, Sense::hover())
            .on_hover_text("The arena. Drag a widget by any part that is not a control to move it; widgets stuck together away from the walls (with gravity none) move as a group, Alt held takes the one alone; double-click empty space to add one, click it to select none. Scroll when the widgets run past the bottom.");
        self.world.set_bounds(from_rect(arena));
        // Not before the window has a real size: on the first frame it can
        // still be tiny, and the scene would start with a few widgets.
        if !self.seeded && arena.width() >= SEED_SIZE.x && arena.height() >= SEED_SIZE.y {
            self.seed();
        }
        if self.seeded {
            self.top_up();
        }
        // the world's step this frame: as the frame took, or as the recording says. A pass egui runs again
        // (a discarded one) has the frame's input once more and does not step the world again (SETL-24).
        let again = ui.ctx().current_pass_index() > 0;
        let dt = match &mut self.replay_dt {
            _ if again || self.replay_held => 0.0,
            Some(queue) => queue.pop_front().unwrap_or(0.0),
            None => ui.input(|i| i.stable_dt).min(1.0 / 30.0),
        };
        if let Some(frame) = &mut self.taking {
            frame.dt = dt;
        }
        if !self.paused && !again && !self.replay_held {
            let began = std::time::Instant::now();
            self.world.advance(dt);
            self.solver_ms = began.elapsed().as_secs_f32() * 1000.0;
        }

        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
        self.frames_ui(ui);
        self.empty_space_clicks(ui);
        self.paint_overlay(ui, &tokens);
        self.recording_ui(ui, &tokens);
        if let Some(effect) = self.effect {
            self.paint_effect(ui, &tokens, effect);
        }
        if let Some(slot) = backdrop {
            self.backdrop.fill(ui.painter(), slot, arena, &self.lit);
        }
    }

    /// A click on empty arena selects nothing, a double click adds a widget
    /// there. (The scroll area over the arena takes the pointer's clicks
    /// itself, so they are read from the input: not over a floating window,
    /// with no body under the pointer.)
    fn empty_space_clicks(&mut self, ui: &Ui) {
        let (single, double, pos) = ui.input(|i| {
            let primary = egui::PointerButton::Primary;
            (
                i.pointer.button_clicked(primary),
                i.pointer.button_double_clicked(primary),
                i.pointer.interact_pos(),
            )
        });
        let Some(pos) = pos.filter(|p| self.arena.contains(*p)) else {
            return;
        };
        // not over a floating window or a popup
        let layer = ui.ctx().layer_id_at(pos);
        let on_arena =
            layer.is_none_or(|l| l == ui.layer_id() || l.order == egui::Order::Background);
        if !(single || double) || !on_arena {
            return;
        }
        let at = self.world_pos(pos);
        if self.world.bodies().iter().any(|b| b.rect.contains(at)) {
            return;
        }
        if double {
            self.add_frame(Some(to_pos(at)));
        } else {
            self.selected = None;
        }
    }

    /// The framed widgets on their bodies, in a scroll area as tall as the
    /// world's content, then the floating ones and the other OS windows.
    fn frames_ui(&mut self, ui: &mut Ui) {
        let arena = self.arena;
        let height = self.content_height();
        let moves = self.frames.dock.moves(None).close(Ok(()));
        let (look, land, fold) = (self.look, self.land, self.fold);
        // The pin (SETL-27): the sandbox's own item in each frame's header and entry in its menu, through the
        // frame's generic hooks; ve_frame knows nothing of pinning. The world is busy while the frames are
        // drawn, so clicks are collected and applied after.
        let pinned: std::collections::HashSet<SlotId> = self
            .frames
            .dock
            .iter()
            .filter(|s| {
                let body = self.frames.body(s.id).and_then(|b| self.world.body(b));
                body.is_some_and(|b| b.pinned)
            })
            .map(|s| s.id)
            .collect();
        let mut toggles: Vec<SlotId> = Vec::new();
        let mut pin_icon = |ui: &mut Ui, id: SlotId| {
            if pin_button(ui, pinned.contains(&id)).clicked() {
                toggles.push(id);
            }
        };
        let mut menu_toggles: Vec<SlotId> = Vec::new();
        let mut pin_entry = |ui: &mut Ui, id: SlotId| {
            let (label, tip) = if pinned.contains(&id) {
                (
                    "Unpin",
                    "Let it move again: an ordinary widget, pushed, pulled and dragged like the others.",
                )
            } else {
                (
                    "Pin in place",
                    "Freeze it where it is: the others rest against it like a wall, it is not dragged, and it stays behind when its group is dragged.",
                )
            };
            if ui.button(label).on_hover_text(tip).clicked() {
                menu_toggles.push(id);
                ui.close();
            }
        };
        let mut draw = |ui: &mut Ui, slot: &mut Slot<Demo>| {
            let host = playground::Host {
                header: Some((PIN_W, &mut pin_icon)),
                menu: Some(&mut pin_entry),
                layout: true,
            };
            playground::draw_hosted(ui, slot, (&moves, look, land, fold), host).0
        };
        let mut picked = Vec::new();
        let mut clicked = None;
        if self.arena.width() >= SEED_SIZE.x
            && self.arena.height() >= SEED_SIZE.y
            && !self.replay_held
            && let Some(snapshot) = self.restore.take()
        {
            self.restore_frames(ui, &mut draw, snapshot);
        }
        if self.due > 0 {
            self.seed_frames(ui, &mut draw);
        }
        let mut area = ui.new_child(UiBuilder::new().id_salt("settle_frames").max_rect(arena));
        // The world grows where it is open, and the scroll area follows
        // its extent: down with the bottom wall open, to the right with
        // the right wall open. A closed wall is a hard edge and does not
        // scroll.
        let walls = self.world.params().walls;
        let width = self.content_width();
        let mut scroll_area = ScrollArea::new([!walls.right, !walls.bottom])
            .id_salt("settle_frames_scroll")
            .auto_shrink(false);
        if let Some(offset) = self.restore_scroll.take() {
            scroll_area = scroll_area.scroll_offset(offset);
        }
        scroll_area.show(&mut area, |ui| {
            ui.set_min_size(vec2(width, height));
            // the world is in screen points with the view scrolled to the top left
            let origin = ui.max_rect().min;
            (self.scroll_x, self.scroll) = (arena.min.x - origin.x, arena.min.y - origin.y);
            let view = View {
                offset: vec2(-self.scroll_x, -self.scroll),
                clip: arena.intersect(ui.clip_rect()),
                scrolls: egui::Vec2b::new(!walls.right, !walls.bottom),
            };
            let shown = self.frames.show(ui, &mut self.world, view, &mut draw);
            // a frame held at an open edge takes the scroll area on past the world's extent (SETL-44)
            if let Some(reach) = shown.reach {
                let far = egui::pos2(reach.x, reach.y) + view.offset;
                ui.set_min_size((far - origin).max(vec2(width, height)));
            }
            picked.extend(shown.picked);
            clicked = shown.clicked;
        });
        if let Some(body) = clicked.and_then(|slot| self.frames.body(slot)) {
            self.selected = Some(body);
        }
        picked.extend(self.frames.show_windows(ui, &mut draw));
        // Another OS window has no world of its own here: its widgets sit in plain rows.
        let closed =
            self.frames
                .dock
                .show_viewports(ui.ctx(), "ve_settle sandbox", |dock, ui, viewport| {
                    ui.horizontal_wrapped(|ui| {
                        for id in dock.ids(viewport, false) {
                            if let Some(slot) = dock.get_mut(id) {
                                slot.frame.set_auto_pick(None);
                                let action = ui.vertical(|ui| draw(ui, slot)).inner;
                                picked.extend(action.map(|a| (id, a)));
                            }
                        }
                    });
                    picked.extend(dock.show_windows(ui, viewport, &mut draw));
                });
        picked.extend(closed);
        let _ = draw;
        for id in toggles.into_iter().chain(menu_toggles) {
            if let Some(body) = self.frames.body(id) {
                let now = self.world.body(body).is_some_and(|b| b.pinned);
                self.world.set_pinned(body, !now);
            }
        }
        for (id, action) in picked {
            self.apply(id, action);
        }
        self.lit = self.lits(ui.ctx().content_rect());
        // a glow that fades, a window that hops, a frame that folds: they ask for frames themselves
    }

    /// What the frames feed the backdrop: the rectangle each was drawn in,
    /// whether it floats and whether it is the one on top. A hexagon goes
    /// by its bounding rectangle. The backdrop takes a limited number, so
    /// the floating ones come first and frames out of view are left out.
    fn lits(&self, screen: egui::Rect) -> Vec<Lit> {
        let mut lits: Vec<Lit> = self
            .frames
            .placed()
            .into_iter()
            .filter(|p| screen.intersects(p.rect) && !self.frames.is_ghost(p.slot) || p.floating)
            .map(|p| {
                Lit::new(p.rect)
                    .corner_radius(if p.hex { 0.0 } else { 6.0 })
                    .floating(p.floating)
                    .focused(p.focused)
                    .id(Id::unique(("settle_lit", p.slot.0)))
            })
            .collect();
        lits.sort_by_key(|l| !l.floating);
        lits.truncate(ve_backdrop::MAX_LIT);
        lits
    }

    fn paint_overlay(&self, ui: &Ui, tokens: &Tokens) {
        let c = &tokens.colors;
        let painter = ui.painter().with_clip_rect(self.arena);
        let font = FontId::monospace(10.0);
        let (gravity_color, home_color, vel_color) = (c.cat[0], c.cat[1], c.cat[2]);
        let (slide_color, grid_color) = (c.cat[4], c.cat[3]);
        for body in self.world.bodies() {
            let rect = self.screen_rect(body.rect);
            let center = rect.center();
            if self.overlay.tension && body.tension() > 0.002 {
                let alpha = (body.tension() * 255.0).clamp(24.0, 140.0) as u8;
                let tint =
                    Color32::from_rgba_unmultiplied(c.warn.r(), c.warn.g(), c.warn.b(), alpha);
                painter.rect_filled(rect, tokens.radius.m, tint);
                painter.text(
                    rect.right_top() + vec2(-4.0, 3.0),
                    Align2::RIGHT_TOP,
                    format!("-{:.0} %", body.tension() * 100.0),
                    font.clone(),
                    c.warn,
                );
            }
            if self.overlay.bodies {
                let color = if body.lifted {
                    c.status.info.solid
                } else {
                    c.line_strong
                };
                painter.rect_stroke(
                    rect,
                    0.0,
                    Stroke::new(tokens.stroke.thin, color),
                    StrokeKind::Inside,
                );
                let smallest = egui::Rect::from_center_size(center, to_vec(body.min_size));
                painter.rect_stroke(
                    smallest,
                    0.0,
                    Stroke::new(tokens.stroke.thin, c.line),
                    StrokeKind::Inside,
                );
                painter.text(
                    rect.left_bottom() + vec2(4.0, -3.0),
                    Align2::LEFT_BOTTOM,
                    format!("#{} {:.0}x{:.0}", body.id.0, rect.width(), rect.height()),
                    font.clone(),
                    c.text_muted,
                );
            }
            if self.overlay.homes
                && let Some(home) = body.home
            {
                let home = self.screen_pos(home);
                painter.line_segment([center, home], Stroke::new(tokens.stroke.thin, home_color));
                for d in [vec2(4.0, 4.0), vec2(4.0, -4.0)] {
                    painter.line_segment(
                        [home - d, home + d],
                        Stroke::new(tokens.stroke.medium, home_color),
                    );
                }
            }
            if self.overlay.forces {
                let arrows = [
                    (to_vec(body.gravity_pull) / 25.0, gravity_color),
                    (to_vec(body.home_pull) / 25.0, home_color),
                    (to_vec(body.vel) / 10.0, vel_color),
                    (to_vec(body.slide_pull) / 25.0, slide_color),
                    (to_vec(body.grid_pull) / 25.0, grid_color),
                ];
                for (arrow, color) in arrows {
                    if arrow.length() > 1.5 {
                        painter.arrow(center, arrow, Stroke::new(tokens.stroke.medium, color));
                    }
                }
            }
        }
        if self.overlay.forces {
            for contact in self.world.contacts() {
                let Some(a) = self.world.body(contact.a) else {
                    continue;
                };
                let at = match contact.b.and_then(|b| self.world.body(b)) {
                    Some(b) => self.screen_pos((a.rect.center() + b.rect.center()) * 0.5),
                    None => self.screen_pos(wall_point(a.rect, self.world.bounds(), contact.axis)),
                };
                painter.circle_filled(at, contact.depth.clamp(2.0, 6.0), c.accent_alt);
            }
        }
        if self.overlay.shapes {
            self.paint_shapes(&painter, tokens, &font);
        }
        if self.overlay.grid {
            self.paint_pitch(&painter, tokens);
        }
        if self.overlay.pulls {
            self.paint_pulls(&painter, tokens, &font);
        }
        if self.overlay.snaps {
            let color = c.cat[3];
            for snap in self.world.snaps() {
                let (from, to) = (self.screen_pos(snap.from), self.screen_pos(snap.to));
                painter.line_segment([from, to], Stroke::new(tokens.stroke.medium, color));
                painter.circle_stroke(from, 5.0, Stroke::new(tokens.stroke.thin, color));
                painter.circle_filled(from, 5.0 * snap.grip.clamp(0.0, 1.0), color);
            }
        }
    }
}

impl Sandbox {
    /// Pillows of the bodies that bulge, the yielding one thicker.
    fn paint_shapes(&self, painter: &egui::Painter, tokens: &Tokens, font: &FontId) {
        let color = tokens.colors.cat[4];
        for body in self.world.bodies() {
            if body.bulge.max_abs() < 0.05 {
                continue;
            }
            let points: Vec<Pos2> = body
                .shape()
                .points()
                .iter()
                .map(|&p| self.screen_pos(p))
                .collect();
            let width = if body.yielding {
                tokens.stroke.thick
            } else {
                tokens.stroke.thin
            };
            painter.add(egui::Shape::closed_line(points, Stroke::new(width, color)));
            let label = if body.yielding {
                format!("yields  bulge {:.0}", body.bulge.max_abs())
            } else {
                format!("bulge {:.0}", body.bulge.max_abs())
            };
            painter.text(
                self.screen_pos(body.rect.center()),
                Align2::CENTER_CENTER,
                label,
                font.clone(),
                color,
            );
        }
    }

    /// Vertex attraction (SETL-12): where each pulled corner is going, and
    /// where the edges it has moved would be without it.
    fn paint_pulls(&self, painter: &egui::Painter, tokens: &Tokens, font: &FontId) {
        let color = tokens.colors.status.ok.solid;
        let stroke = Stroke::new(tokens.stroke.medium, color);
        for pull in self.world.pulls() {
            let (from, to) = (self.screen_pos(pull.from), self.screen_pos(pull.to));
            if pull.locked {
                // It is there and held.
                let square = egui::Rect::from_center_size(from, vec2(7.0, 7.0));
                painter.rect_filled(square, 0.0, tokens.colors.accent);
            } else {
                painter.arrow(from, to - from, stroke);
                painter.circle_stroke(from, 4.0, stroke);
            }
        }
        let thin = Stroke::new(tokens.stroke.thin, color);
        for body in self.world.bodies() {
            let r = self.screen_rect(body.rect);
            // (how far the edge was moved outward, the edge without it, where the number goes)
            let edges = [
                (
                    body.stretch_lo.x,
                    [r.left_top(), r.left_bottom()],
                    vec2(1.0, 0.0),
                    Align2::LEFT_CENTER,
                ),
                (
                    body.stretch_hi.x,
                    [r.right_top(), r.right_bottom()],
                    vec2(-1.0, 0.0),
                    Align2::RIGHT_CENTER,
                ),
                (
                    body.stretch_lo.y,
                    [r.left_top(), r.right_top()],
                    vec2(0.0, 1.0),
                    Align2::CENTER_TOP,
                ),
                (
                    body.stretch_hi.y,
                    [r.left_bottom(), r.right_bottom()],
                    vec2(0.0, -1.0),
                    Align2::CENTER_BOTTOM,
                ),
            ];
            for (moved, [a, b], inward, align) in edges {
                if moved.abs() < 0.3 {
                    continue;
                }
                let back = inward * moved;
                painter.line_segment([a + back, b + back], thin);
                let middle = a + (b - a) * 0.5 + inward * 3.0;
                painter.text(middle, align, format!("{moved:+.0}"), font.clone(), color);
            }
        }
    }

    /// Ticks every pitch along each body's edges from its top left
    /// corner, and along the closed walls from their corner.
    fn paint_pitch(&self, painter: &egui::Painter, tokens: &Tokens) {
        let p = self.world.params();
        if p.grid_pitch < 4.0 {
            return;
        }
        let stroke = Stroke::new(tokens.stroke.thin, tokens.colors.line_strong);
        let tick = 4.0;
        let ticks = |from: Pos2, along: egui::Vec2, len: f32, out: egui::Vec2| {
            let mut d = 0.0;
            while d <= len + 0.01 {
                let at = from + along * d;
                painter.line_segment([at, at + out * tick], stroke);
                d += p.grid_pitch;
            }
        };
        for body in self.world.bodies() {
            let r = self.screen_rect(body.rect);
            let (w, h) = (r.width(), r.height());
            ticks(r.left_top(), vec2(1.0, 0.0), w, vec2(0.0, 1.0));
            ticks(r.left_bottom(), vec2(1.0, 0.0), w, vec2(0.0, -1.0));
            ticks(r.left_top(), vec2(0.0, 1.0), h, vec2(1.0, 0.0));
            ticks(r.right_top(), vec2(0.0, 1.0), h, vec2(-1.0, 0.0));
        }
        let inner = self.screen_rect(self.world.bounds()).shrink(p.gap);
        let (w, h) = (inner.width(), inner.height());
        let outer = self.screen_rect(self.world.bounds());
        ticks(
            pos2(inner.min.x, outer.min.y),
            vec2(1.0, 0.0),
            w,
            vec2(0.0, 1.0),
        );
        ticks(
            pos2(outer.min.x, inner.min.y),
            vec2(0.0, 1.0),
            h,
            vec2(1.0, 0.0),
        );
    }
}

impl Sandbox {
    /// What parameter `effect` does, drawn in the world.
    fn paint_effect(&self, ui: &Ui, tokens: &Tokens, effect: Effect) {
        let c = &tokens.colors;
        let painter = ui.painter().with_clip_rect(self.arena);
        let p = *self.world.params();
        let (thin, medium) = (tokens.stroke.thin, tokens.stroke.medium);
        let faint = |color: Color32, alpha: f32| color.gamma_multiply(alpha);
        match effect {
            Effect::Gravity => {
                let Some(side) = p.gravity_side else {
                    return;
                };
                let dir = to_vec(side.dir());
                let len = (p.gravity / 3000.0 * 44.0).clamp(3.0, 44.0);
                let stroke = Stroke::new(medium, faint(c.cat[0], 0.8));
                let (mut y, a) = (self.arena.min.y + 40.0, self.arena);
                while y < a.max.y {
                    let mut x = a.min.x + 40.0;
                    while x < a.max.x {
                        painter.arrow(pos2(x, y) - dir * len * 0.5, dir * len, stroke);
                        x += 80.0;
                    }
                    y += 80.0;
                }
            }
            Effect::Home => {
                for body in self.world.bodies() {
                    let Some(home) = body.home else {
                        continue;
                    };
                    let (from, to) = (self.screen_pos(body.rect.center()), self.screen_pos(home));
                    let stretch = (to - from).length();
                    // relaxed: muted; stretched: toward the warning colour
                    let color = c.cat[1].lerp_to_gamma(c.warn, (stretch / 120.0).min(1.0));
                    let width = thin + p.home_stiffness / 300.0 * 3.0;
                    painter.add(egui::Shape::line(
                        spring(from, to),
                        Stroke::new(width, color),
                    ));
                    painter.circle_filled(to, 3.0, color);
                }
            }
            Effect::Motion => {
                let (glide, limit) = (p.glide_speed / 60.0, p.max_speed / 60.0);
                for body in self.world.bodies() {
                    let at = self.screen_pos(body.rect.center());
                    painter.circle_stroke(at, glide, Stroke::new(thin, c.cat[2]));
                    painter.circle_stroke(at, limit, Stroke::new(thin, faint(c.cat[2], 0.35)));
                    let vel = to_vec(body.vel) / 10.0;
                    if vel.length() > 1.0 {
                        painter.arrow(at, vel, Stroke::new(medium, c.cat[2]));
                    }
                }
            }
            Effect::Gap => {
                for body in self.world.bodies() {
                    let r = self.screen_rect(body.rect);
                    painter.rect_filled(r.expand(p.gap), tokens.radius.m, faint(c.cat[3], 0.18));
                    painter.rect_stroke(
                        r.expand(p.gap),
                        tokens.radius.m,
                        Stroke::new(thin, c.cat[3]),
                        StrokeKind::Outside,
                    );
                }
            }
            Effect::Pressure => {
                for body in self.world.bodies() {
                    let load = body.load().max_abs() + body.pressure;
                    let heat = (load / p.bulge_max.max(1.0)).clamp(0.0, 1.0);
                    let r = self.screen_rect(body.rect);
                    if heat > 0.01 {
                        painter.rect_filled(r, tokens.radius.m, faint(c.warn, 0.15 + 0.5 * heat));
                    }
                    let shape = body.shape();
                    let points = shape.points().iter().map(|v| self.screen_pos(*v));
                    painter.add(egui::Shape::closed_line(
                        points.collect(),
                        Stroke::new(thin, c.cat[4]),
                    ));
                }
            }
            Effect::Snap => {
                // where the solver measures from: a rectangle's corners
                // without vertex attraction's stretch; hexagons do not snap
                for (_, at) in self.world.snap_anchors() {
                    painter.circle_stroke(
                        self.screen_pos(at),
                        p.snap_range,
                        Stroke::new(thin, faint(c.cat[3], 0.6)),
                    );
                }
                for snap in self.world.snaps() {
                    let (from, to) = (self.screen_pos(snap.from), self.screen_pos(snap.to));
                    let width = medium + p.snap_stiffness / 6000.0 * 3.0;
                    painter.line_segment([from, to], Stroke::new(width, c.cat[3]));
                }
            }
            Effect::Attract => {
                for body in self.world.bodies() {
                    let shape = match body.outline {
                        Some(_) => body.shape(),
                        None => Poly::rect(&body.rect),
                    };
                    for vertex in shape.points() {
                        let at = self.screen_pos(*vertex);
                        painter.circle_stroke(
                            at,
                            p.attract_range,
                            Stroke::new(thin, faint(c.status.ok.solid, 0.6)),
                        );
                    }
                }
                for pull in self.world.pulls() {
                    let (from, to) = (self.screen_pos(pull.from), self.screen_pos(pull.to));
                    painter.arrow(from, to - from, Stroke::new(medium, c.status.ok.solid));
                }
            }
            Effect::Friction => {
                for body in self.world.bodies().iter().filter(|b| b.outline.is_some()) {
                    let shape = body.shape();
                    let pts = shape.points();
                    for (i, a) in pts.iter().enumerate() {
                        let b = pts[(i + 1) % pts.len()];
                        // slanted: neither flat nor upright
                        let d = b - *a;
                        if d.x.abs() > 0.5 && d.y.abs() > 0.5 {
                            let held = d.x.abs() <= p.friction * d.y.abs();
                            let color = if held { c.status.ok.solid } else { c.warn };
                            painter.line_segment(
                                [self.screen_pos(*a), self.screen_pos(b)],
                                Stroke::new(tokens.stroke.thick, color),
                            );
                        }
                    }
                }
            }
            Effect::Nest => {
                let outlined = || self.world.bodies().iter().filter(|b| b.outline.is_some());
                for body in outlined() {
                    painter.circle_stroke(
                        self.screen_pos(body.rect.center()),
                        p.nest_range,
                        Stroke::new(thin, faint(c.status.ok.solid, 0.6)),
                    );
                }
                let chosen = self
                    .selected
                    .and_then(|id| self.world.body(id))
                    .filter(|b| b.outline.is_some())
                    .or_else(|| outlined().next());
                if let Some(body) = chosen {
                    let shape = body.shape();
                    for cell in self.world.free_cells(body.id) {
                        let d = cell - body.rect.center();
                        let pts: Vec<Pos2> = shape
                            .points()
                            .iter()
                            .map(|q| self.screen_pos(*q + d))
                            .collect();
                        let near = d.length() <= p.nest_range;
                        let color = if near {
                            c.status.ok.solid
                        } else {
                            c.line_strong
                        };
                        painter.add(egui::Shape::closed_line(pts, Stroke::new(thin, color)));
                    }
                }
            }
            Effect::Grid => {
                if p.grid_pitch < 4.0 {
                    return;
                }
                let alpha = 0.25 + 0.5 * (p.grid_stiffness / 3000.0).min(1.0);
                let stroke = Stroke::new(thin, faint(c.line_strong, alpha));
                let a = self.arena;
                let origin = self.screen_pos(self.world.bounds().min + Vec2::splat(p.gap));
                let mut x = origin.x + ((a.min.x - origin.x) / p.grid_pitch).floor() * p.grid_pitch;
                while x <= a.max.x {
                    painter.vline(x, a.y_range(), stroke);
                    x += p.grid_pitch;
                }
                let mut y = origin.y + ((a.min.y - origin.y) / p.grid_pitch).floor() * p.grid_pitch;
                while y <= a.max.y {
                    painter.hline(a.x_range(), y, stroke);
                    y += p.grid_pitch;
                }
            }
            Effect::Contacts => {
                let center = |id| {
                    let body = self.world.body(id)?;
                    Some(self.screen_pos(body.rect.center()))
                };
                let contacts = self.world.contacts();
                for contact in contacts {
                    let Some(from) = center(contact.a) else {
                        continue;
                    };
                    let width = thin + contact.depth.clamp(0.0, 4.0);
                    let stroke = Stroke::new(width, c.cat[0]);
                    match contact.b.and_then(center) {
                        Some(to) => {
                            painter.line_segment([from, to], stroke);
                            painter.circle_filled(from.lerp(to, 0.5), 2.5, c.cat[0]);
                        }
                        // a wall: the way it pushed the body
                        None => painter.arrow(from, to_vec(contact.normal) * 24.0, stroke),
                    }
                }
                let text = format!(
                    "{} contacts in the last step, up to {} passes per step",
                    contacts.len(),
                    p.iterations
                );
                effect_caption(&painter, self.arena, tokens, text);
            }
            Effect::Rest => {
                let dt = p.dt;
                for body in self.world.bodies() {
                    let at = self.screen_pos(body.rect.center());
                    let moved = body.vel.length() * dt;
                    if moved <= p.rest_eps {
                        painter.circle_filled(at, 4.0, c.cat[2]);
                    } else {
                        painter.circle_stroke(at, 7.0, Stroke::new(medium, c.cat[1]));
                    }
                }
                let text = if self.world.is_at_rest() {
                    format!(
                        "at rest: nothing moves more than {} points a step",
                        p.rest_eps
                    )
                } else {
                    format!(
                        "moving: {:.3} points in the last step (calm under {}); {} calm steps in a row put it to rest",
                        self.world.last_move(),
                        p.rest_eps,
                        p.rest_steps
                    )
                };
                effect_caption(&painter, self.arena, tokens, text);
            }
        }
    }
}

/// A line of text at the top of the arena that says what an effect shows.
fn effect_caption(painter: &egui::Painter, arena: egui::Rect, tokens: &Tokens, text: String) {
    let at = arena.left_top() + vec2(12.0, 10.0);
    let galley = painter.layout_no_wrap(text, FontId::proportional(13.0), tokens.colors.text_muted);
    let back = egui::Rect::from_min_size(at, galley.size()).expand(4.0);
    painter.rect_filled(back, tokens.radius.s, tokens.colors.surface_raised);
    painter.galley(at, galley, tokens.colors.text_muted);
}

/// A spring drawn from `from` to `to`: a zigzag of eight turns.
fn spring(from: Pos2, to: Pos2) -> Vec<Pos2> {
    let along = to - from;
    let len = along.length();
    if len < 8.0 {
        return vec![from, to];
    }
    let across = vec2(-along.y, along.x) / len * 5.0;
    let turns = 8;
    let mut points = vec![from];
    for i in 1..turns * 2 {
        let t = i as f32 / (turns * 2) as f32;
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        points.push(from + along * t + across * side);
    }
    points.push(to);
    points
}

/// Where a body touches the nearer wall on `axis`.
fn wall_point(body: Rect, bounds: Rect, axis: Axis) -> Vec2 {
    let mut at = body.center();
    let low = (body.min[axis] - bounds.min[axis]).abs() < (bounds.max[axis] - body.max[axis]).abs();
    at[axis] = if low { body.min[axis] } else { body.max[axis] };
    at
}

/// A slider for one parameter, with what it does on hover.
fn knob(ui: &mut Ui, name: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, tip: &str) {
    let effect = Effect::of(name);
    let tip = effect_tip(name, tip);
    let slider = ui.add(Slider::new(value, range).text(name));
    shows(ui, &slider, effect);
    slider.on_hover_text(tip);
}

/// While the pointer is on (or drags) `slider`, the world shows `effect`.
fn shows(ui: &Ui, slider: &egui::Response, effect: Option<Effect>) {
    if let (true, Some(effect)) = (slider.hovered() || slider.dragged(), effect) {
        ui.data_mut(|d| d.insert_temp(Effect::id(), Some(effect)));
    }
}

/// A slider's tooltip, with what the world shows while the pointer is on it.
fn effect_tip(name: &str, tip: &str) -> String {
    match Effect::of(name) {
        Some(effect) => format!(
            "{tip}\n\nWhile the pointer is on this slider the world shows it: {}.",
            effect.what()
        ),
        None => tip.to_owned(),
    }
}

/// What a parameter does, drawn in the world while its slider is under
/// the pointer, so that tuning is not guesswork.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Gravity: a field of arrows the way it pulls, longer for more.
    Gravity,
    /// Homes: a spring from each widget to its home spot.
    Home,
    /// Damping and the speeds: each widget's velocity, and how far a
    /// glide and the speed limit carry in one frame.
    Motion,
    /// The gap: the room kept free around each widget.
    Gap,
    /// Tension, restore and the pillow: pressure as a heat tint, with the
    /// bulged shapes.
    Pressure,
    /// Corner snapping: its range around every corner, and the snaps.
    Snap,
    /// Vertex attraction: its range around every vertex, and the pulls.
    Attract,
    /// Friction: the slanted edges it acts on.
    Friction,
    /// Nesting: how far a dropped hexagon looks for a free cell, and the
    /// free cells of the selected one.
    Nest,
    /// The grid: its lines across the arena.
    Grid,
    /// The solver's passes: the contacts it worked on in the last step.
    Contacts,
    /// Rest: which widgets moved less than the rest threshold in the last
    /// step, and whether the world rests.
    Rest,
}

impl Effect {
    /// The effect of the slider called `name`.
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            "gravity" => Self::Gravity,
            "home stiffness" | "home drift" => Self::Home,
            "damping" | "drag" | "grow speed" | "glide speed" | "max speed"
            | "steps per second" => Self::Motion,
            "gap" => Self::Gap,
            "tension" | "restore" | "bulge at rest" | "bulge from" | "bulge gain" | "bulge max"
            | "bulge speed" => Self::Pressure,
            "snap range" | "snap stiffness" => Self::Snap,
            "attract range" | "attract strength" => Self::Attract,
            "friction" => Self::Friction,
            "nest range" => Self::Nest,
            "grid pitch" | "grid stiffness" => Self::Grid,
            "iterations" => Self::Contacts,
            "rest threshold" | "rest steps" => Self::Rest,
            _ => return None,
        })
    }

    /// What is drawn, for the slider's tooltip.
    pub fn what(self) -> &'static str {
        match self {
            Self::Gravity => "a field of arrows the way gravity pulls, longer the stronger it is",
            Self::Home => {
                "a spring from each widget to its home spot, thicker the stiffer it is, coloured by how far it is stretched"
            }
            Self::Motion => {
                "each widget's velocity as an arrow, a ring as large as a glide carries it in one frame and a faint one for the speed limit"
            }
            Self::Gap => "the room kept free around each widget",
            Self::Pressure => {
                "pressure as a heat tint on each widget (squeeze and jam), and the bulged shapes the solver sees"
            }
            Self::Snap => {
                "the snap range as a circle around every corner, and the corners being pulled"
            }
            Self::Attract => {
                "the attraction range as a circle around every vertex, and the edges being pulled"
            }
            Self::Friction => "the slanted edges friction holds a widget on",
            Self::Nest => {
                "the nest range as a circle around the middle of every hexagon, and the free cells of the selected one (the first hexagon when none is selected)"
            }
            Self::Grid => "the grid's lines every pitch, from the walls' corner",
            Self::Contacts => {
                "every contact the solver worked on in the last step, a line between the two thicker the deeper they were, with how many there were"
            }
            Self::Rest => {
                "a dot on each widget that moved less than the rest threshold in the last step and a ring on each that moved more, and whether the world rests"
            }
        }
    }

    fn id() -> Id {
        Id::unique("settle_effect")
    }
}

/// A frame taking longer than this (milliseconds) is the app waiting for
/// something to do, not a slow frame: it is left out of the statistics.
const IDLE_MS: f32 = 250.0;

/// Frame and solver times of the last ten seconds.
#[derive(Default)]
pub struct Perf {
    /// (seconds on the clock of counted frames, frame ms, solver ms)
    samples: std::collections::VecDeque<(f64, f32, f32)>,
    last: Option<std::time::Instant>,
    clock: f64,
}

/// What [`Perf`] says about the last ten seconds, times in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerfStats {
    pub frames: usize,
    pub fps: f32,
    pub min: f32,
    pub max: f32,
    pub p50: f32,
    pub p95: f32,
    pub p99: f32,
    pub solver_p50: f32,
    pub solver_max: f32,
}

/// The value at `share` (0 to 1) of the way through `sorted` (nearest
/// rank); 0 for an empty list.
pub fn percentile(sorted: &[f32], share: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (share.clamp(0.0, 1.0) * sorted.len() as f32).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

impl Perf {
    /// How many seconds are kept.
    pub const SECS: f64 = 10.0;

    /// A frame begins: the time since the last one is a frame time, with
    /// what the solver took in that frame.
    pub fn frame(&mut self, solver_ms: f32) {
        let now = std::time::Instant::now();
        if let Some(last) = self.last.replace(now) {
            let ms = (now - last).as_secs_f32() * 1000.0;
            if ms < IDLE_MS {
                self.push(ms, solver_ms);
            }
        }
    }

    /// Count a frame that took `frame_ms`.
    pub fn push(&mut self, frame_ms: f32, solver_ms: f32) {
        self.clock += f64::from(frame_ms) / 1000.0;
        self.samples.push_back((self.clock, frame_ms, solver_ms));
        while self
            .samples
            .front()
            .is_some_and(|s| s.0 < self.clock - Self::SECS)
        {
            self.samples.pop_front();
        }
    }

    /// The frame times kept, oldest first, milliseconds.
    pub fn frame_times(&self) -> Vec<f32> {
        self.samples.iter().map(|s| s.1).collect()
    }

    /// The statistics; `None` before the first frame was counted.
    pub fn stats(&self) -> Option<PerfStats> {
        let mut frames = self.frame_times();
        let mut solver: Vec<f32> = self.samples.iter().map(|s| s.2).collect();
        if frames.is_empty() {
            return None;
        }
        let mean = frames.iter().sum::<f32>() / frames.len() as f32;
        frames.sort_by(f32::total_cmp);
        solver.sort_by(f32::total_cmp);
        Some(PerfStats {
            frames: frames.len(),
            fps: if mean > 0.0 { 1000.0 / mean } else { 0.0 },
            min: frames[0],
            max: frames[frames.len() - 1],
            p50: percentile(&frames, 0.5),
            p95: percentile(&frames, 0.95),
            p99: percentile(&frames, 0.99),
            solver_p50: percentile(&solver, 0.5),
            solver_max: solver[solver.len() - 1],
        })
    }
}

/// The room the pin takes in a frame's header, points.
const PIN_W: f32 = 14.0;

/// The pin in a frame's header: a drawing pin, filled while the widget is pinned.
fn pin_button(ui: &mut Ui, pinned: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(PIN_W, PIN_W), Sense::click());
    let label = if pinned { "unpin" } else { "pin" };
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let tokens = ui.tokens();
        let color = if pinned {
            tokens.colors.accent
        } else if r.hovered() {
            tokens.colors.text
        } else {
            tokens.colors.text_muted
        };
        let p = ui.painter();
        let (c, s) = (rect.center(), PIN_W / 14.0);
        let head = c + vec2(0.0, -2.5 * s);
        let stroke = Stroke::new(1.2, color);
        if pinned {
            p.circle_filled(head, 3.2 * s, color);
        } else {
            p.circle_stroke(head, 3.0 * s, stroke);
        }
        p.line_segment([head + vec2(0.0, 3.0 * s), c + vec2(0.0, 5.5 * s)], stroke);
    }
    let tip = if pinned {
        "Pinned: it stays exactly where it is, the others rest against it like a wall, dragging it does nothing, and it stays behind when its group is dragged. Click to unpin."
    } else {
        "Pin it in place: frozen where it is, the others rest against it like a wall. Also in the ☰ menu."
    };
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip)
}

/// The Rec button: a grey dot and "Rec" while idle, a red dot and the
/// time recorded ("REC 0:12") while recording, where a click stops.
fn rec_button(ui: &mut Ui, tokens: &Tokens, since: Option<u64>, enabled: bool) -> egui::Response {
    let c = &tokens.colors;
    let text = match since {
        Some(s) => format!("REC {}:{:02}", s / 60, s % 60),
        None => "Rec".to_owned(),
    };
    let galley = ui.painter().layout_no_wrap(
        text.clone(),
        egui::FontId::proportional(13.0),
        if since.is_some() {
            c.text
        } else {
            c.text_muted
        },
    );
    let size = vec2(galley.size().x + 34.0, 26.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, r) = ui.allocate_exact_size(size, sense);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text.clone()));
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if r.hovered() {
            c.surface_raised
        } else {
            c.surface
        };
        p.rect(
            rect,
            rect.height() / 2.0,
            fill,
            Stroke::new(1.0, c.line),
            StrokeKind::Inside,
        );
        let dot = rect.left_center() + vec2(14.0, 0.0);
        let color = if since.is_some() {
            c.crit
        } else {
            c.text_muted
        };
        p.circle_filled(dot, 5.0, color);
        p.galley(dot + vec2(10.0, -galley.size().y / 2.0), galley, c.text);
    }
    let tip = if since.is_some() {
        "Record what you do, to turn a bug into a test. Click (or F9) to stop and save."
    } else {
        "Record what you do, to turn a bug into a test. (F9)"
    };
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip)
        .on_disabled_hover_text("Not available while a recording is replayed.")
}

impl Sandbox {
    /// Stop recording: save it and say where.
    fn stop_recording(&mut self, ctx: &egui::Context) -> String {
        let said = self.saved_message(ctx);
        self.recording = None;
        said
    }

    fn saved_message(&mut self, ctx: &egui::Context) -> String {
        match self.save_recording() {
            Ok(path) => {
                self.last_saved = Some((path.display().to_string(), ctx.input(|i| i.time)));
                format!("Recording saved to {}", path.display())
            }
            Err(e) => format!("Recording not saved: {e}"),
        }
    }

    /// The tape recorder in the arena's top right corner (SETL-24): a grey
    /// round Rec button; while recording red with the time, and a click
    /// stops and saves. For a few seconds after a save the path with a copy
    /// button.
    fn recording_ui(&mut self, ui: &mut Ui, tokens: &Tokens) {
        let now = ui.input(|i| i.time);
        let replaying = self.replay_dt.is_some();
        let since = self
            .recording
            .as_ref()
            .map(|rec| rec.frames.first().map_or(0.0, |f| now - f.time).max(0.0) as u64);
        if since.is_some() {
            // the time runs on
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(500));
        }
        let corner = self.arena.right_top() + vec2(-12.0, 10.0);
        let mut pressed = false;
        egui::Area::new(egui::Id::unique("ve_settle_rec"))
            .fixed_pos(corner)
            .pivot(egui::Align2::RIGHT_TOP)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                let r = rec_button(ui, tokens, since, !replaying);
                pressed = r.clicked();
            });
        if pressed {
            self.toggle_recording();
        }
        let Some((path, at)) = self.last_saved.clone() else {
            return;
        };
        if now - at > 6.0 {
            return;
        }
        ui.ctx().request_repaint();
        egui::Area::new(egui::Id::unique("ve_settle_saved"))
            .fixed_pos(self.arena.center_bottom() + vec2(0.0, -24.0))
            .pivot(egui::Align2::CENTER_BOTTOM)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Saved");
                        ve_basics::copyable_label(ui, path.clone());
                        if ui
                            .button("Copy path")
                            .on_hover_text("Copy the recording's path to the clipboard, to send it on or replay it.")
                            .clicked()
                        {
                            ui.ctx().copy_text(path.clone());
                        }
                    });
                });
            });
    }
}

/// What the sandbox was given since it started, to replay it (SETL-24).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Recording {
    /// The scene it started with (its tab's name).
    pub scene: String,
    pub pixels_per_point: f32,
    /// The world when Rec was pressed. `None` in the first recordings, which
    /// ran from the sandbox's start: they replay from the scene's start.
    #[serde(default)]
    pub snapshot: Option<Snapshot>,
    pub frames: Vec<RecFrame>,
}

/// The world when Rec was pressed: what a replay starts from.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    /// The parameters as they were set.
    pub params: Params,
    /// Whether the scene grew to the right.
    pub sideways: bool,
    /// How far the arena was scrolled, right and down, points.
    pub scroll: [f32; 2],
    /// The next demo widget's number and the generator's state: what "Add widget" adds next.
    pub seq: u32,
    pub rng: u32,
    pub widgets: Vec<SnapWidget>,
}

/// A widget in the world when Rec was pressed.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SnapWidget {
    pub widget: Demo,
    /// Its frame's state (size switch, fold); it sits in the world.
    pub frame: ve_frame::FrameState,
    /// Its body: min x, min y, max x, max y, world points.
    pub rect: [f32; 4],
    pub pinned: bool,
}

/// One frame of input.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct RecFrame {
    /// egui's clock, seconds.
    pub time: f64,
    /// The world's step this frame, seconds.
    pub dt: f32,
    /// The window's size, points.
    pub size: [f32; 2],
    /// Modifier keys held: 1 Alt, 2 Ctrl, 4 Shift, 8 Mac Cmd, 16 Command.
    pub mods: u8,
    pub events: Vec<RecEvent>,
}

/// An input event the sandbox reacts to.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum RecEvent {
    Move([f32; 2]),
    Button {
        at: [f32; 2],
        /// 0 primary, 1 secondary, 2 middle, 3 and 4 extra
        button: u8,
        pressed: bool,
    },
    Gone,
    /// `unit`: 0 points, 1 lines, 2 pages
    Wheel {
        unit: u8,
        delta: [f32; 2],
    },
    Key {
        name: String,
        pressed: bool,
    },
}

fn mods_bits(m: egui::Modifiers) -> u8 {
    m.alt as u8
        | (m.ctrl as u8) << 1
        | (m.shift as u8) << 2
        | (m.mac_cmd as u8) << 3
        | (m.command as u8) << 4
}

fn mods_of(bits: u8) -> egui::Modifiers {
    egui::Modifiers {
        alt: bits & 1 != 0,
        ctrl: bits & 2 != 0,
        shift: bits & 4 != 0,
        mac_cmd: bits & 8 != 0,
        command: bits & 16 != 0,
    }
}

impl RecFrame {
    /// This frame's input as egui has it.
    fn of(i: &egui::InputState) -> Self {
        let size = i.viewport_rect().size();
        Self {
            time: i.time,
            dt: 0.0,
            size: [size.x, size.y],
            mods: mods_bits(i.modifiers),
            events: i.raw.events.iter().filter_map(RecEvent::of).collect(),
        }
    }

    pub fn modifiers(&self) -> egui::Modifiers {
        mods_of(self.mods)
    }
}

impl RecEvent {
    fn of(e: &egui::Event) -> Option<Self> {
        use egui::{Event, MouseWheelUnit, PointerButton};
        Some(match e {
            Event::PointerMoved(p) => Self::Move([p.x, p.y]),
            Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } => Self::Button {
                at: [pos.x, pos.y],
                button: match button {
                    PointerButton::Primary => 0,
                    PointerButton::Secondary => 1,
                    PointerButton::Middle => 2,
                    PointerButton::Extra1 => 3,
                    PointerButton::Extra2 => 4,
                },
                pressed: *pressed,
            },
            Event::PointerGone => Self::Gone,
            Event::MouseWheel { unit, delta, .. } => Self::Wheel {
                unit: match unit {
                    MouseWheelUnit::Point => 0,
                    MouseWheelUnit::Line => 1,
                    MouseWheelUnit::Page => 2,
                },
                delta: [delta.x, delta.y],
            },
            Event::Key { key, pressed, .. } => Self::Key {
                name: key.name().to_owned(),
                pressed: *pressed,
            },
            _ => return None,
        })
    }

    /// The event to give egui again, with the modifiers `mods` held.
    pub fn to_egui(&self, mods: egui::Modifiers) -> Option<egui::Event> {
        use egui::{Event, MouseWheelUnit, PointerButton, TouchPhase};
        Some(match self {
            Self::Move([x, y]) => Event::PointerMoved(pos2(*x, *y)),
            Self::Button {
                at: [x, y],
                button,
                pressed,
            } => Event::PointerButton {
                pos: pos2(*x, *y),
                button: match button {
                    1 => PointerButton::Secondary,
                    2 => PointerButton::Middle,
                    3 => PointerButton::Extra1,
                    4 => PointerButton::Extra2,
                    _ => PointerButton::Primary,
                },
                pressed: *pressed,
                modifiers: mods,
            },
            Self::Gone => Event::PointerGone,
            Self::Wheel {
                unit,
                delta: [x, y],
            } => Event::MouseWheel {
                source: egui::MouseWheelSource::Wheel,
                unit: match unit {
                    1 => MouseWheelUnit::Line,
                    2 => MouseWheelUnit::Page,
                    _ => MouseWheelUnit::Point,
                },
                delta: vec2(*x, *y),
                phase: TouchPhase::Move,
                modifiers: mods,
            },
            Self::Key { name, pressed } => Event::Key {
                key: egui::Key::from_name(name)?,
                physical_key: None,
                pressed: *pressed,
                repeat: false,
                modifiers: mods,
            },
        })
    }
}

impl eframe::App for Sandbox {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        super::Page::ui(self, ui);
    }
}

impl super::Page for Sandbox {
    fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let bg = ui.tokens().colors.bg;
        // a pass egui runs again has the same input: handled and recorded once
        if ctx.current_pass_index() == 0 {
            if self.replay_dt.is_none() && ctx.input(|i| i.key_pressed(egui::Key::F9)) {
                self.toggle_rec = true;
            }
            if std::mem::take(&mut self.toggle_rec) {
                if self.recording.is_some() {
                    self.message = self.stop_recording(&ctx);
                } else if self.replay_dt.is_none() {
                    self.start_recording(&ctx);
                    self.message = "Recording: Stop (or F9) saves it.".to_owned();
                }
            }
            if self.recording.is_some() {
                self.taking = Some(ctx.input(RecFrame::of));
            }
        }
        self.perf.frame(std::mem::take(&mut self.solver_ms));
        Panel::left("settle_controls")
            .resizable(false)
            .show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| self.controls(ui));
            });
        CentralPanel::default()
            .frame(Frame::new().fill(bg))
            .show(ui, |ui| {
                self.tabs(ui);
                self.arena_ui(ui);
            });
        // At rest nothing is recomputed and nothing asks for a new frame
        // (content that lives by itself needs its clock, though).
        if !self.paused && !self.world.is_at_rest() {
            ctx.request_repaint();
        }
        if let (Some(rec), Some(frame)) = (&mut self.recording, self.taking.take()) {
            rec.frames.push(frame);
        }
    }
}
