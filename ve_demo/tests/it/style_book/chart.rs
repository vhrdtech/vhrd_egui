//! A chart.

use egui::vec2;
use ve_chart::{Axis, Chart, Dash, Layer, Look, Mark, Pane, Role, Rule, Series, Xy};
use ve_chart_ui::ChartView;

use super::picture;

/// The chart of the picture, points.
const SIZE: egui::Vec2 = vec2(620.0, 260.0);

#[test]
fn a_chart() {
    picture("chart", SIZE.x + 24.0, |ui| {
        let secs: Vec<f64> = (0..200).map(|i| f64::from(i) * 5e-6).collect();
        let step = |rise: f64| -> Vec<f64> {
            let volts = |t: &f64| 3.3 * (1.0 - (-t / rise).exp() * (t / 2.4e-5).cos());
            secs.iter().map(volts).collect()
        };
        let (before, after) = (step(1.5e-4), step(6e-5));
        ui.allocate_ui(SIZE, |ui| {
            ui.set_max_size(SIZE);
            // --8<-- [start:chart]
            let line =
                |volts| Mark::Line(Series::new(secs.clone(), volts).expect("as many of each"));
            let limit = Look::role(Role::Outline).dash(Dash::Dotted);
            let layers = [
                Layer::new("before", line(before), Look::series(0)),
                Layer::new("after", line(after), Look::series(1).dash(Dash::Dashed)),
                Layer::new("limit", Mark::Rule(Rule::Y(5.0)), limit),
            ];
            let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Output", "V"));
            let chart = Chart::new([Pane::new(plane, layers)]);
            // keep the view with the app's state: it knows the zoom and the pins
            let mut view = ChartView::new("step").title("Step of the output");
            let r = view.show(ui, &chart);
            if let Some(hit) = r.clicked {
                // show the tape at `hit.values[0]`
                let _ = hit;
            }
            // --8<-- [end:chart]
        });
    });
}
