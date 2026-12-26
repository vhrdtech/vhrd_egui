//! How a layer looks, small, for a list or a legend beside a chart.

use egui::{Mesh, Response, Sense, Shape, Ui, vec2};
use ve_chart::Look;
use ve_theme::Tokens;

use crate::colours::{paint, palette};
use crate::pencil::{Pencil, Tools};

/// The length of the line, in points.
const LENGTH: f32 = 18.0;

/// Shows the line of `look` with its symbol, as high as a line of text and in the colours of the theme.
pub fn swatch(ui: &mut Ui, look: &Look) -> Response {
    let size = vec2(LENGTH, ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let colours = palette(&Tokens::of_ui(ui));
    let ink = paint(colours.role(look.role), 1.0);
    let mut mesh = Mesh::default();
    let mut tools = Tools::default();
    let mut pencil = Pencil {
        mesh: &mut mesh,
        tools: &mut tools,
        origin: rect.left_center().to_vec2(),
        pixel: 1.0 / ui.ctx().pixels_per_point(),
    };
    let line = [[0.0, 0.0], [LENGTH, 0.0]];
    pencil.line(
        line.into_iter(),
        (look.width, ink),
        (look.dash.pattern(), true),
    );
    pencil.symbols(&[[LENGTH / 2.0, 0.0]], (look.symbol, look.size), ink);
    ui.painter().add(Shape::mesh(mesh));
    response
}
