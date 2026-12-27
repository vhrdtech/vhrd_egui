//! What the bar is made of: segments, cells, and the collapse ladder that picks how much of it fits.

use std::sync::Arc;

use egui::{Color32, FontId, Galley, Id, Ui};
use ve_theme::{Chrome, Tokens, Tone};

use super::item::{Item, ItemKind};
use super::track::{JobView, Summary};
use super::{BarStyle, ProgressStrip, fit_text};
use crate::steady::steady_of;

/// One step of the collapse ladder: the newest message's text, then the job's label, then the recording's
/// size go; then readouts, and after them the left items from the right, fold into the "⌃ n" item.
#[derive(Clone, Copy, Default)]
pub(super) struct Ladder {
    pub message_text: bool,
    pub job_label: bool,
    pub recording_size: bool,
    pub folded: usize,
}

impl Ladder {
    pub(super) fn step(n: usize) -> Self {
        Self {
            message_text: n < 1,
            job_label: n < 2,
            recording_size: n < 3,
            folded: n.saturating_sub(3),
        }
    }
}

/// How a cell opens: its popover, if any.
pub(super) enum Popover {
    None,
    Messages,
    Jobs,
    /// What the fold holds: each folded item keeps what it can do.
    Fold(Vec<FoldRow>),
    /// A button: a click is the item's whole action, nothing opens. A toggle carries its state.
    Button {
        on: Option<bool>,
    },
    /// The app's own content, drawn by its closure.
    Custom,
    /// A cell the app draws itself (CHR-44): its closure draws into the cell, and into the fold's list while folded.
    Slot,
    /// A choice: the options, one selected.
    Choice {
        options: Vec<String>,
        selected: usize,
    },
}

/// One item inside the fold: its words, and its own popover's content when it has one.
pub(super) struct FoldRow {
    pub id: String,
    pub label: String,
    pub value: String,
    pub content: Popover,
    pub disabled: Option<String>,
}

pub(super) enum Glyph {
    Error,
    Warn,
    Chevron,
}

pub(super) enum Seg {
    Text {
        galley: Arc<Galley>,
        width: f32,
        right: bool,
    },
    Light(Tone),
    Recording {
        paused: bool,
    },
    Gap,
    Glyph(Glyph, Color32),
    Bar {
        fraction: Option<f32>,
    },
    /// Room the app draws in, this many points wide.
    Room(f32),
}

pub(super) struct Cell {
    pub id: String,
    pub label: String,
    pub tooltip: String,
    pub segs: Vec<Seg>,
    pub popover: Popover,
    /// A readout (it can fold, and the person can switch it off).
    pub readout: bool,
    /// What the fold lists for this cell.
    pub line: (String, String),
    /// Why the cell (a button or a choice) cannot be used now.
    pub disabled: Option<String>,
    /// No room beside the content: a slot whose content reaches the dividers.
    pub flush: bool,
    /// A slot that never folds, and the least width of its content.
    pub least: Option<f32>,
}

impl Cell {
    /// Shows a value only (a link, a recording, text, a readout) or the app's own widgets (a slot): no click on the
    /// cell itself does anything, so it never looks like a button.
    pub(super) fn is_value(&self) -> bool {
        matches!(self.popover, Popover::None | Popover::Slot)
    }

    /// Opens a popover: a toggle of it.
    pub(super) fn opens(&self) -> bool {
        !matches!(
            self.popover,
            Popover::None | Popover::Button { .. } | Popover::Slot
        )
    }
}

pub(super) struct Metrics {
    pub tokens: Arc<Tokens>,
    pub chrome: Chrome,
    pub ppp: f32,
    pub style: BarStyle,
}

