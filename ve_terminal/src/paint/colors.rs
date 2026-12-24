//! The colours of a cell in the theme (TERM-2).

use std::collections::HashMap;

use egui::Color32;
use ve_theme::Tokens;
use ve_theme::contrast::{AA_TEXT, ensure_contrast};

use crate::snapshot::{Cell, Ink, Look};

/// How many text colours are kept; a program can use any exact colour as a ground.
const INKS_MAX: usize = 4096;
/// How far a bright colour lies from its normal form toward the text colour.
const BRIGHT: f32 = 0.3;

/// The text colours worked out so far for one theme: making a colour legible takes too long to do per cell.
#[derive(Debug, Default)]
pub(super) struct Inks {
    /// The last one, as neighbours mostly look the same.
    last: Option<(Key, Color32)>,
    known: HashMap<Key, Color32>,
}

/// All that [`ink`] reads of a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    ink: Ink,
    ground: Ink,
    look: Look,
    is_selected: bool,
}

impl Inks {
    /// The colour of the text of `cell`, as [`ink`] gives it. `tokens` are the same in each call.
    pub(super) fn of(&mut self, cell: &Cell, tokens: &Tokens) -> Color32 {
        let key = Key {
            ink: cell.ink,
            ground: cell.ground,
            look: cell.look,
            is_selected: cell.is_selected,
        };
        if let Some((last, color)) = self.last
            && last == key
        {
            return color;
        }
        if self.known.len() >= INKS_MAX {
            self.known.clear();
        }
        let color = *self.known.entry(key).or_insert_with(|| ink(cell, tokens));
        self.last = Some((key, color));
        color
    }
}

/// The colour under `cell`, the selection first; `None` for the view's own.
pub(super) fn ground(cell: &Cell, tokens: &Tokens) -> Option<Color32> {
    if cell.is_selected {
        Some(tokens.colors.selection)
    } else if cell.look.inverse {
        Some(plain_ink(cell, tokens))
    } else {
        ground_color(cell.ground, tokens)
    }
}

/// The colour of the text of `cell`. It is never see-through, so that shapes may lie over each other.
///
/// A colour of the theme is moved until it reads on its ground. An exact colour stays as the program gave it, except
/// on the selection, which the program did not choose. Text in the ANSI colour of its own ground stays hidden.
fn ink(cell: &Cell, tokens: &Tokens) -> Color32 {
    let under = ground(cell, tokens).unwrap_or(tokens.colors.bg);
    let (text, plain) = if cell.look.inverse && !cell.is_selected {
        let plain = ground_color(cell.ground, tokens).unwrap_or(tokens.colors.bg);
        (cell.ground, plain)
    } else {
        (cell.ink, plain_ink(cell, tokens))
    };
    let is_hidden = !cell.is_selected && cell.ink == cell.ground && cell.ink != Ink::Default;
    let full = if is_hidden {
        under
    } else if cell.is_selected || !matches!(text, Ink::Rgb(_)) {
        ensure_contrast(plain, under, tokens.on(under), AA_TEXT)
    } else {
        plain
    };
    if cell.look.dim {
        under.lerp_to_gamma(full, 0.5)
    } else {
        full
    }
}

/// The colour of a separator in `cell` that carries on the ground of its neighbour: the same as that ground, also where
/// it would be hard to read as text.
pub(super) fn joined(cell: &Cell, tokens: &Tokens) -> Color32 {
    if cell.look.inverse {
        ground_color(cell.ground, tokens).unwrap_or(tokens.colors.bg)
    } else {
        ground_color(cell.ink, tokens).unwrap_or(tokens.colors.text)
    }
}

/// The colour the program gave the text of `cell`, before inverse video.
fn plain_ink(cell: &Cell, tokens: &Tokens) -> Color32 {
    let plain = if cell.look.bold {
        tokens.colors.title
    } else {
        tokens.colors.text
    };
    color(cell.ink, tokens).unwrap_or(plain)
}

/// The colour of `ink` as text in the theme of `tokens`: the ANSI colours as their nearest tokens, so that they follow
/// dark and light; `None` for the view's own.
pub(crate) fn color(ink: Ink, tokens: &Tokens) -> Option<Color32> {
    let colors = &tokens.colors;
    themed(ink, tokens, |index| match index {
        0 => colors.line_strong,
        8 => colors.text_muted,
        7 => colors.title,
        _ => colors.text,
    })
}

/// The colour of `ink` as a ground: black lies close to the view's own ground, white stands out from it.
fn ground_color(ink: Ink, tokens: &Tokens) -> Option<Color32> {
    let colors = &tokens.colors;
    themed(ink, tokens, |index| match index {
        0 => colors.surface_raised,
        8 => colors.line_strong,
        7 => colors.text_muted,
        _ => colors.text,
    })
}

/// The colour of `ink`, with black, white and their bright forms (0, 7, 8 and 15) by `grey`.
fn themed(ink: Ink, tokens: &Tokens, grey: impl Fn(u8) -> Color32) -> Option<Color32> {
    let colors = &tokens.colors;
    let index = match ink {
        Ink::Default => return None,
        Ink::Rgb([r, g, b]) => return Some(Color32::from_rgb(r, g, b)),
        Ink::Ansi(index) => index,
    };
    let hue = match index % 8 {
        1 => colors.crit,
        2 => colors.good,
        3 => colors.warn,
        4 => colors.figure.blue.ink,
        5 => colors.figure.purple.ink,
        6 => colors.figure.teal.ink,
        _ => return Some(grey(index)),
    };
    Some(if index < 8 {
        hue
    } else {
        hue.lerp_to_gamma(colors.text, BRIGHT)
    })
}

