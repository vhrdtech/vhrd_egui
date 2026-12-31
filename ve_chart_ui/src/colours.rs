//! The colours of a chart, from the theme.

use egui::Color32;
use ve_chart::{Palette, Rgb};
use ve_theme::Tokens;

/// The colours of `tokens` as a chart uses them.
pub fn palette(tokens: &Tokens) -> Palette {
    let c = &tokens.colors;
    let base = if is_dark(c.bg) {
        Palette::DARK
    } else {
        Palette::LIGHT
    };
    let ground = rgb(c.bg);
    let mut heat = base.heat.clone();
    heat.to_mut()[0] = ground;
    Palette {
        ground,
        text: rgb(c.text),
        axis: rgb(c.text_muted),
        series: c.cat.map(rgb),
        outline: rgb(c.text),
        warning: rgb(c.status.warning.solid),
        fault: rgb(c.status.error.solid),
        heat,
        ..base
    }
}

fn is_dark(c: Color32) -> bool {
    let [r, g, b, _] = c.to_array().map(u32::from);
    r * 3 + g * 6 + b < 1_280
}

fn rgb(c: Color32) -> Rgb {
    [c.r(), c.g(), c.b()]
}

/// `c` at a strength from 0 to 1.
pub(crate) fn paint([r, g, b]: Rgb, strength: f32) -> Color32 {
    Color32::from_rgb(r, g, b).gamma_multiply(strength.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ve_chart::check_palette;

    #[test]
    fn both_themes_pass_the_checker() {
        for tokens in [Tokens::dark(), Tokens::light()] {
            assert_eq!(check_palette(&palette(&tokens)), []);
        }
    }
}
