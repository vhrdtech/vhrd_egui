//! ve_diagram's demo: the supplies of a bench from its plug to its loads, with switches that ask and a list that
//! lights what the pointer is on, and a large made-up diagram (DIAG-5).

use egui::Ui;
use ve_diagram::{
    Column, Diagram, DiagramView, Edge, Flow, Frame, Item, Kind, Node, NodeId, Port, PortPlace,
    Row, State,
};
use ve_theme::props::Segmented;
use ve_theme::{Tokens, UiExt as _};

/// How long the bench takes to answer a switch, in seconds.
const ANSWER_SECS: f64 = 0.6;
/// The width of the list beside the canvas.
const LIST_WIDTH: f32 = 190.0;
/// The nodes of the large diagram.
const LARGE: usize = 300;

/// What the canvas shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    /// The bench as it answers.
    #[default]
    Bench,
    /// The bench before its first answer.
    Unread,
    /// The bench after it has left.
    Gone,
    /// Three hundred nodes.
    Large,
}

/// The bench: what it last said, and what it was asked.
#[derive(Clone, Debug)]
pub struct Bench {
    /// Whether the switches of the motor and of the camera are closed.
    pub closed: [bool; 2],
    /// The switch asked, and when it answers.
    asked: Option<(usize, f64)>,
    /// Whether the converter is folded.
    pub folded: bool,
}

impl Default for Bench {
    fn default() -> Self {
        Self {
            closed: [true, false],
            asked: None,
            folded: false,
        }
    }
}

/// The nodes behind the two switches.
const SWITCHED: [&str; 2] = ["motor", "camera"];

impl Bench {
    /// The diagram of the bench, with every part in the state `shown` says.
    pub fn diagram(&self, shown: Shown) -> Diagram {
        let whole = match shown {
            Shown::Unread => State::unread("The bench has not answered yet."),
            Shown::Gone => State::gone("The bench left 12 s ago. Plug it in to go on."),
            Shown::Bench | Shown::Large => State::Ready,
        };
        let is_live = shown == Shown::Bench;
        let or_whole = |state: State| if is_live { state } else { whole.clone() };
        let flow = |on: bool| if on { Flow::Live } else { Flow::Idle };
        let mut d = Diagram::new();
        d.frame(Frame::new("board", "Power board").tooltip("Revision C, serial 0042"))
            .frame(Frame::new("logic", "Logic").parent("board"))
            .node(
                Node::new("plug", "Mains plug")
                    .flow(Flow::Live)
                    .column(Column::First)
                    .port(Port::right("24 V").at(PortPlace::Row(0)))
                    .row(Row::new("out", "24.1 V"))
                    .row(Row::new("current", "2.31 A").tooltip("Mean of the last second")),
            )
            .node(
                Node::new("battery", "Battery")
                    .flow(Flow::Live)
                    .column(Column::First)
                    .port(Port::right("cells").at(PortPlace::Row(0)))
                    .row(Row::new("charge", "87 %"))
                    .tooltip("Six cells in series, takes over when the plug is pulled"),
            )
            .node(
                Node::new("path", "Power path")
                    .frame("board")
                    .flow(Flow::Live)
                    .port(Port::left("plug"))
                    .port(Port::left("battery"))
                    .port(Port::right("out"))
                    .row(Row::new("from", "plug")),
            )
            .node(
                Node::new("buck", "Converter")
                    .frame("board")
                    .flow(Flow::Live)
                    .state(or_whole(State::warning(
                        "warm",
                        "71 °C, it slows down at 85 °C.",
                    )))
                    .folded(self.folded)
                    .port(Port::left("in"))
                    .port(Port::right("5 V").at(PortPlace::Row(0)))
                    .port(Port::right("3.3 V").at(PortPlace::Row(1)))
                    .row(Row::new("5 V", "1.20 A").tooltip("Limit 3 A"))
                    .row(Row::new("3.3 V", "0.34 A").tooltip("Limit 1 A"))
                    .row(Row::new("heat", "71 °C")),
            )
            .node(
                Node::new("cpu", "Controller")
                    .frame("logic")
                    .flow(Flow::Live)
                    .port(Port::left("supply"))
                    .port(Port::right("bus"))
                    .row(Row::new("load", "12 %")),
            )
            .node(
                Node::new("radio", "Radio")
                    .frame("logic")
                    .flow(Flow::Trouble)
                    .state(or_whole(State::trouble(
                        "silent",
                        "No answer on the bus since 14:02.",
                    )))
                    .port(Port::left("supply"))
                    .port(Port::left("bus")),
            )
            .node(
                Node::new("fan", "Fan")
                    .column(Column::Last)
                    .flow(Flow::Idle)
                    .state(or_whole(State::not_now(
                        "Runs once the converter is over 75 °C.",
                    ))),
            );
        for (i, title) in ["Motor", "Camera"].into_iter().enumerate() {
            d.node(
                Node::new(SWITCHED[i], title)
                    .column(Column::Last)
                    .flow(flow(self.closed[i])),
            );
        }
        d.edge(
            Edge::new(("plug", "24 V"), ("path", "plug"))
                .flow(Flow::Live)
                .tooltip("24 V"),
        )
        .edge(
            Edge::new(("battery", "cells"), ("path", "battery"))
                .flow(Flow::Idle)
                .tooltip("Waits until the plug is pulled"),
        )
        .edge(
            Edge::new(("path", "out"), ("buck", "in"))
                .flow(Flow::Live)
                .tooltip("24 V"),
        )
        .edge(Edge::new(("buck", "3.3 V"), ("cpu", "supply")).flow(Flow::Live))
        .edge(
            Edge::new(("buck", "3.3 V"), ("radio", "supply"))
                .flow(Flow::Live)
                .state(or_whole(State::trouble("low", "2.61 V, needs 3.0 V."))),
        )
        .edge(
            Edge::new(("cpu", "bus"), ("radio", "bus"))
                .flow(Flow::Carries(Kind::Data))
                .dashed()
                .tooltip("Serial bus"),
        )
        .edge(Edge::new(("buck", "5 V"), "fan").flow(Flow::Idle));
        for (i, port) in [("path", "out"), ("buck", "5 V")].into_iter().enumerate() {
            let state = match self.asked {
                Some((asked, _)) if asked == i => State::switching(!self.closed[i]),
                _ => State::Ready,
            };
            d.edge(
                Edge::new(port, SWITCHED[i])
                    .flow(Flow::Live)
                    .switch(Some(self.closed[i]))
                    .state(or_whole(state)),
            );
        }
        if is_live {
            return d;
        }
        // Nothing live stands behind any part, so every part says so.
        let mut still = Diagram::new();
        for f in d.frames() {
            still.frame(f.clone());
        }
        for n in d.nodes() {
            still.node(n.clone().state(whole.clone()));
        }
        for e in d.edges() {
            still.edge(e.clone().state(whole.clone()));
        }
        still
    }
}

