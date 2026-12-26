//! How a chart looks: on paper, or as in an app.

use ve_chart::{Chart, Dash, Mark, Palette, Role};

use crate::error::{DocError, Why};
use crate::limits::{FONT_PT, SIDE_MM};
use crate::take::{Length, Text, choices, inputs};

/// The colours of a picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Theme {
    /// White ground, thin lines, curves told apart by dashes and symbols as well as colours.
    #[default]
    Paper,
    /// As in a light app.
    Light,
    /// As in a dark app.
    Dark,
}

choices! {
    Theme {
        "paper" => Self::Paper, "white ground, thin lines, curves told apart without their colours";
        "light" => Self::Light, "as in a light app";
        "dark" => Self::Dark, "as in a dark app";
    }
}

inputs! {
    /// How it looks.
    struct LookSet {
        /// The colours: `paper` if left out.
        theme: Option<Theme>;
        /// The width of the picture, as `80 mm` or `3.5 in`; without it, that of the kind.
        width: Option<Length>;
        /// Its height; without it, in the proportion of the kind.
        height: Option<Length>;
        /// The size of its font, as `9 pt`; 8 pt if left out.
        font: Option<Length>;
        /// The faces of its texts, the first that a reader has, as `Libertinus Serif, serif`.
        face: Option<Text>;
        /// Whether it has colours; with `false` all is black and grey.
        colour: Option<bool>;
        /// Whether fine lines stand between those with numbers; they do if left out.
        fine_lines: Option<bool>;
        /// Whether what was read stands under the chart; it does if left out. The answer has it in any case.
        notes: Option<bool>;
    }
}

/// How a chart is drawn.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PictureLook {
    /// Its colours.
    pub theme: Theme,
    /// Its width and height in millimetres, within [`SIDE_MM`].
    pub size_mm: [f32; 2],
    /// Its font in points of print, within [`FONT_PT`]; lines and symbols grow with it.
    pub font_pt: f32,
    /// The faces of its texts, as CSS lists them; `None` for a common sans-serif one.
    pub face: Option<String>,
    /// Whether it has colours.
    pub has_colour: bool,
}

impl PictureLook {
    /// The usual look at a size in millimetres.
    pub(crate) fn of_size(size_mm: [f32; 2]) -> Self {
        Self {
            theme: Theme::Paper,
            size_mm,
            font_pt: 8.0,
            face: None,
            has_colour: true,
        }
    }

    /// Its colours.
    pub fn palette(&self) -> Palette {
        /// The strengths of black: far apart, and the faintest still read on white.
        const GREYS: [[u8; 3]; 2] = [[0x0f; 3], [0x55; 3]];
        let palette = match self.theme {
            Theme::Paper => Palette::PAPER,
            Theme::Light => Palette::LIGHT,
            Theme::Dark => Palette::DARK,
        };
        if self.has_colour {
            return palette;
        }
        let [strong, soft] = match self.theme {
            Theme::Dark => [[0xff - 0x0f; 3], [0xff - 0x55; 3]],
            Theme::Paper | Theme::Light => GREYS,
        };
        let mix = |k: u16| {
            let part = |i: usize| {
                let (from, to) = (u16::from(palette.ground[i]), u16::from(strong[i]));
                u8::try_from((from * (5 - k) + to * k) / 5).unwrap_or(u8::MAX)
            };
            [part(0), part(1), part(2)]
        };
        Palette {
            series: [strong, soft, strong, soft, strong],
            busy: strong,
            warning: strong,
            fault: strong,
            heat: vec![mix(0), mix(1), mix(2), mix(3), mix(4), mix(5)].into(),
            ..palette
        }
    }

    /// How wide lines are over those of the screen.
    pub(crate) fn line_width(&self) -> f32 {
        if self.theme == Theme::Paper { 0.6 } else { 1.0 }
    }

    /// Checks sizes that a caller may have set.
    pub(crate) fn check(&self) -> Result<(), DocError> {
        let is_in = |v: f32, [lo, hi]: [f32; 2]| v >= lo && v <= hi;
        let fields = ["width", "height"].into_iter().zip(self.size_mm);
        for (name, side) in fields {
            if !is_in(side, SIDE_MM) {
                let why = Why::Value("a side from 20 mm to 1000 mm belongs here");
                return Err(DocError::new(format!("look.{name}"), why));
            }
        }
        if !is_in(self.font_pt, FONT_PT) {
            let why = Why::Value("a size from 3 pt to 48 pt belongs here");
            return Err(DocError::new("look.font", why));
        }
        Ok(())
    }
}

impl LookSet {
    pub(crate) fn look(self, usual: [f32; 2]) -> Result<PictureLook, DocError> {
        let width = self.width.map_or(usual[0], |w| w.0);
        let height = self.height.map_or(width * usual[1] / usual[0], |h| h.0);
        let look = PictureLook {
            theme: self.theme.unwrap_or_default(),
            size_mm: [width, height],
            font_pt: self.font.map_or(8.0, |f| f.0 * 72.0 / 25.4),
            face: self.face.map(|t| t.0),
            has_colour: self.colour.unwrap_or(true),
        };
        look.check().map(|()| look)
    }
}

/// Gives each series of a pane whose lines look the same but for their colour dashes of its own.
pub(crate) fn tell_apart(chart: &mut Chart) {
    const DASHES: [Dash; 4] = [Dash::Solid, Dash::Dashed, Dash::DashDot, Dash::Dotted];
    for pane in &mut chart.panes {
        let mut series: Vec<(u8, Dash)> = Vec::new();
        for layer in &pane.layers {
            if let (Mark::Line(_), Role::Series(n)) = (&layer.mark, layer.look.role)
                && !series.iter().any(|(m, _)| *m == n)
            {
                series.push((n, layer.look.dash));
            }
        }
        let same = |a: &(u8, Dash)| series.iter().any(|b| a.0 != b.0 && a.1 == b.1);
        if !series.iter().any(same) {
            continue;
        }
        for layer in &mut pane.layers {
            if let (Mark::Line(_), Role::Series(n)) = (&layer.mark, layer.look.role)
                && let Some(at) = series.iter().position(|(m, _)| *m == n)
            {
                layer.look.dash = DASHES[at % DASHES.len()];
            }
        }
    }
}