impl Metrics {
    pub(super) fn new(tokens: Arc<Tokens>, ppp: f32, style: BarStyle) -> Self {
        Self {
            chrome: tokens.chrome,
            tokens,
            ppp,
            style,
        }
    }
    pub(super) fn snap(&self, v: f32) -> f32 {
        (v * self.ppp).round() / self.ppp
    }
    fn ceil(&self, v: f32) -> f32 {
        (v * self.ppp).ceil() / self.ppp
    }
    pub(super) fn pad(&self) -> f32 {
        self.tokens.space.m
    }
    pub(super) fn gap(&self) -> f32 {
        self.tokens.space.s
    }
    pub(super) fn icon(&self) -> f32 {
        self.snap(self.chrome.text_size)
    }
    pub(super) fn light_w(&self) -> f32 {
        self.tokens.space.m
    }
    /// A job's progress bar, points.
    pub(super) fn job_bar(&self) -> f32 {
        self.style.job_bar_pitches as f32 * self.tokens.space.m
    }
    pub(super) fn font(&self, mono: bool) -> FontId {
        if mono {
            FontId::monospace(self.chrome.text_size)
        } else {
            FontId::proportional(self.chrome.text_size)
        }
    }
    /// A learned width's key: it follows the font size and the scale, so a change of either starts afresh.
    fn steady_key(&self, base: Id) -> Id {
        base.with((self.chrome.text_size.to_bits(), self.ppp.to_bits()))
    }
    pub(super) fn seg_width(&self, seg: &Seg) -> f32 {
        match seg {
            Seg::Text { width, .. } => *width,
            Seg::Bar { .. } => self.job_bar(),
            Seg::Light(_) | Seg::Recording { .. } => self.light_w(),
            Seg::Gap => self.gap(),
            Seg::Glyph(..) => self.icon(),
            Seg::Room(w) => *w,
        }
    }
    /// A cell's width, whole pixels.
    /// The room on each side of `cell`'s content.
    pub(super) fn cell_pad(&self, cell: &Cell) -> f32 {
        if cell.flush { 0.0 } else { self.pad() }
    }
    pub(super) fn cell_width(&self, cell: &Cell) -> f32 {
        self.ceil(
            2.0 * self.cell_pad(cell) + cell.segs.iter().map(|s| self.seg_width(s)).sum::<f32>(),
        )
    }
}

/// Everything the cells are made from this frame.
pub(super) struct Inputs<'a> {
    pub key: Id,
    pub left: &'a [Item],
    pub right: &'a [Item],
    pub readouts: Vec<&'a Item>,
    pub summary: &'a Summary,
    pub jobs: &'a [JobView],
}

fn text(ui: &Ui, m: &Metrics, s: &str, mono: bool, color: Color32) -> Seg {
    let galley = ui
        .painter()
        .layout_no_wrap(s.to_owned(), m.font(mono), color);
    let width = galley.size().x;
    Seg::Text {
        galley,
        width,
        right: false,
    }
}

/// A text whose width only grows (a connection's words, a recording's size), so a changing value does not
/// shove its neighbours.
fn steady(ui: &Ui, m: &Metrics, key: Id, s: &str, mono: bool, color: Color32) -> Seg {
    let galley = ui
        .painter()
        .layout_no_wrap(s.to_owned(), m.font(mono), color);
    let width = steady_of(ui, m.steady_key(key), galley.size().x);
    Seg::Text {
        galley,
        width,
        right: false,
    }
}

/// A mono value in a cell `chars` wide, right-aligned: its width does not depend on the value.
fn fixed(ui: &Ui, m: &Metrics, key: Id, value: &str, chars: usize, color: Color32) -> Seg {
    let one = ui
        .painter()
        .layout_no_wrap("0".to_owned(), m.font(true), color)
        .size()
        .x;
    let galley = ui
        .painter()
        .layout_no_wrap(value.to_owned(), m.font(true), color);
    let width = steady_of(
        ui,
        m.steady_key(key),
        (one * chars as f32).max(galley.size().x),
    );
    Seg::Text {
        galley,
        width,
        right: true,
    }
}

fn cell(id: &str, label: String, tooltip: String, segs: Vec<Seg>, popover: Popover) -> Cell {
    Cell {
        id: id.to_owned(),
        line: (label.clone(), String::new()),
        label,
        tooltip,
        segs,
        popover,
        readout: false,
        disabled: None,
        flush: false,
        least: None,
    }
}

