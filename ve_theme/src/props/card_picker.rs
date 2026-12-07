//! [`CardPicker`] (THM-34): one choice out of a few, each as a 64 pt card with an icon, a title, a description
//! and a radio mark.
//!
//! The cards share the width and wrap onto more rows when they would get narrower than [`CARD_WIDTH_MIN`]. The
//! picker is one tab stop (the picked card, else the first one that is on); the arrow keys move the pick and
//! the focus over the cards that are on. A card that is off says why on hover. The selection marker glides
//! from card to card ([`crate::motion::Glide`]), the radio dot and the hover fill fade
//! ([`crate::motion::toggle`], [`crate::motion::fade`]).

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Color32, CornerRadius, Galley, Id, Key, Modifiers, Rect, Response, Sense, Stroke, StrokeKind,
    Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use std::sync::Arc;

use super::{input_fill, theme_of};
use crate::Tokens;
use crate::icons::{Icon, IconImage};
use crate::motion::{self, Glide};

/// A card's height, points.
pub const CARD_HEIGHT: f32 = 64.0;
/// Narrowest a card gets before the cards wrap onto another row, points.
pub const CARD_WIDTH_MIN: f32 = 168.0;
/// The icon's side, points.
const ICON_SIDE: f32 = 24.0;
/// The radio mark's outer radius, points.
const RADIO_RADIUS: f32 = 6.0;
/// Most cards one picker shows; more are ignored. A picker is for a few.
pub const CARDS_MAX: usize = 64;

/// One card of a picker.
struct Card<T> {
    value: T,
    icon: Icon,
    title: String,
    description: String,
    disabled_because: Option<String>,
}

/// One choice out of a few as cards: `CardPicker::new(&mut mode).card(Mode::Fast, ph::LIGHTNING, "Fast",
/// "Less detail, quick to draw").show(ui)`.
///
/// The response is the picker's; `changed()` says a card was picked by a click or an arrow key.
#[must_use = "call .show(ui)"]
pub struct CardPicker<'a, T> {
    value: &'a mut T,
    cards: Vec<Card<T>>,
    id_salt: Option<Id>,
    width: Option<f32>,
}

impl<'a, T: PartialEq + Clone> CardPicker<'a, T> {
    /// A choice on `value`.
    pub fn new(value: &'a mut T) -> Self {
        Self {
            value,
            cards: Vec::new(),
            id_salt: None,
            width: None,
        }
    }

    /// A card choosing `value`. Its description is the card's hover text too, so a cut line can be read.
    pub fn card(
        self,
        value: T,
        icon: impl Into<Icon>,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        self.card_if(value, icon, title, description, None::<String>)
    }

    /// A card that is off when `disabled_because` is `Some`, saying why on hover.
    pub fn card_if(
        mut self,
        value: T,
        icon: impl Into<Icon>,
        title: impl Into<String>,
        description: impl Into<String>,
        disabled_because: Option<impl Into<String>>,
    ) -> Self {
        if self.cards.len() < CARDS_MAX {
            self.cards.push(Card {
                value,
                icon: icon.into(),
                title: title.into(),
                description: description.into(),
                disabled_because: disabled_because.map(Into::into),
            });
        }
        self
    }

