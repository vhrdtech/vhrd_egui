//! The line of colours (THM-67): even gaps, and a neutral mark of the picked one that keeps off its neighbours.

use egui::{Color32, Rect, Theme, Ui};
use egui_kittest::kittest::Queryable;
use ve_theme::Tokens;
use ve_theme::menu::{ColorPick, ColorRow, Swatch};

use super::red_marks::{edges, fills, harness};

const COLORS: usize = 9;
const PICKED: usize = 4;

fn palette() -> Vec<Swatch> {
    (0..COLORS)
        .map(|i| Swatch::new(format!("Colour {i}"), color(i)))
        .collect()
}

fn color(i: usize) -> Color32 {
    Color32::from_rgb(10, 200, 100 + i as u8)
}

fn row(width: f32) -> impl FnMut(&mut Ui, &mut ColorPick) + 'static {
    let palette = palette();
    move |ui, pick| {
        ui.set_width(width);
        ColorRow::new(pick, &palette)
            .divide_before(6)
            .own("A colour of one's own")
            .show(ui);
    }
}

#[test]
fn the_gaps_of_a_colour_row_are_even() {
    for width in [201.0, 214.0, 223.5, 240.0] {
        // the wheel is the picked one, so every dot fills its place
        let h = harness(
            Theme::Dark,
            ColorPick::Own(Color32::from_rgb(1, 2, 3)),
            row(width),
        );
        let dots: Vec<Rect> = fills(&h)
            .into_iter()
            .filter(|(_, c)| (0..COLORS).any(|i| color(i) == *c))
            .map(|(r, _)| r)
            .collect();
        assert_eq!(dots.len(), COLORS);
        let on_line = |r: &Rect| r.height() == dots[0].height() && r.top() == dots[0].top();
        let mut parts: Vec<Rect> = fills(&h)
            .into_iter()
            .map(|(r, _)| r)
            .filter(|r| on_line(r))
            .collect();
        parts.sort_by(|a, b| a.left().total_cmp(&b.left()));
        assert_eq!(parts.len(), COLORS + 2, "the dots and both lines");
        let gaps: Vec<f32> = parts
            .windows(2)
            .map(|w| w[1].left() - w[0].right())
            .collect();
        assert!(
            gaps[0] > 0.0 && gaps.iter().all(|g| (g - gaps[0]).abs() < 0.01),
            "{width}: {gaps:?}"
        );
    }
}

#[test]
fn the_picked_colour_has_a_neutral_mark_off_its_neighbours() {
    for theme in [Theme::Dark, Theme::Light] {
        let h = harness(theme, ColorPick::Listed(PICKED), row(214.0));
        let c = Tokens::of(&h.ctx, theme).colors;
        assert_eq!(edges(&h, c.primary), Vec::<Rect>::new(), "{theme:?}");
        let place = h.get_by_label(&format!("Colour {PICKED}")).rect();
        let marks: Vec<Rect> = edges(&h, c.text)
            .into_iter()
            .filter(|r| place.expand(1.0).contains_rect(*r))
            .collect();
        let [mark] = marks[..] else {
            panic!("{theme:?}: one mark on the picked colour: {marks:?}")
        };
        for (dot, fill) in fills(&h) {
            if fill == color(PICKED) {
                assert!(
                    mark.shrink(1.0).contains_rect(dot),
                    "{theme:?}: room around"
                );
            } else if (0..COLORS).any(|i| color(i) == fill) {
                assert!(
                    !mark.expand(1.0).intersects(dot),
                    "{theme:?}: {mark:?} {dot:?}"
                );
            }
        }
    }
}