/// A button or a choice, on either side; `None` for every other kind.
fn control(ui: &Ui, m: &Metrics, key: Id, it: &Item) -> Option<Cell> {
    let c = &m.tokens.colors;
    let ink = if it.disabled.is_some() {
        c.text_muted
    } else {
        c.text
    };
    let tooltip = match &it.disabled {
        Some(why) => format!("{}\nUnavailable: {why}", it.tooltip),
        None => it.tooltip.clone(),
    };
    let mut cl = match &it.kind {
        ItemKind::Button { label, on } => cell(
            &it.id,
            label.clone(),
            tooltip,
            vec![text(ui, m, label, false, ink)],
            Popover::Button { on: *on },
        ),
        ItemKind::Popover(label) => cell(
            &it.id,
            label.clone(),
            tooltip,
            vec![
                steady(ui, m, key.with("popover"), label, false, ink),
                Seg::Gap,
                Seg::Glyph(Glyph::Chevron, c.text_muted),
            ],
            Popover::Custom,
        ),
        ItemKind::Choice {
            label,
            options,
            selected,
        } => {
            let value = options.get(*selected).cloned().unwrap_or_default();
            let widest = options
                .iter()
                .map(|o| {
                    ui.painter()
                        .layout_no_wrap(o.clone(), m.font(false), ink)
                        .size()
                        .x
                })
                .fold(0.0, f32::max);
            let galley = ui
                .painter()
                .layout_no_wrap(value.clone(), m.font(false), ink);
            let mut segs = Vec::new();
            if !label.is_empty() {
                segs.push(text(ui, m, label, false, c.text_muted));
                segs.push(Seg::Gap);
            }
            segs.push(Seg::Text {
                width: steady_of(ui, m.steady_key(key.with("choice")), widest),
                galley,
                right: false,
            });
            segs.push(Seg::Gap);
            segs.push(Seg::Glyph(Glyph::Chevron, c.text_muted));
            let mut cl = cell(
                &it.id,
                format!("{label} {value}").trim().to_owned(),
                tooltip,
                segs,
                Popover::Choice {
                    options: options.clone(),
                    selected: *selected,
                },
            );
            cl.line = (label.clone(), value);
            cl
        }
        ItemKind::Slot {
            name,
            width,
            flush,
            least,
        } => {
            let room = vec![Seg::Room(width.max(0.0))];
            let mut cl = cell(&it.id, name.clone(), tooltip, room, Popover::Slot);
            cl.flush = *flush;
            cl.least = *least;
            cl
        }
        _ => return None,
    };
    cl.disabled.clone_from(&it.disabled);
    Some(cl)
}

fn left_items(ui: &Ui, m: &Metrics, inp: &Inputs, ladder: Ladder) -> Vec<Cell> {
    let c = &m.tokens.colors;
    let mut out = Vec::new();
    for (i, it) in inp.left.iter().enumerate() {
        let key = inp.key.with(("left", i));
        let (segs, label) = match &it.kind {
            ItemKind::Link { tone, text: t } => (
                vec![
                    Seg::Light(*tone),
                    Seg::Gap,
                    steady(ui, m, key, t, false, c.text),
                ],
                t.clone(),
            ),
            ItemKind::Recording {
                elapsed,
                size,
                paused,
            } => {
                let word = if *paused { "Paused" } else { "Recording" };
                let mut segs = vec![
                    Seg::Recording { paused: *paused },
                    Seg::Gap,
                    text(ui, m, word, false, c.text),
                    Seg::Gap,
                    steady(ui, m, key.with("elapsed"), elapsed, true, c.text),
                ];
                if ladder.recording_size {
                    segs.push(Seg::Gap);
                    segs.push(steady(ui, m, key.with("size"), size, true, c.text_muted));
                }
                (segs, format!("{word} {elapsed} {size}"))
            }
            ItemKind::Text(t) => (vec![text(ui, m, t, false, c.text)], t.clone()),
            ItemKind::Button { .. }
            | ItemKind::Choice { .. }
            | ItemKind::Popover(_)
            | ItemKind::Slot { .. } => {
                out.extend(control(ui, m, key, it));
                continue;
            }
            ItemKind::Readout { .. } => continue,
        };
        out.push(cell(&it.id, label, it.tooltip.clone(), segs, Popover::None));
    }
    out
}