#[cfg(test)]
mod tests {
    use ve_theme::contrast::contrast;

    use super::*;

    fn cell(ink: Ink, ground: Ink, look: Look) -> Cell {
        Cell {
            symbol: 'x',
            marks: None,
            width: 1,
            ink,
            ground,
            look,
            is_selected: false,
        }
    }

    /// The view's own colour and the 16 ANSI ones.
    fn all() -> impl Iterator<Item = Ink> {
        std::iter::once(Ink::Default).chain((0..16).map(Ink::Ansi))
    }

    #[test]
    fn text_in_every_theme_colour_reads_on_every_other_one() {
        let inverse = Look {
            inverse: true,
            ..Look::default()
        };
        for tokens in [Tokens::dark(), Tokens::light()] {
            for (text, under) in all().flat_map(|text| all().map(move |under| (text, under))) {
                if text == under && text != Ink::Default {
                    continue;
                }
                for look in [Look::default(), inverse] {
                    let cell = cell(text, under, look);
                    let under = ground(&cell, &tokens).unwrap_or(tokens.colors.bg);
                    let found = contrast(ink(&cell, &tokens), under);
                    assert!(found >= 3.0, "{found} for {cell:?}");
                }
            }
        }
    }

    #[test]
    fn text_in_the_colour_of_its_ground_stays_hidden() {
        let tokens = Tokens::dark();
        for index in 0..16 {
            let cell = cell(Ink::Ansi(index), Ink::Ansi(index), Look::default());
            assert_eq!(Some(ink(&cell, &tokens)), ground(&cell, &tokens));
        }
    }

    #[test]
    fn a_bright_colour_differs_from_its_normal_form() {
        for tokens in [Tokens::dark(), Tokens::light()] {
            for index in 0..8 {
                let [normal, bright] =
                    [index, index + 8].map(|index| color(Ink::Ansi(index), &tokens));
                assert_ne!(normal, bright, "{index}");
            }
        }
    }

    #[test]
    fn a_black_ground_lies_close_to_the_views_own() {
        for tokens in [Tokens::dark(), Tokens::light()] {
            let cell = cell(Ink::Default, Ink::Ansi(0), Look::default());
            let black = ground(&cell, &tokens).expect("a ground");
            assert!(contrast(black, tokens.colors.bg) < 1.5, "{black:?}");
        }
    }

    #[test]
    fn a_separator_has_the_colour_of_the_ground_it_carries_on() {
        for tokens in [Tokens::dark(), Tokens::light()] {
            for index in 0..16 {
                let beside = cell(Ink::Default, Ink::Ansi(index), Look::default());
                let separator = cell(Ink::Ansi(index), Ink::Ansi(2), Look::default());
                let found = Some(joined(&separator, &tokens));
                assert_eq!(found, ground(&beside, &tokens), "{index}");
            }
        }
    }

    #[test]
    fn exact_colours_stay_as_the_program_gave_them() {
        let grey = Ink::Rgb([100; 3]);
        let cell = cell(grey, Ink::Rgb([110; 3]), Look::default());
        assert_eq!(
            ink(&cell, &Tokens::dark()),
            Color32::from_rgb(100, 100, 100)
        );
    }

    #[test]
    fn kept_colours_are_the_ones_worked_out() {
        let tokens = Tokens::dark();
        let mut inks = Inks::default();
        let mut cells: Vec<Cell> = all()
            .map(|text| cell(text, Ink::Ansi(4), Look::default()))
            .collect();
        let mut selected = cell(Ink::Ansi(1), Ink::Ansi(4), Look::default());
        selected.is_selected = true;
        cells.push(selected);
        for cell in cells.iter().chain(&cells) {
            assert_eq!(inks.of(cell, &tokens), ink(cell, &tokens), "{cell:?}");
        }
    }

    #[test]
    fn inverse_video_swaps_text_and_ground_also_the_views_own() {
        let tokens = Tokens::dark();
        let look = Look {
            inverse: true,
            ..Look::default()
        };
        let cell = cell(Ink::Default, Ink::Default, look);
        assert_eq!(ground(&cell, &tokens), Some(tokens.colors.text));
        assert_eq!(ink(&cell, &tokens), tokens.colors.bg);
    }

    #[test]
    fn dim_text_lies_between_its_colour_and_its_ground_and_is_opaque() {
        let tokens = Tokens::dark();
        let look = Look {
            dim: true,
            ..Look::default()
        };
        let white = Ink::Rgb([255; 3]);
        let dim = ink(&cell(white, Ink::Rgb([0; 3]), look), &tokens);
        assert!((100..156).contains(&dim.r()), "{dim:?}");
        assert_eq!(dim.a(), 255);
    }

    #[test]
    fn a_selected_cell_shows_the_selection_over_its_own_ground() {
        let tokens = Tokens::dark();
        let mut cell = cell(Ink::Default, Ink::Ansi(1), Look::default());
        cell.is_selected = true;
        assert_eq!(ground(&cell, &tokens), Some(tokens.colors.selection));
    }
}