/// `count` nodes in frames of twelve, joined to later ones: the same on every run.
pub fn large(tokens: &Tokens, count: usize) -> Diagram {
    let mut d = Diagram::new();
    for f in 0..count.div_ceil(12) {
        d.frame(Frame::new(format!("f{f}"), format!("Group {}", f + 1)));
    }
    for i in 0..count {
        let mut n = Node::new(format!("n{i}"), format!("Part {}", i + 1))
            .frame(format!("f{}", i / 12))
            .port(Port::left("in"))
            .port(Port::right("out"));
        if i % 12 == 0 {
            n = n.color(tokens.colors.cat[i / 12 % tokens.colors.cat.len()]);
        }
        for r in 0..i * 7 % 3 {
            n = n.row(Row::new(
                format!("value {}", r + 1),
                format!("{}", i * 37 % 100),
            ));
        }
        d.node(n);
        // Most follow one of their own group, the first of a group one of an earlier group.
        if i > 0 {
            let before = if i % 12 == 0 {
                (i / 12 - 1) / 2 * 12 + 7
            } else {
                i - 1 - i * 5 % (i % 12)
            };
            d.edge(Edge::new(
                (format!("n{before}"), "out"),
                (format!("n{i}"), "in"),
            ));
        }
    }
    d
}

/// The page's state.
#[derive(Debug)]
pub struct Page {
    /// What it shows.
    pub shown: Shown,
    /// The bench.
    pub bench: Bench,
    /// The canvas.
    pub view: DiagramView,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            shown: Shown::default(),
            bench: Bench::default(),
            view: DiagramView::new("diagram").title("Bench supplies"),
        }
    }
}

impl Page {
    /// Draws the page.
    pub fn ui(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        if let Some((i, at)) = self.bench.asked {
            if now >= at {
                self.bench.closed[i] = !self.bench.closed[i];
                self.bench.asked = None;
            } else {
                let wait = std::time::Duration::from_secs_f64(at - now);
                ui.ctx().request_repaint_after(wait);
            }
        }
        let diagram = match self.shown {
            Shown::Large => large(&Tokens::of_ui(ui), LARGE),
            shown => self.bench.diagram(shown),
        };
        ui.horizontal(|ui| {
            let changed = Segmented::new(&mut self.shown)
                .id_salt("diagram-shown")
                .item(Shown::Bench, "Live", "The bench as it answers now")
                .item(Shown::Unread, "Not read", "Before its first answer")
                .item(Shown::Gone, "Away", "After it has left")
                .item(Shown::Large, "300 nodes", "A made-up diagram of 300 nodes")
                .show(ui)
                .changed();
            if changed {
                self.view.fit();
                self.view.select(None);
            }
            let copy = ui
                .button("Copy as SVG")
                .on_hover_text("Puts the whole diagram on the clipboard, as an SVG document");
            if copy.clicked()
                && let Some(svg) = self.view.to_svg()
            {
                ui.ctx().copy_text(svg);
            }
        });
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(LIST_WIDTH);
                self.list(ui, &diagram);
            });
            let r = self.view.show(ui, &diagram);
            if r.fold_clicked == Some(NodeId::from("buck")) {
                self.bench.folded = !self.bench.folded;
                ui.ctx().request_repaint();
            }
            if let Some((edge, _)) = r.switch_wanted
                && let Some(i) = SWITCHED.iter().position(|&id| edge.to.node == id.into())
                && self.bench.asked.is_none()
            {
                self.bench.asked = Some((i, now + ANSWER_SECS));
                ui.ctx().request_repaint();
            }
        });
    }

    /// The nodes by name: pointing at one lights it on the canvas, a click selects it.
    fn list(&mut self, ui: &mut Ui, diagram: &Diagram) {
        ui.muted_label("Point at a name to find it");
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, 18.0, diagram.nodes().len(), |ui, rows| {
                for n in &diagram.nodes()[rows] {
                    let item = Item::Node(n.id.clone());
                    let is_selected = self.view.selected() == Some(&item);
                    let r = ui
                        .selectable_label(is_selected, &*n.title)
                        .on_hover_text("Lights it with what it is joined to; a click selects it");
                    if r.hovered() {
                        self.view.highlight(item.clone());
                    }
                    if r.clicked() {
                        self.view.select((!is_selected).then_some(item));
                    }
                }
            });
    }
}

impl crate::pages::Page for Page {
    fn ui(&mut self, ui: &mut Ui) {
        Page::ui(self, ui);
    }
}
