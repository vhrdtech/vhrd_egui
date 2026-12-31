//! The bottom bar (CHR-5, section C of the chrome design): status items on the left, fixed-width readouts on the
//! right, an optional progress strip along the top edge (a plain line by default, or one with a vernier scale), the jobs and the
//! session's messages as popovers, and a collapse ladder that ends in a state that fits any width.
//!
//! ```ignore
//! let jobs = Jobs::default();
//! let messages = Messages::default();
//! let out = BottomBar::new(&mut settings, &jobs, &messages)
//!     .left(Item::link(Tone::Good, "dev0 · USB · 12 Mbit/s"))
//!     .left(Item::recording("00:12:04", "1.2 GB"))
//!     .right(Item::readout("frame", "frame", "4.2 ms", 7))
//!     .show(ui);
//! if let Some(id) = out.action { run(id); }
//! let job = jobs.start("Spectrogram L3"); // from any thread
//! job.set(0.42);
//! let asks = messages.push(Message::new(Tone::Warn, "Claude waits for an answer").lasting());
//! asks.change(Message::new(Tone::Neutral, "Claude: approved")); // the warning ends with its cause
//! ```
//!
//! Sizes, colours and radii come from [`ve_theme::Tokens`]: the density is `Tokens::chrome` (S3). What is not a token (counts of ticks and characters) is in
//! [`BarStyle`]. Shapes (strip, bars, lights, glyphs, highlights) are built from pixel-aligned quads, so they are
//! crisp at any scale.
//! The light style (S29) is the app-wide `Tokens::chrome.lights` (`LightStyle`, CHR-6).
//!
//! The messages count what the person has not seen: a warning or an error stops counting once its row was on screen
//! in the open list, a [`Message::lasting`] one when its [`MessageHandle`] ends it.
//!
//! An item that only shows a value (link, recording, text, readout) has no hover ground and reads as a label.
//! An item that opens a popover (messages, jobs, the fold, a choice, [`Item::popover`]) is a toggle of it: the
//! hover ground says it can be clicked, a stronger neutral ground stays while the popover is open, and a
//! second click or Escape closes it. A toggle that is on ([`Item::toggle`]) is turned round: a light ground with
//! dark text, the other way in the light theme. No item has a button frame.

mod cells;
mod draw;
mod item;
mod paint;
mod popover;
mod track;

use std::collections::HashMap;
use std::sync::Arc;

use egui::{
    Color32, FontId, Galley, Id, Rect, Response, Role, Sense, Shape, Ui, WidgetInfo, pos2, vec2,
};
use ve_theme::Tokens;

use cells::{Cell, Inputs, Ladder, Metrics, Popover, build, mean_progress, strip_tooltip};
pub use item::Item;
pub use track::{
    Clock, Job, Jobs, MESSAGES_MAX, Message, MessageAction, MessageHandle, Messages, wall_clock,
};

/// The progress strip along the bar's top edge (S8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ProgressStrip {
    /// The plain line with a scale under it: main ticks hang from the fill, lit where done. Ahead of the fill
    /// only the unlit scale shows; the strip's hover gives the exact percent.
    Vernier,
    /// A plain blue line, as thick as the thick stroke: the default.
    #[default]
    Plain,
    /// No strip; the job item still shows progress.
    Off,
}

/// What the person can set on the bar, all of it on the bar's context menu. The density (S3) is in
/// `ve_theme::Tokens`, shared by the whole chrome.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BarSettings {
    /// The progress strip (S8).
    pub strip: ProgressStrip,
    /// Ids of the readouts switched off (S10). Everything not listed shows.
    pub hidden_readouts: Vec<String>,
}

impl BarSettings {
    /// Whether the readout `id` shows.
    pub fn shows(&self, id: &str) -> bool {
        !self.hidden_readouts.iter().any(|h| h == id)
    }

    /// Switch the readout `id` on or off.
    pub fn set_shown(&mut self, id: &str, shown: bool) {
        self.hidden_readouts.retain(|h| h != id);
        if !shown {
            self.hidden_readouts.push(id.to_owned());
        }
    }
}

/// Counts and limits that are not design tokens; every length comes from `Tokens`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarStyle {
    /// Every this many main-scale ticks is a long one.
    pub long_tick_every: u32,
    /// Characters of an error or warning count.
    pub count_chars: usize,
    /// Characters of a job's percentage ("100 %").
    pub percent_chars: usize,
    /// The job bar's width in main-scale pitches (`space.m` each).
    pub job_bar_pitches: u32,
    /// Holes per side of the recording light.
    pub recording_holes: u8,
    /// Only this many characters of a message are laid out for the bar; the popover shows it whole.
    pub message_chars_max: usize,
}

