//! The layered diagram.

use egui::vec2;
use ve_diagram::{Column, Diagram, DiagramView, Edge, Flow, Frame, Node, Port, PortPlace, Row};
use ve_diagram::{DiagramResponse, State};

use super::picture;

/// The canvas of both pictures, points.
const SIZE: egui::Vec2 = vec2(620.0, 210.0);

fn show(ui: &mut egui::Ui, diagram: &Diagram) -> DiagramResponse {
    let mut view = DiagramView::new("diagram").without_controls();
    ui.allocate_ui(SIZE, |ui| {
        ui.set_max_size(SIZE);
        view.show(ui, diagram)
    })
    .inner
}

#[test]
fn a_diagram() {
    picture("diagram", SIZE.x + 24.0, |ui| {
        let motor_on = true;
        // --8<-- [start:diagram]
        let mut d = Diagram::new();
        d.frame(Frame::new("board", "Board"))
            .node(
                Node::new("plug", "Plug")
                    .flow(Flow::Live)
                    .port(Port::right("out").at(PortPlace::Row(0)))
                    .row(Row::new("out", "24.1 V")),
            )
            .node(
                Node::new("conv", "Converter")
                    .frame("board")
                    .flow(Flow::Live)
                    .port(Port::left("in"))
                    .port(Port::right("5 V")),
            )
            .node(
                Node::new("cpu", "Controller")
                    .frame("board")
                    .flow(Flow::Live),
            )
            .node(
                Node::new("motor", "Motor")
                    .column(Column::Last)
                    .flow(Flow::Live),
            )
            .edge(Edge::new(("plug", "out"), ("conv", "in")).flow(Flow::Live))
            .edge(Edge::new(("conv", "5 V"), "cpu").flow(Flow::Live))
            .edge(
                Edge::new(("plug", "out"), "motor")
                    .flow(Flow::Live)
                    .switch(Some(motor_on)),
            );
        // --8<-- [end:diagram]
        let r = show(ui, &d);
        // --8<-- [start:diagram-switch]
        if let Some((_edge, _on)) = r.switch_wanted {
            // send the request; `motor_on` changes when the device has answered
        }
        // --8<-- [end:diagram-switch]
    });
}

#[test]
fn a_diagram_in_every_state() {
    picture("diagram_states", SIZE.x + 24.0, |ui| {
        let states = [
            ("Live", Flow::Live, State::Ready),
            ("Idle", Flow::Idle, State::Ready),
            ("Unread", Flow::Live, State::unread("Not read yet.")),
            ("Not now", Flow::Idle, State::not_now("Starts later.")),
            ("Busy", Flow::Live, State::switching(true)),
            ("Warning", Flow::Live, State::warning("warm", "71 °C")),
            (
                "Trouble",
                Flow::Trouble,
                State::trouble("off", "No answer."),
            ),
            ("Gone", Flow::Live, State::gone("Unplugged.")),
        ];
        let mut d = Diagram::new();
        for (i, (name, flow, state)) in states.into_iter().enumerate() {
            let (from, to) = (format!("from{i}"), format!("to{i}"));
            // Two to a line: a chain of four.
            d.node(
                Node::new(from.as_str(), name)
                    .flow(flow)
                    .state(state.clone())
                    .row(Row::new("value", "4.2")),
            )
            .node(
                Node::new(to.as_str(), "next")
                    .flow(flow)
                    .state(state.clone()),
            )
            .edge(
                Edge::new(from.as_str(), to.as_str())
                    .flow(flow)
                    .state(state),
            );
            if i % 2 == 1 {
                d.edge(Edge::new(format!("to{}", i - 1), from.as_str()).dimmed(true));
            }
        }
        show(ui, &d);
    });
}
