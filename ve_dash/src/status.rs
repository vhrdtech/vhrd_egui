//! Status LED with a soft glow.
//!
//! Color never carries the state alone: [`StatusLight`] pairs the dot with a
//! text label by default. Use [`StatusLight::dot_only`] only where the label
//! sits right next to it anyway.
//!
//! Something under way draws its share done as a pie in the light's place ([`StatusLight::share`]).

use egui::{Color32, Painter, Pos2, Response, Sense, Stroke, Ui, Vec2, Widget};
use ve_theme::menu::UNKNOWN_SHARE;
use ve_theme::paint::pie;

use crate::theme::{DARK, Theme};

/// The glow around the dot, as a share of its diameter.
const GLOW: f32 = 0.9;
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

/// A small glowing dot plus a label: `StatusLight::new(Status::Good, "direct").ui(ui)`.
#[must_use = "pass to ui.add() or call .ui(ui)"]
pub struct StatusLight {
    status: Status,
    label: Option<String>,
    diameter: f32,
    /// The share done of something under way; none for a plain dot.
    share: Option<f32>,
    theme: Theme,
}

impl StatusLight {
    pub fn new(status: Status, label: impl Into<String>) -> Self {
        Self {
            status,
            label: Some(label.into()),
            diameter: 8.0,
            share: None,
            theme: DARK.clone(),
        }
    }

    /// Dot without text, for places where the label is adjacent anyway.
    pub fn dot_only(status: Status) -> Self {
        Self {
            status,
            label: None,
            diameter: 8.0,
            share: None,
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

    /// Draws a pie filling clockwise in place of the dot: `share` done, 0 to 1, or a quarter while that is not
    /// known, to say it is busy.
    pub fn share(mut self, share: Option<f32>) -> Self {
        self.share = Some(share.unwrap_or(UNKNOWN_SHARE));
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
        match self.share {
            None => {
                painter.circle_filled(centre, d * 0.5, color);
            }
            Some(share) => {
                let radius = d * PIE_RADIUS;
                let ring = Stroke::new(PIE_RING, color);
                painter.circle(centre, radius, self.theme.panel_bg, ring);
                if share > 0.0 {
                    painter.add(pie(centre, radius - PIE_RING / 2.0, share, color));
                }
            }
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