impl Default for BarStyle {
    fn default() -> Self {
        Self {
            long_tick_every: 8,
            count_chars: 2,
            percent_chars: 5,
            job_bar_pitches: 8,
            recording_holes: 4,
            message_chars_max: 256,
        }
    }
}

/// What the bar reports after a frame.
#[derive(Clone, Debug)]
pub struct BarOutput {
    /// An action chosen in the messages popover.
    pub action: Option<String>,
    /// The id of an item clicked this frame (the bar's own: `"messages"`, `"jobs"`, `"fold"`); a button picked in
    /// the fold counts too. A disabled item is never reported.
    pub clicked: Option<String>,
    /// A choice's id and the index of the option picked this frame (in its popover or in the fold).
    pub chosen: Option<(String, usize)>,
    /// Every item drawn, with its rectangle: for tests and for anchoring toasts at the bar's right end.
    pub items: Vec<(String, Rect)>,
    /// The mean progress of the jobs that know theirs (what the strip shows).
    pub progress: Option<f32>,
    /// How many things the collapse ladder folded away (readouts first, then left items from the right).
    pub folded: usize,
    /// The bar's own rectangle.
    pub rect: Rect,
}

/// The app's own popover contents, by item id (see [`Item::popover`]).
pub(super) type Contents<'a> = Vec<(String, Box<dyn FnMut(&mut Ui) + 'a>)>;

/// The bottom bar: build it, add items, [`BottomBar::show`] it.
#[must_use = "call .show(ui)"]
pub struct BottomBar<'a> {
    settings: &'a mut BarSettings,
    jobs: &'a Jobs,
    messages: &'a Messages,
    left: Vec<Item>,
    right: Vec<Item>,
    style: BarStyle,
    contents: Contents<'a>,
}

/// Where a cell sits.
struct Placed {
    rect: Rect,
    right: bool,
}

impl<'a> BottomBar<'a> {
    /// A bar over the app's settings, jobs and messages.
    pub fn new(settings: &'a mut BarSettings, jobs: &'a Jobs, messages: &'a Messages) -> Self {
        Self {
            settings,
            jobs,
            messages,
            left: Vec::new(),
            right: Vec::new(),
            style: BarStyle::default(),
            contents: Vec::new(),
        }
    }

    /// The content of the popover of the [`Item::popover`] with this `id`, drawn while it is open, or of the
    /// [`Item::slot`] with this `id`, drawn in its cell every frame; either in the fold's list while the item is
    /// folded.
    pub fn content(mut self, id: impl Into<String>, add: impl FnMut(&mut Ui) + 'a) -> Self {
        self.contents.push((id.into(), Box::new(add)));
        self
    }

    /// An item on the left, in order (links, recording, text); the messages and the jobs follow them.
    pub fn left(mut self, item: Item) -> Self {
        self.left.push(item);
        self
    }

    /// An item on the right, in order. Readouts (see [`Item::readout`]) can be switched off by the person and
    /// fold into a "⌃ n" item when the window is narrow.
    pub fn right(mut self, item: Item) -> Self {
        self.right.push(item);
        self
    }

    /// The bar's counts and limits.
    pub fn style(mut self, style: BarStyle) -> Self {
        self.style = style;
        self
    }

