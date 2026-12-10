//! ve_graph's demo: an agent graph of sessions on PCs, every force a slider, the settle time and frame rate
//! measured on screen (GRAPH-4).

use std::collections::VecDeque;
use std::time::Instant;

use egui::{Color32, RichText, Ui};
use ve_graph::{Cluster, Edge, Graph, GraphView, Item, Member, Node, Params, Phase};
use ve_theme::{Tokens, UiExt as _};

/// Session names; a PC's sessions take them in turn from its own offset.
const NAMES: [&str; 12] = [
    "fix-io", "io-i2c", "land", "ve-graph", "csdash", "docs", "bench", "flash", "review",
    "release", "ota", "mesh",
];

/// PC names, one cluster each.
const PCS: [&str; 8] = [
    "build-1", "gpd", "core-1", "lab", "laptop", "nas", "pi", "ws-2",
];

/// Most sessions on one PC: each takes its own name.
pub const SESSIONS_MAX: usize = NAMES.len();

/// Frames the frame rate is averaged over.
const FRAMES_KEPT_MAX: usize = 120;

/// Seconds between two changes while the graph churns, as the dashboard's rebuild does.
const CHURN_SECS: f64 = 5.0;

/// Heat the layout is held at while it is kept moving.
const STIR_HEAT: f32 = 0.3;