    /// Key the picker's ids by this (two pickers with the same cards in one `Ui`).
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = Some(Id::new(salt));
        self
    }

    /// Lay the cards out over `width` points instead of the width on offer.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Draw it.
    pub fn show(self, ui: &mut Ui) -> Response {
        let Self {
            value,
            cards,
            id_salt,
            width,
        } = self;
        let t = Tokens::of_ui(ui);
        let theme = theme_of(ui);
        let gap = t.space.m;
        let avail = width.unwrap_or_else(|| ui.available_width());
        let layout = grid(avail, gap, cards.len());
        let (auto_id, rect) = ui.allocate_space(vec2(avail, layout.height(gap)));
        let id = id_salt.map_or(auto_id, |s| ui.id().with(s));
        let mut response = ui.interact(rect, id, Sense::hover());
        let group_on = ui.is_enabled();
        let on: Vec<bool> = cards
            .iter()
            .map(|c| group_on && c.disabled_because.is_none())
            .collect();
        let card_id = |i: usize| id.with(("card", i));

        // The arrow keys first, so the tab stop and the focus follow the new pick in this very frame.
        let focused = (0..cards.len()).find(|i| ui.memory(|m| m.has_focus(card_id(*i))));
        let mut picked = None;
        if let Some(from) = focused {
            let step = ui.input_mut(|i| {
                let mut s = 0i32;
                for (key, d) in [
                    (Key::ArrowRight, 1),
                    (Key::ArrowDown, 1),
                    (Key::ArrowLeft, -1),
                    (Key::ArrowUp, -1),
                ] {
                    if i.consume_key(Modifiers::NONE, key) {
                        s = d;
                    }
                }
                s
            });
            if step != 0 {
                picked = next_on(&on, from, step);
            }
        }
        if let Some(from) = focused {
            // The arrows are the picker's while a card has focus, not egui's move to the next widget.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    card_id(from),
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
        }
        if let Some(to) = picked {
            ui.memory_mut(|m| {
                m.request_focus(card_id(to));
                m.set_focus_lock_filter(
                    card_id(to),
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
        }
        let current = picked
            .or_else(|| {
                cards
                    .iter()
                    .position(|c| c.value == *value)
                    .filter(|i| on[*i])
            })
            .or_else(|| on.iter().position(|o| *o));

        // Backgrounds, interaction, then the glided marker, then the content over it.
        let radius = CornerRadius::same(t.radius.m);
        let mut rects = Vec::with_capacity(cards.len());
        let mut responses = Vec::with_capacity(cards.len());
        for (i, &enabled) in on.iter().enumerate() {
            let r = layout.rect(rect, gap, i);
            rects.push(r);
            let sense = match (on[i], Some(i) == current) {
                (false, _) => Sense::hover(),
                (true, true) => Sense::click(),
                (true, false) => Sense::CLICK,
            };
            let resp = ui.interact(r, card_id(i), sense);
            let hover = motion::fade(ui, card_id(i).with("hover"), resp.hovered() && enabled);
            let fill = input_fill(&t, theme).lerp_to_gamma(t.colors.hover, 0.6 * hover);
            let line = t.colors.line.lerp_to_gamma(t.colors.line_strong, hover);
            ui.painter().rect(
                r,
                radius,
                fill,
                Stroke::new(t.stroke.thin, line),
                StrokeKind::Inside,
            );
            responses.push(resp);
        }
        let selected = cards.iter().position(|c| c.value == *value);
        if let Some(s) = selected {
            let marker = Glide::new(id.with("marker"))
                .within(rect.min)
                .rect(ui, rects[s]);
            ui.painter().rect(
                marker,
                radius,
                t.colors.selection,
                Stroke::new(t.stroke.thin, t.colors.focus),
                StrokeKind::Inside,
            );
        }

        for (i, card) in cards.iter().enumerate() {
            let r = rects[i];
            let resp = &responses[i];
            let is_selected = selected == Some(i);
            self::paint_card(ui, &t, card, r, on[i], is_selected, card_id(i));
            if resp.has_focus() {
                ui.painter().rect_stroke(
                    r,
                    radius,
                    Stroke::new(t.stroke.thick, t.colors.focus),
                    StrokeKind::Inside,
                );
            }
            let (title, enabled) = (card.title.clone(), on[i]);
            resp.widget_info(|| {
                WidgetInfo::selected(WidgetType::RadioButton, enabled, is_selected, &title)
            });
            let tip = match &card.disabled_because {
                Some(why) => why.clone(),
                None => card.description.clone(),
            };
            resp.clone().on_hover_text(tip);
            if on[i] && resp.clicked() {
                picked = Some(i);
            }
        }
        if let Some(i) = picked
            && cards[i].value != *value
        {
            *value = cards[i].value.clone();
            response.mark_changed();
        }
        response
    }
}

/// The card after `from` in direction `step` (±1) that is on, wrapping round; `None` when no other is on.
fn next_on(on: &[bool], from: usize, step: i32) -> Option<usize> {
    let n = on.len() as i32;
    (1..n)
        .map(|k| (from as i32 + step * k).rem_euclid(n) as usize)
        .find(|i| on[*i])
}

/// How the cards sit: `cols` of equal width, `rows` of them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grid {
    cols: usize,
    rows: usize,
    card_width: f32,
}

/// The grid of `n` cards over `avail` points with `gap` between them: as many columns as keep each card at
/// [`CARD_WIDTH_MIN`] or wider, at least one.
fn grid(avail: f32, gap: f32, n: usize) -> Grid {
    let fit = ((avail + gap) / (CARD_WIDTH_MIN + gap)).floor().max(1.0) as usize;
    let cols = fit.min(n.max(1));
    Grid {
        cols,
        rows: n.div_ceil(cols),
        card_width: ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(1.0),
    }
}

impl Grid {
    fn height(&self, gap: f32) -> f32 {
        if self.rows == 0 {
            0.0
        } else {
            self.rows as f32 * CARD_HEIGHT + (self.rows as f32 - 1.0) * gap
        }
    }

    /// Card `i`'s rectangle in a picker whose area is `area`.
    fn rect(&self, area: Rect, gap: f32, i: usize) -> Rect {
        let (row, col) = (i / self.cols, i % self.cols);
        Rect::from_min_size(
            pos2(
                area.left() + col as f32 * (self.card_width + gap),
                area.top() + row as f32 * (CARD_HEIGHT + gap),
            ),
            vec2(self.card_width, CARD_HEIGHT),
        )
    }
}

fn job(text: &str, font: egui::FontId, color: Color32, width: f32, rows: usize) -> LayoutJob {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping {
        max_width: width,
        max_rows: rows,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    job
}

/// A card's icon, texts and radio mark over its background.
fn paint_card<T>(
    ui: &Ui,
    t: &Tokens,
    card: &Card<T>,
    rect: Rect,
    on: bool,
    selected: bool,
    id: Id,
) {
    let pad = t.space.l;
    let text_color = if !on {
        t.colors.text_muted.gamma_multiply(0.7)
    } else if selected {
        t.legible(t.colors.text, t.colors.selection)
    } else {
        t.colors.text
    };
    let muted = if on {
        t.legible(t.colors.text_muted, t.colors.selection)
    } else {
        text_color
    };
    let painter = ui.painter();

    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + pad + ICON_SIDE / 2.0, rect.center().y),
        vec2(ICON_SIDE, ICON_SIDE),
    );
    IconImage::new(card.icon)
        .size(ICON_SIDE)
        .ink(if on { t.colors.accent } else { muted })
        .paint(painter, t, icon_rect);

    let radio_x = rect.right() - pad - RADIO_RADIUS;
    let text_left = icon_rect.right() + t.space.l;
    let text_w = (radio_x - RADIO_RADIUS - t.space.m - text_left).max(1.0);
    let title = painter.layout_job(job(
        &card.title,
        t.type_scale.body.font_id(),
        text_color,
        text_w,
        1,
    ));
    let inner = rect.height() - 2.0 * t.space.m;
    let desc_font = t.type_scale.caption.font_id();
    let mut desc: Arc<Galley> = painter.layout_job(job(
        &card.description,
        desc_font.clone(),
        if selected { text_color } else { muted },
        text_w,
        2,
    ));
    if title.size().y + desc.size().y > inner {
        desc = painter.layout_job(job(
            &card.description,
            desc_font,
            if selected { text_color } else { muted },
            text_w,
            1,
        ));
    }
    let block = title.size().y + desc.size().y;
    let top = rect.center().y - block / 2.0;
    let title_h = title.size().y;
    painter.galley(pos2(text_left, top), title, text_color);
    painter.galley(pos2(text_left, top + title_h), desc, muted);

    // The radio mark: a ring, and a dot that fades in on the pick.
    let c = pos2(radio_x, rect.center().y);
    let dot = motion::toggle(ui, id.with("dot"), selected);
    let ring = if !on {
        t.colors.line
    } else if selected {
        t.colors.focus
    } else {
        t.colors.line_strong
    };
    painter.circle_stroke(c, RADIO_RADIUS - 0.5, Stroke::new(t.stroke.medium, ring));
    if dot > 0.0 {
        painter.circle_filled(
            c,
            (RADIO_RADIUS - 3.0) * dot,
            if on { t.colors.focus } else { ring },
        );
    }
}