    /// Draw the bar across the available width.
    pub fn show(self, ui: &mut Ui) -> BarOutput {
        let Self {
            settings,
            jobs,
            messages,
            left,
            right,
            style,
            mut contents,
        } = self;
        jobs.notify.attach(ui.ctx());
        messages.notify.attach(ui.ctx());
        let m = Metrics::new(Tokens::of_ui(ui), ui.ctx().pixels_per_point(), style);
        let bar_id = ui.scope_id().with("ve_dash::bar");
        let size = vec2(ui.available_width(), m.chrome.bottom_bar);
        let (rect, bg) = ui.allocate_exact_size(size, Sense::CLICK);

        let job_views = jobs.views();
        let summary = messages.summary();
        let readouts: Vec<&Item> = right
            .iter()
            .filter(|i| i.is_readout() && settings.shows(&i.id))
            .collect();
        let inputs = Inputs {
            key: bar_id,
            left: &left,
            right: &right,
            readouts,
            summary: &summary,
            jobs: &job_views,
        };
        let (ladder, left_cells, right_cells) = fit(ui, &m, &inputs, rect.width());

        let painter = ui.painter_at(rect);
        paint::ground(&painter, &m, rect);
        let progress = mean_progress(&job_views);
        let inset = top_inset(&m, progress.map(|_| settings.strip));
        if let Some(mean) = progress {
            painter.add(Shape::mesh(paint::strip(&m, rect, mean, settings.strip)));
            if settings.strip != ProgressStrip::Off {
                let strip_rect = Rect::from_min_size(rect.min, vec2(rect.width(), inset));
                let strip_resp = ui.interact(strip_rect, bar_id.with("strip"), Sense::hover());
                strip_resp.on_hover_text(strip_tooltip(&job_views, settings.strip));
            }
        }

        let placed = place(&m, rect, inset, &left_cells, &right_cells);
        let cells: Vec<&Cell> = left_cells.iter().chain(&right_cells).collect();
        let responses = interact(ui, &m, bar_id, &cells, &placed);

        let mut out = BarOutput {
            progress,
            action: None,
            clicked: None,
            chosen: None,
            items: Vec::new(),
            folded: ladder.folded,
            rect,
        };
        for (i, ((cell, at), resp)) in cells.iter().zip(&placed).zip(&responses).enumerate() {
            let mut data = popover::Data {
                messages,
                jobs: &job_views,
                contents: &mut contents,
                scroll_to: None,
                unseen: popover::Unseen::default(),
            };
            // Before the painting, so the ground of an open item shows in the frame its popover opens.
            let open = popover::show(&m, resp, cell, &mut data, &mut out);
            let held = match cell.popover {
                Popover::Button { on: Some(true) } if cell.disabled.is_some() => paint::Held::OnOff,
                Popover::Button { on: Some(true) } => paint::Held::On,
                _ if open => paint::Held::Open,
                _ => paint::Held::No,
            };
            let clickable = !cell.is_value() && cell.disabled.is_none();
            paint::item_highlight(
                &painter,
                &m,
                at.rect,
                paint::Highlight {
                    fill: clickable && (resp.hovered() || resp.has_focus()),
                    held,
                    ring: ve_theme::shows_focus(resp),
                },
            );
            paint::cell(&painter, &m, cell, at.rect, held);
            if matches!(cell.popover, Popover::Slot) {
                draw_slot(ui, &m, cell, at.rect, &mut contents);
            }
            if placed.get(i + 1).is_some_and(|n| n.right == at.right) {
                paint::divider(&painter, &m, at.rect);
            }
            if resp.clicked() && cell.disabled.is_none() {
                out.clicked = Some(cell.id.clone());
            }
            out.items.push((cell.id.clone(), at.rect));
            let own = right
                .iter()
                .find(|it| it.is_readout() && it.id == cell.id && cell.readout);
            popover::context_menu(resp, settings, &right, own);
        }
        popover::context_menu(&bg, settings, &right, None);
        for ((cell, _), resp) in cells.iter().zip(&placed).zip(responses) {
            // A slot's widgets carry their own tooltips.
            if !matches!(cell.popover, Popover::Slot) {
                resp.on_hover_text(cell.tooltip.clone());
            }
        }
        out
    }
}