/// A channel: its hub, what it is about, its members as (PC, session).
type Channel = (&'static str, &'static str, &'static [(usize, usize)]);

/// The channels, hyperedges over the sessions in them; members not in the graph are left out.
const CHANNELS: [Channel; 3] = [
    (
        "#land",
        "Sessions waiting to land",
        &[
            (0, 1),
            (1, 1),
            (2, 1),
            (3, 1),
            (4, 1),
            (5, 1),
            (6, 1),
            (7, 1),
        ],
    ),
    ("#io", "The IO driver work", &[(0, 2), (1, 2), (2, 3)]),
    ("#review", "Reviews in flight", &[(2, 4), (3, 4), (4, 4)]),
];

/// What a session is doing: its colour and size.
#[derive(Clone, Copy)]
enum State {
    Working,
    Waiting,
    Idle,
}

impl State {
    fn of(session: usize) -> Self {
        match session % 4 {
            0 | 1 => Self::Working,
            2 => Self::Waiting,
            _ => Self::Idle,
        }
    }

    fn color(self, tokens: &Tokens) -> Color32 {
        match self {
            Self::Working => tokens.colors.cat[0],
            Self::Waiting => tokens.colors.warn,
            Self::Idle => tokens.colors.text_muted,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Waiting => "waiting for an answer",
            Self::Idle => "idle",
        }
    }
}

/// The id of session `s` on PC `pc`, as the dashboard names them: `fix-io@build-1`.
fn session(pc: usize, s: usize) -> String {
    format!("{}@{}", NAMES[(s + pc * 5) % NAMES.len()], PCS[pc])
}

/// The demo's agent graph: `pcs` PCs with `per` sessions each, a tree of parents on each, files and tasks shared
/// across, three channels as hyperedges, the person and the conversation outside the clusters. `churn` swaps one
/// session for a new one per step, as a dashboard rebuilding the graph sees sessions end and start. Each edge
/// carries a rate in events a minute, its kind's own times `flow`.
pub fn agent_graph(tokens: &Tokens, pcs: usize, per: usize, churn: u32, flow: f32) -> Graph {
    let pcs = pcs.clamp(1, PCS.len());
    let per = per.clamp(1, SESSIONS_MAX);
    let rate = |per_minute: f32| per_minute * flow;
    let mut g = Graph::new();
    g.node(
        Node::new("person", "person")
            .radius(13.0)
            .color(tokens.colors.accent)
            .tooltip("Who the sessions answer to"),
    )
    .node(
        Node::new("conversation", "conversation")
            .radius(10.0)
            .color(tokens.colors.cat[1])
            .tooltip("The chat that started the work"),
    )
    .edge(
        Edge::new("person", "conversation")
            .tooltip("talks in")
            .flow(rate(40.0)),
    );
    // The session churn takes away, a leaf of a PC's tree, and the one it adds in its place.
    let leaves = per - per / 2;
    let gone =
        (churn > 0 && per >= 2).then(|| (churn as usize % pcs, per - 1 - churn as usize % leaves));
    let present = |pc: usize, s: usize| pc < pcs && s < per && gone != Some((pc, s));
    for pc in 0..pcs {
        let name = PCS[pc];
        g.cluster(
            Cluster::new(name, name)
                .tooltip(format!("PC {name}: {per} sessions"))
                .color(tokens.colors.cat[(pc + 2) % tokens.colors.cat.len()]),
        );
        for s in 0..per {
            if gone == Some((pc, s)) {
                continue;
            }
            let id = session(pc, s);
            let state = State::of(s);
            g.node(
                Node::new(id.as_str(), NAMES[(s + pc * 5) % NAMES.len()])
                    .cluster(name)
                    .radius(if s == 0 {
                        11.0
                    } else if matches!(state, State::Idle) {
                        7.0
                    } else {
                        9.0
                    })
                    .color(state.color(tokens))
                    .tooltip(format!("{id}: {}", state.word())),
            );
            if s == 0 {
                g.edge(
                    Edge::new(id.as_str(), "conversation")
                        .directed()
                        .tooltip("started from the conversation")
                        .flow(rate(15.0)),
                );
            } else {
                let parent = session(pc, (s - 1) / 2);
                g.edge(
                    Edge::new(id.as_str(), parent)
                        .directed()
                        .tooltip("parent: spawned by it")
                        .flow(rate(2.0 + (s * 37 % 11) as f32 * 9.0)),
                );
            }
            if s % 4 == 3 && present(pc + 1, s - 2) {
                g.edge(
                    Edge::new(id.as_str(), session(pc + 1, s - 2))
                        .dashed()
                        .tooltip("both edit ve_graph/src/model.rs")
                        .flow(rate(3.0)),
                );
            }
            if s % 5 == 2 && present(pc + 2, s) {
                g.edge(
                    Edge::new(id.as_str(), session(pc + 2, s))
                        .color(tokens.colors.cat[3])
                        .width(2.5)
                        .tooltip("same task: P2619#9dec-1434c")
                        .flow(rate(150.0)),
                );
            }
        }
        if let Some((gpc, _)) = gone
            && gpc == pc
        {
            let id = format!("new-{churn}@{name}");
            g.node(
                Node::new(id.as_str(), format!("new-{churn}"))
                    .cluster(name)
                    .color(tokens.colors.cat[0])
                    .tooltip(format!("{id}: started {churn} rebuilds in")),
            )
            .edge(
                Edge::new(id.as_str(), session(pc, 0))
                    .directed()
                    .tooltip("parent: spawned by it")
                    .flow(rate(20.0)),
            );
        }
    }
    for (hub, about, members) in CHANNELS {
        let members: Vec<Member> = members
            .iter()
            .filter(|&&(pc, s)| present(pc, s))
            .map(|&(pc, s)| Member::new(session(pc, s)).tooltip(format!("in {hub}")))
            .collect();
        if members.len() >= 2 {
            g.hyperedge(
                Node::new(hub, hub)
                    .color(tokens.colors.cat[4])
                    .radius(10.0)
                    .tooltip(about),
                members,
            );
        }
    }
    g
}

/// One settle measured on screen: from the first frame the layout moved to the frame it came to rest.
#[derive(Clone, Copy, Debug)]
pub struct Settle {
    /// Seconds on egui's clock.
    pub secs: f64,
    /// Layout steps run.
    pub steps: u32,
    /// Frames drawn.
    pub frames: u32,
}

/// The demo page.
pub struct Page {
    pub view: GraphView,
    pub pcs: usize,
    pub per: usize,
    /// Swaps a session every [`CHURN_SECS`].
    pub churn: bool,
    churn_step: u32,
    churn_at: f64,
    /// Holds the layout's heat so it never settles: the frame rate under load.
    pub stir: bool,
    /// Scales every edge's rate; 0 stops the flow.
    pub flow: f32,
    /// When the running settle began on egui's clock, and the frames drawn in it so far.
    began: Option<(f64, u32)>,
    /// The last settle measured.
    pub last: Option<Settle>,
    frames: VecDeque<f32>,
    show_ms: VecDeque<f32>,
}

impl Default for Page {
    fn default() -> Self {
        Self::new()
    }
}

impl Page {
    /// 5 PCs of 9 sessions: 50 nodes with the person, the conversation and the channels.
    pub fn new() -> Self {
        Self {
            view: GraphView::new("agents"),
            pcs: 5,
            per: 9,
            churn: false,
            churn_step: 0,
            churn_at: 0.0,
            stir: false,
            flow: 1.0,
            began: None,
            last: None,
            frames: VecDeque::new(),
            show_ms: VecDeque::new(),
        }
    }

    fn side(&mut self, ui: &mut Ui, graph: &Graph) {
        ui.heading("Graph");
        ui.add(egui::Slider::new(&mut self.pcs, 1..=PCS.len()).text("PCs"))
            .on_hover_text("Clusters: one per PC, its sessions inside");
        ui.add(egui::Slider::new(&mut self.per, 1..=SESSIONS_MAX).text("sessions per PC"))
            .on_hover_text("Sessions on each PC; nodes keep their places as sessions come and go");
        ui.check(&mut self.churn, format!("Churn every {CHURN_SECS:.0} s"))
            .on_hover_text(
                "Ends one session and starts another every few seconds, as a dashboard rebuilding the graph sees \
                 them: the others keep their places",
            );
        if ui
            .check(&mut self.stir, "Keep it moving")
            .on_hover_text("Holds the layout's heat so it never settles: the frame rate with the layout running")
            .changed()
        {
            self.view.layout_mut().hold_heat(if self.stir { STIR_HEAT } else { 0.0 });
        }
        ui.add(egui::Slider::new(&mut self.flow, 0.0..=10.0).text("flow").logarithmic(true))
            .on_hover_text(
                "Scales the events a minute of every edge: dots move faster and closer together as it grows, \
                 0 draws still edges",
            );
        ui.weak(format!(
            "{} nodes, {} edges, {} clusters",
            graph.nodes().len(),
            graph.edges().len(),
            graph.clusters().len()
        ));

        ui.separator();
        ui.heading("Measured");
        self.measured(ui);

        ui.separator();
        ui.heading("Selected");
        self.card(ui, graph);

        ui.separator();
        egui::CollapsingHeader::new("Forces")
            .id_salt("forces")
            .show(ui, |ui| forces(ui, &mut self.view));
    }

    fn measured(&self, ui: &mut Ui) {
        match (&self.last, self.began) {
            (_, Some(_)) => ui.label("settling…"),
            (Some(s), None) => ui
                .label(format!("settled in {:.0} ms: {} steps, {} frames", s.secs * 1000.0, s.steps, s.frames))
                .on_hover_text(
                    "From the first frame the layout moved to the frame it came to rest, on egui's clock; \
                     Re-layout measures again",
                ),
            (None, None) => ui.weak("No settle seen yet: Re-layout to measure one"),
        };
        if self.frames.is_empty() {
            return;
        }
        let mean = self.frames.iter().sum::<f32>() / self.frames.len() as f32;
        let worst = self.frames.iter().copied().fold(0.0, f32::max);
        let show = self.show_ms.iter().sum::<f32>() / self.show_ms.len().max(1) as f32;
        ui.label(format!("{:.0} fps, worst frame {:.1} ms", 1.0 / mean.max(1e-6), worst * 1000.0))
            .on_hover_text(format!(
                "Over the last {} frames; vsync is off on Wayland, so a moving layout draws as fast as it can",
                self.frames.len()
            ));
        ui.label(format!("canvas {show:.2} ms a frame"))
            .on_hover_text(
                "CPU time of GraphView::show: layout steps, hit tests and drawing, not the GPU",
            );
    }

    fn card(&mut self, ui: &mut Ui, graph: &Graph) {
        let Some(item) = self.view.selected().cloned() else {
            ui.weak("Nothing selected: click a node, an edge or a cluster");
            return;
        };
        match &item {
            Item::Node(id) => {
                if let Some(n) = graph.node_by(id) {
                    ui.label(RichText::new(&n.label).strong());
                    ui.label(&n.tooltip);
                    let edges = graph
                        .edges()
                        .iter()
                        .filter(|e| &e.from == id || &e.to == id)
                        .count();
                    ui.weak(format!("{id}, {edges} edges"));
                }
            }
            Item::Edge(id) => {
                if let Some(e) = graph.edge_by(id) {
                    ui.label(RichText::new(format!("{} → {}", e.from, e.to)).strong());
                    ui.label(&e.tooltip);
                }
            }
            Item::Cluster(id) => {
                if let Some(c) = graph.cluster_by(id) {
                    ui.label(RichText::new(&c.label).strong());
                    ui.label(&c.tooltip);
                }
            }
        }
        if ui
            .button("Clear")
            .on_hover_text("Clears the selection, as Esc over the canvas does")
            .clicked()
        {
            self.view.select(None);
        }
    }

    /// Counts frames and steps of the running settle and closes it when the layout comes to rest.
    fn measure(&mut self, ui: &Ui, frame_ms: f32) {
        let (now, dt) = ui.input(|i| (i.time, i.unstable_dt));
        self.frames.push_back(dt);
        self.show_ms.push_back(frame_ms);
        while self.frames.len() > FRAMES_KEPT_MAX {
            self.frames.pop_front();
        }
        while self.show_ms.len() > FRAMES_KEPT_MAX {
            self.show_ms.pop_front();
        }
        let layout = self.view.layout();
        self.began = match (self.began, layout.phase()) {
            // A held layout never settles: nothing to measure.
            _ if self.stir => None,
            (None, Phase::Moving) => Some((now - f64::from(dt), 1)),
            (Some((t, frames)), Phase::Moving) => Some((t, frames + 1)),
            (Some((t, frames)), Phase::Settled) => {
                self.last = Some(Settle {
                    secs: now - t,
                    steps: layout.steps(),
                    frames,
                });
                None
            }
            _ => None,
        };
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let tokens = Tokens::of_ui(ui);
        let now = ui.input(|i| i.time);
        if self.churn && now - self.churn_at >= CHURN_SECS {
            self.churn_at = now;
            self.churn_step += 1;
        }
        if self.churn {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(CHURN_SECS));
        }
        let graph = agent_graph(
            &tokens,
            self.pcs,
            self.per,
            if self.churn { self.churn_step } else { 0 },
            self.flow,
        );
        egui::Panel::right("graph-side")
            .min_size(280.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.side(ui, &graph));
            });
        egui::CentralPanel::default().show(ui, |ui| {
            let began = Instant::now();
            self.view.show(ui, &graph);
            let ms = began.elapsed().as_secs_f32() * 1000.0;
            self.measure(ui, ms);
        });
    }
}