/// The gallery's sub-pane: a picker of three cards with one off, and a narrow one that wraps.
pub(crate) fn gallery(ui: &mut Ui, mode: &mut u8) {
    use crate::icons::ph;
    super::SubPane::new("Cards")
        .summary(format!("pick {}", *mode + 1))
        .tooltip("Card picker: one choice out of a few as cards")
        .show(ui, |ui| {
            CardPicker::new(mode)
                .id_salt("gallery cards")
                .card(0, ph::LIGHTNING, "Fast", "Less detail, answers at once")
                .card(1, ph::SCALES, "Balanced", "The default: a little of both")
                .card_if(
                    2,
                    ph::CROSSHAIR,
                    "Precise",
                    "Full detail, takes a while to draw",
                    Some("needs the GPU: none was found"),
                )
                .show(ui);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cards_wrap_when_they_would_be_too_narrow() {
        let g = grid(360.0, 8.0, 3);
        assert_eq!((g.cols, g.rows), (2, 2));
        assert!(g.card_width >= CARD_WIDTH_MIN);
        let g = grid(120.0, 8.0, 3);
        assert_eq!((g.cols, g.rows), (1, 3));
        let g = grid(900.0, 8.0, 3);
        assert_eq!((g.cols, g.rows), (3, 1));
        assert_eq!(grid(900.0, 8.0, 0).rows, 0);
    }

    #[test]
    fn the_arrows_skip_cards_that_are_off_and_wrap_round() {
        let on = [true, false, true];
        assert_eq!(next_on(&on, 0, 1), Some(2));
        assert_eq!(next_on(&on, 2, 1), Some(0));
        assert_eq!(next_on(&on, 0, -1), Some(2));
        assert_eq!(next_on(&[true, false], 0, 1), None);
    }
}