/// Draws the app's content of the slot `cell` into `rect`, inside the cell's padding if it keeps any.
fn draw_slot(ui: &mut Ui, m: &Metrics, cell: &Cell, rect: Rect, contents: &mut Contents<'_>) {
    let Some((_, add)) = contents.iter_mut().find(|(id, _)| *id == cell.id) else {
        return;
    };
    let inner = rect.shrink2(vec2(m.cell_pad(cell), 0.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("ve_dash::slot", &cell.id))
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    add(&mut child);
}

/// The first step of the ladder that fits `width`; the last step (all folded that can) is taken whatever the
/// width: the pinned slots narrow there, and the bar is clipped to its rectangle.
fn fit(ui: &Ui, m: &Metrics, inp: &Inputs, width: f32) -> (Ladder, Vec<Cell>, Vec<Cell>) {
    let (mut left, mut right, units) = build(ui, m, inp, Ladder::step(0));
    let max_step = 3 + units;
    let mut n = 0;
    loop {
        let ladder = Ladder::step(n);
        let used: f32 = left
            .iter()
            .chain(&right)
            .map(|c| m.cell_width(c))
            .sum::<f32>()
            + 2.0 * m.tokens.space.xs;
        if used <= width || n >= max_step {
            cells::narrow(left.iter_mut().chain(&mut right), used - width);
            return (ladder, left, right);
        }
        n += 1;
        (left, right, _) = build(ui, m, inp, Ladder::step(n));
    }
}

/// The room above the items: the progress strip's height while it shows `strip` (the fill, and under it the
/// ticks of a vernier), and never less than the room under them, so items sit centred when no strip shows.
fn top_inset(m: &Metrics, strip: Option<ProgressStrip>) -> f32 {
    let s = &m.tokens;
    let height = match strip {
        Some(ProgressStrip::Vernier) => paint::vernier_height(s),
        Some(ProgressStrip::Plain) => s.stroke.thick,
        Some(ProgressStrip::Off) | None => s.stroke.thin,
    };
    height.max(s.space.xs)
}

/// Rectangles on whole pixels: the left group from the left edge, the right group from the right edge.
fn place(m: &Metrics, bar: Rect, inset: f32, left: &[Cell], right: &[Cell]) -> Vec<Placed> {
    // Items sit below the strip: it never runs through an item's words or glyphs.
    let top = m.snap(bar.top() + inset);
    let height = m.snap(bar.bottom() - m.tokens.space.xs - top);
    let mut out = Vec::new();
    let mut x = m.snap(bar.left() + m.tokens.space.xs);
    for cell in left {
        let w = m.cell_width(cell);
        out.push(Placed {
            rect: Rect::from_min_size(pos2(x, top), vec2(w, height)),
            right: false,
        });
        x += w;
    }
    let mut x = m.snap(bar.right() - m.tokens.space.xs);
    let mut rights = Vec::new();
    for cell in right.iter().rev() {
        let w = m.cell_width(cell);
        x -= w;
        rights.push(Placed {
            rect: Rect::from_min_size(pos2(x, top), vec2(w, height)),
            right: true,
        });
    }
    rights.reverse();
    out.extend(rights);
    out
}

/// One response per cell, in reading order so Tab and the arrows walk left to right. An id is the cell's own
/// (and its group's), so a job starting does not renumber the others.
fn interact(ui: &Ui, m: &Metrics, bar_id: Id, cells: &[&Cell], placed: &[Placed]) -> Vec<Response> {
    let _ = m;
    let mut seen: HashMap<(bool, &str), usize> = HashMap::new();
    cells
        .iter()
        .zip(placed)
        .map(|(cell, at)| {
            let nth = seen.entry((at.right, cell.id.as_str())).or_default();
            let id = bar_id.with(("item", at.right, &cell.id, *nth));
            *nth += 1;
            // A slot's own widgets take the clicks on it.
            let sense = match cell.popover {
                Popover::Slot => Sense::hover(),
                _ => Sense::click(),
            };
            let resp = ui.interact(at.rect, id, sense);
            let kind = match cell.popover {
                Popover::Choice { .. } => Role::ComboBox,
                Popover::None => Role::Label,
                _ => Role::Button,
            };
            let enabled = cell.disabled.is_none();
            match cell.popover {
                Popover::Button { on: Some(on) } => resp.widget_info(|| {
                    WidgetInfo::selected(Role::Button, enabled, on, cell.label.clone())
                }),
                _ => resp.widget_info(|| WidgetInfo::labeled(kind, enabled, cell.label.clone())),
            }
            resp
        })
        .collect()
}

/// `text` as a one-line galley no wider than `max`, cut with "…". Only the first `chars_max` characters are
/// considered, and the cut is found by bisection: a long text costs a few layouts, not one per character.
pub(super) fn fit_text(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    max: f32,
    chars_max: usize,
) -> Arc<Galley> {
    let layout = |s: String| ui.painter().layout_no_wrap(s, font.clone(), color);
    let chars: Vec<char> = text.chars().take(chars_max.saturating_add(1)).collect();
    let whole = layout(chars.iter().take(chars_max).collect());
    if chars.len() <= chars_max && whole.size().x <= max {
        return whole;
    }
    let (mut lo, mut hi) = (0, chars.len().min(chars_max));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cut: String = chars[..mid].iter().collect();
        if layout(format!("{}…", cut.trim_end())).size().x <= max {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let cut: String = chars[..lo].iter().collect();
    layout(format!("{}…", cut.trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readouts_switch_off_and_on() {
        let mut s = BarSettings::default();
        assert!(s.shows("frame"));
        s.set_shown("frame", false);
        s.set_shown("frame", false);
        assert!(!s.shows("frame"));
        assert_eq!(s.hidden_readouts.len(), 1);
        s.set_shown("frame", true);
        assert!(s.shows("frame"));
    }
}
