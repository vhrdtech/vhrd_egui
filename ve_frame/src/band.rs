//! The owner band (CHR-64): a thin strip in an owner's colour along the top of a frame's header or a tab, so
//! the tiles of several projects open at once tell apart.

use egui::{Color32, Id, Rect, Sense, Ui, pos2};

/// How thick the band is, points.
pub const BAND_H: f32 = 3.0;

/// What a tile belongs to: a project, a session, a device. The host draws a band in its colour on the tile's
/// head while tiles of more than one owner are open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owner {
    /// Stable key the host tells owners apart by, such as a project's path or id.
    pub key: String,
    /// The owner's name as a person reads it, in the band's tooltip.
    pub name: String,
    /// The band's colour; `None` takes the theme's owner colour by the owner's turn (`ve_theme::Palette::owner`).
    pub color: Option<Color32>,
}

impl Owner {
    /// The owner `key`, named `name`, coloured by the theme.
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            color: None,
        }
    }

    /// The band in `color` instead of the theme's colour.
    #[must_use]
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
}

/// Paint the band in `color` along the top of `head` (a header or a tab), its tooltip `why`. Returns the
/// band's rectangle.
pub fn paint_band(ui: &Ui, id: Id, head: Rect, color: Color32, why: &str) -> Rect {
    let band = Rect::from_min_max(head.min, pos2(head.right(), head.top() + BAND_H));
    ui.painter().rect_filled(band, 0.0, color);
    ui.interact(band, id.with("ve_frame_band"), Sense::hover())
        .on_hover_text(why);
    band
}
