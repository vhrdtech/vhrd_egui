//! Status LED with a soft glow; a hollow ring without one for [`Status::Off`].
//!
//! Color never carries the state alone: [`StatusLight`] pairs the dot with a
//! text label by default. Use [`StatusLight::dot_only`] only where the label
//! sits right next to it anyway.
//!
//! Something under way draws its share done as a pie in the light's place, or a turning sector while that is not known
//! ([`StatusLight::share`]).

use egui::{Color32, Painter, Pos2, Response, Sense, Stroke, Ui, Vec2, Widget};
use ve_theme::paint::{pie, turning_pie};

use crate::theme::{DARK, Theme};

/// The glow around the dot, as a share of its diameter.
const GLOW: f32 = 0.9;
/// The width of the ring of a light that is off, as a share of its diameter.
const RING: f32 = 0.2;
/// The radius of a pie, as a share of the dot's diameter: a little wider than the dot, its ring included.
const PIE_RADIUS: f32 = 0.56;
/// The width of a pie's ring, points.
const PIE_RING: f32 = 1.2;

/// Node / link / service state, mapped onto the theme's status colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Good,
    Warn,
    Crit,
    /// Going on, nothing to do about it (working, landing, queued): the info blue, not a warning.
    Info,
    /// Offline, not connected, no data yet: nothing to judge. A hollow ring, so it differs from the others in shape too.
    Off,
}

impl Status {
    pub fn color(self, theme: &Theme) -> Color32 {
        match self {
            Self::Good => theme.good,
            Self::Warn => theme.warn,
            Self::Crit => theme.crit,
            Self::Info => theme.status.info.solid,
            Self::Off => theme.off,
        }
    }
}

/// What the light is drawn as.
#[derive(Clone, Copy)]
enum Form {
    Dot,
    /// Under way, this share done.
    Pie(f32),
    /// Under way, how far is not known.
    Turning,
}

/// A small glowing dot plus a label: `StatusLight::new(Status::Good, "direct").ui(ui)`.
#[must_use = "pass to ui.add() or call .ui(ui)"]
pub struct StatusLight {
    status: Status,
    label: Option<String>,
    diameter: f32,
    form: Form,
    theme: Theme,
}

impl StatusLight {
    pub fn new(status: Status, label: impl Into<String>) -> Self {
        Self {
            status,
            label: Some(label.into()),
            diameter: 8.0,
            form: Form::Dot,
            theme: DARK.clone(),
        }
    }

    /// Dot without text, for places where the label is adjacent anyway.
    pub fn dot_only(status: Status) -> Self {
        Self {
            status,
            label: None,
            diameter: 8.0,
            form: Form::Dot,
            theme: DARK.clone(),
        }
    }

    pub fn diameter(mut self, diameter: f32) -> Self {
        self.diameter = diameter;
        self
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Draws a pie filling clockwise in place of the dot: `share` done, 0 to 1, or a sector that turns
    /// ([`turning_pie`]) while that is not known. The turning one repaints while it shows.
    pub fn share(mut self, share: Option<f32>) -> Self {
        self.form = share.map_or(Form::Turning, Form::Pie);
        self
    }

    /// Paints the light alone, without its label, around `centre`: for a view that places its own marks. It allocates
    /// no room and its glow reaches 0.95 of the diameter from the centre.
    pub fn paint_at(&self, painter: &Painter, centre: Pos2) {
        let (color, d) = (self.status.color(&self.theme), self.diameter);
        if self.status != Status::Off {
            for (reach, opacity) in [(0.5, 0.12), (0.25, 0.25)] {
                let radius = d * (0.5 + GLOW * reach);
                painter.circle_filled(centre, radius, color.gamma_multiply(opacity));
            }
        }
        if matches!(self.form, Form::Dot) {
            if self.status == Status::Off {
                let ring = Stroke::new(d * RING, color);
                painter.circle_stroke(centre, (d - ring.width) * 0.5, ring);
            } else {
                painter.circle_filled(centre, d * 0.5, color);
            }
            return;
        }
        let radius = d * PIE_RADIUS;
        painter.circle(
            centre,
            radius,
            self.theme.panel_bg,
            Stroke::new(PIE_RING, color),
        );
        let inner = radius - PIE_RING / 2.0;
        match self.form {
            Form::Turning => turning_pie(painter, centre, inner, color),
            Form::Pie(share) if share > 0.0 => {
                painter.add(pie(centre, inner, share, color));
            }
            Form::Pie(_) | Form::Dot => {}
        }
    }

    fn paint_dot(&self, ui: &mut Ui) -> Response {
        let side = Vec2::splat(self.diameter * (1.0 + GLOW));
        let (rect, response) = ui.allocate_exact_size(side, Sense::hover());
        if ui.is_rect_visible(rect) {
            self.paint_at(ui.painter(), rect.center());
        }
        response
    }
}

impl Widget for StatusLight {
    fn ui(self, ui: &mut Ui) -> Response {
        match self.label.clone() {
            None => self.paint_dot(ui),
            Some(label) => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let text_color = self.theme.text_muted;
                    let r = self.paint_dot(ui);
                    r | ui.label(egui::RichText::new(label).color(text_color).size(11.0))
                })
                .inner
            }
        }
    }
}