fn messages_cell(ui: &Ui, m: &Metrics, inp: &Inputs, ladder: Ladder) -> Cell {
    let c = &m.tokens.colors;
    let Summary {
        errors,
        warnings,
        newest,
    } = inp.summary;
    let tint = |n: usize, tone: Tone| {
        if n > 0 {
            tone.color(&m.tokens)
        } else {
            c.text_muted
        }
    };
    let count = |n: usize, k: &str, tone: Tone| {
        fixed(
            ui,
            m,
            inp.key.with(k),
            &n.to_string(),
            m.style.count_chars,
            tint(n, tone),
        )
    };
    let mut segs = vec![
        Seg::Glyph(Glyph::Error, tint(*errors, Tone::Crit)),
        count(*errors, "errors", Tone::Crit),
        Seg::Gap,
        Seg::Glyph(Glyph::Warn, tint(*warnings, Tone::Warn)),
        count(*warnings, "warnings", Tone::Warn),
    ];
    if let (true, Some(n)) = (ladder.message_text, newest) {
        let color = if n.tone == Tone::Neutral {
            c.text_muted
        } else {
            n.tone.ink(&m.tokens)
        };
        segs.push(Seg::Gap);
        let font = m.font(false);
        let max = m.chrome.toast_width;
        let galley = fit_text(ui, &n.text, font, color, max, m.style.message_chars_max);
        let width = galley.size().x;
        segs.push(Seg::Text {
            galley,
            width,
            right: false,
        });
    }
    let label = format!(
        "Messages: {errors} errors, {warnings} warnings{}",
        newest
            .as_ref()
            .map(|n| format!(", {}", n.text))
            .unwrap_or_default()
    );
    let tip = format!(
        "{errors} errors, {warnings} warnings not seen yet. Click for the session's messages."
    );
    cell("messages", label, tip, segs, Popover::Messages)
}

/// The mean progress of the jobs that know theirs.
pub(super) fn mean_progress(jobs: &[JobView]) -> Option<f32> {
    let known: Vec<f32> = jobs.iter().filter_map(|j| j.fraction).collect();
    (!known.is_empty()).then(|| known.iter().sum::<f32>() / known.len() as f32)
}

/// What the strip's hover says: each running job by name, its percent where known and time left where that can
/// be estimated; in vernier mode, one more line saying the bar's context menu switches it.
pub(super) fn strip_tooltip(jobs: &[JobView], mode: ProgressStrip) -> String {
    let mut lines: Vec<String> = jobs
        .iter()
        .map(|j| match j.fraction {
            Some(f) => {
                let pct = (f * 100.0).round() as u32;
                match j.eta() {
                    Some(eta) => format!("{}: {pct} % · {eta}", j.name),
                    None => format!("{}: {pct} %", j.name),
                }
            }
            None => format!("{}: progress unknown", j.name),
        })
        .collect();
    if mode == ProgressStrip::Vernier {
        lines.push("Vernier: right-click the bar to switch it.".to_owned());
    }
    lines.join("\n")
}

fn jobs_cell(ui: &Ui, m: &Metrics, inp: &Inputs, ladder: Ladder) -> Option<Cell> {
    let jobs = inp.jobs;
    if jobs.is_empty() {
        return None;
    }
    let c = &m.tokens.colors;
    let mean = mean_progress(jobs);
    let name = if jobs.len() == 1 {
        jobs[0].name.clone()
    } else {
        format!("{} jobs", jobs.len())
    };
    let mut segs = Vec::new();
    if ladder.job_label || jobs.len() > 1 {
        segs.push(steady(
            ui,
            m,
            inp.key.with("job-name"),
            &name,
            false,
            c.text,
        ));
        segs.push(Seg::Gap);
    }
    segs.push(Seg::Bar { fraction: mean });
    if let Some(f) = mean {
        segs.push(Seg::Gap);
        let pct = format!("{} %", (f * 100.0).round() as u32);
        segs.push(fixed(
            ui,
            m,
            inp.key.with("job-pct"),
            &pct,
            m.style.percent_chars,
            c.text_muted,
        ));
    }
    let tip = if jobs.len() == 1 {
        if jobs[0].no_cancel.is_some() {
            format!("{name}: click for time left")
        } else {
            format!("{name}: click for time left and cancel")
        }
    } else {
        "Running jobs: click for each one's progress and time left".to_owned()
    };
    Some(cell("jobs", name, tip, segs, Popover::Jobs))
}