/// A slider for each force, and Reset.
fn forces(ui: &mut Ui, view: &mut GraphView) {
    let mut p = view.layout().params().clone();
    let defaults = Params::default();
    let rows: [(&str, &mut f32, std::ops::RangeInclusive<f32>, &str); 12] = [
        (
            "edge length",
            &mut p.link_length,
            10.0..=200.0,
            "Rest length of an edge inside a cluster, in points",
        ),
        (
            "edge length across",
            &mut p.link_length_across,
            20.0..=400.0,
            "Rest length of an edge between clusters",
        ),
        (
            "edge pull",
            &mut p.link_strength,
            0.0..=1.0,
            "Pull of an edge inside a cluster towards its length",
        ),
        (
            "edge pull across",
            &mut p.link_strength_across,
            0.0..=1.0,
            "Pull of an edge between clusters",
        ),
        (
            "repulsion",
            &mut p.repulsion,
            0.0..=800.0,
            "Push between any two nodes",
        ),
        (
            "cluster pull",
            &mut p.cluster_pull,
            0.0..=0.5,
            "Pull of each node towards its cluster's centre",
        ),
        (
            "gravity",
            &mut p.gravity,
            0.0..=0.2,
            "Pull of every node towards the middle",
        ),
        (
            "node gap",
            &mut p.node_gap,
            0.0..=40.0,
            "Free space between two nodes, in points",
        ),
        (
            "cluster gap",
            &mut p.cluster_gap,
            0.0..=120.0,
            "Free space between two cluster outlines, in points",
        ),
        (
            "velocity decay",
            &mut p.velocity_decay,
            0.05..=0.9,
            "Share of its speed a node loses each step",
        ),
        (
            "cooling",
            &mut p.alpha_decay,
            0.005..=0.2,
            "How fast the heat falls each step: faster settles sooner",
        ),
        (
            "steps a second",
            &mut p.steps_per_second,
            30.0..=1200.0,
            "Layout steps a second while it moves",
        ),
    ];
    let mut changed = false;
    for (name, value, range, about) in rows {
        changed |= ui
            .add(egui::Slider::new(value, range).text(name))
            .on_hover_text(about)
            .changed();
    }
    if changed {
        view.layout_mut().set_params(p.clone());
    }
    if ui
        .add_enabled(p != defaults, egui::Button::new("Reset forces"))
        .on_hover_text("Puts every force back to its default")
        .on_disabled_hover_text("Every force is at its default already")
        .clicked()
    {
        view.layout_mut().set_params(defaults);
    }
}

impl crate::pages::Page for Page {
    fn ui(&mut self, ui: &mut Ui) {
        Page::ui(self, ui);
    }
}