fn right_cells(ui: &Ui, m: &Metrics, inp: &Inputs) -> Vec<Cell> {
    let c = &m.tokens.colors;
    let mut out = Vec::new();
    for it in inp.right {
        let (segs, label, readout) = match &it.kind {
            ItemKind::Readout {
                label,
                value,
                chars,
                tone,
            } => {
                if !inp.readouts.iter().any(|k| std::ptr::eq(*k, it)) {
                    continue;
                }
                let color = tone.map_or(c.text, |t| t.ink(&m.tokens));
                let mut segs = Vec::new();
                if !label.is_empty() {
                    segs.push(text(ui, m, label, false, c.text_muted));
                    segs.push(Seg::Gap);
                }
                segs.push(fixed(
                    ui,
                    m,
                    inp.key.with(("readout", &it.id)),
                    value,
                    *chars,
                    color,
                ));
                (segs, format!("{label} {value}").trim().to_owned(), true)
            }
            ItemKind::Text(t) => (vec![text(ui, m, t, false, c.text)], t.clone(), false),
            ItemKind::Link { tone, text: t } => (
                vec![Seg::Light(*tone), Seg::Gap, text(ui, m, t, false, c.text)],
                t.clone(),
                false,
            ),
            ItemKind::Button { .. }
            | ItemKind::Choice { .. }
            | ItemKind::Popover(_)
            | ItemKind::Slot { .. } => {
                out.extend(control(ui, m, inp.key.with(("right", &it.id)), it));
                continue;
            }
            ItemKind::Recording { .. } => continue,
        };
        let mut cl = cell(&it.id, label, it.tooltip.clone(), segs, Popover::None);
        if let ItemKind::Readout { label, value, .. } = &it.kind {
            cl.line = (label.clone(), value.clone());
        }
        cl.readout = readout;
        out.push(cl);
    }
    out
}

/// Fold the first `n` units into one item: the right items from the left, then the left items from the last.
/// Every item but a pinned slot can fold, so the last step leaves those and the fold item; it keeps what each item can do.
fn fold(ui: &Ui, m: &Metrics, n: usize, left: &mut Vec<Cell>, right: &mut Vec<Cell>) {
    if n == 0 {
        return;
    }
    let c = &m.tokens.colors;
    let row = |c: Cell| FoldRow {
        id: c.id,
        label: c.line.0,
        value: c.line.1,
        content: c.popover,
        disabled: c.disabled,
    };
    let can_fold = |c: &Cell| c.least.is_none();
    let on_right = right.iter().filter(|c| can_fold(c)).count();
    let take = n.min(on_right);
    let mut to_go = take;
    let mut goes = |c: &mut Cell| {
        let does = to_go > 0 && can_fold(c);
        to_go -= usize::from(does);
        does
    };
    let mut rows: Vec<FoldRow> = right.extract_if(.., &mut goes).map(row).collect();
    let on_left = left.iter().filter(|c| can_fold(c)).count();
    let mut to_stay = on_left.saturating_sub(n - take);
    let from_left = left.extract_if(.., |c| {
        if !can_fold(c) {
            return false;
        }
        let stays = to_stay > 0;
        to_stay -= usize::from(stays);
        !stays
    });
    rows.extend(from_left.map(row));
    let count = rows.len();
    let mut fold = cell(
        "fold",
        format!("{count} more items"),
        format!("{count} items folded away for room: click to list them"),
        vec![
            Seg::Glyph(Glyph::Chevron, c.text_muted),
            Seg::Gap,
            text(ui, m, &count.to_string(), true, c.text_muted),
        ],
        Popover::Fold(rows),
    );
    fold.line = (String::new(), String::new());
    right.insert(0, fold);
}

/// Narrows the pinned slots by `over` points in all, none under its least width.
pub(super) fn narrow<'c>(cells: impl Iterator<Item = &'c mut Cell>, mut over: f32) {
    for cell in cells {
        let Some(least) = cell.least else { continue };
        for seg in &mut cell.segs {
            if let Seg::Room(width) = seg {
                let by = over.min(*width - least).max(0.0);
                *width -= by;
                over -= by;
            }
        }
    }
}

/// The cells at one step of the ladder: `(left, right)`, plus how many of them can fold.
pub(super) fn build(
    ui: &Ui,
    m: &Metrics,
    inp: &Inputs,
    ladder: Ladder,
) -> (Vec<Cell>, Vec<Cell>, usize) {
    let mut left = left_items(ui, m, inp, ladder);
    left.push(messages_cell(ui, m, inp, ladder));
    left.extend(jobs_cell(ui, m, inp, ladder));
    let mut right = right_cells(ui, m, inp);
    let units = left
        .iter()
        .chain(&right)
        .filter(|c| c.least.is_none())
        .count();
    fold(ui, m, ladder.folded, &mut left, &mut right);
    (left, right, units)
}
