//! [`TagField`] (THM-31): a set of short words as removable chips in a field that grows a row as they wrap.

use std::fmt;

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Color32, CornerRadius, Event, Id, Key, Label, Margin, Modifiers, Popup, Rect, Response,
    RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Theme, Ui, Vec2, Widget,
    WidgetInfo, WidgetText, pos2, vec2,
};

use super::{caption_font, input_fill, theme_of};
use crate::Tokens;

/// Most tags one field holds; [`TagField::max_tags`] may lower it.
pub const TAGS_MAX: usize = 256;
/// Longest tag in chars; [`TagField::max_chars`] may lower it.
pub const TAG_CHARS_MAX: usize = 64;
/// Longest text the editor takes: a paste of a whole field with its separators.
const INPUT_CHARS_MAX: usize = TAGS_MAX * (TAG_CHARS_MAX + 2);
/// Most suggestions looked at; the rest of a longer list is ignored.
const SUGGESTIONS_MAX: usize = 4096;

/// The field's height with one row of chips.
const FIELD_HEIGHT_MIN: f32 = 24.0;
/// A chip's height; a new row adds this plus the gap.
const CHIP_HEIGHT: f32 = 18.0;
/// Room between a chip's edge and its text or cross.
const CHIP_PAD: f32 = 6.0;
/// The cross's glyph box.
const CROSS_GLYPH: f32 = 8.0;
/// The cross's hit area, a square.
const CROSS_HIT: f32 = 14.0;
/// How far a chip's fill leans from the field toward its colour.
const CHIP_TINT: f32 = 0.14;
/// The opacity of a chip's edge in its colour.
const CHIP_EDGE: f32 = 0.55;
/// Narrowest the editor gets after the last chip before it wraps to a row of its own.
const EDITOR_WIDTH_MIN: f32 = 64.0;
/// Tallest the suggestion list gets before it scrolls.
const SUGGESTIONS_HEIGHT_MAX: f32 = 160.0;

/// The caller's check of a new tag: `Err` holds the reason the field shows.
type Check<'a> = dyn Fn(&str) -> Result<(), String> + 'a;
/// The caller's colour of a tag: an index into `Palette::cat`.
type Category<'a> = dyn Fn(&str) -> Option<usize> + 'a;

/// Why a tag was not added; its `Display` is the line the field shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The field has a tag that differs only in case.
    Duplicate(String),
    /// Longer than the field's limit.
    TooLong {
        /// The tag's length.
        chars: usize,
        /// The limit.
        max: usize,
    },
    /// The field holds its most tags already.
    TooMany(usize),
    /// The caller's [`TagField::validate`] said no, with this reason.
    Invalid(String),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Duplicate(there) => write!(f, "already there as \"{there}\""),
            Self::TooLong { chars, max } => write!(f, "{chars} chars, {max} at most"),
            Self::TooMany(max) => write!(f, "the field holds {max} tags at most"),
            Self::Invalid(why) => f.write_str(why),
        }
    }
}

/// The limits a new tag meets.
struct Rules<'r> {
    tags_max: usize,
    chars_max: usize,
    validate: Option<&'r Check<'r>>,
}

/// What [`Rules::add_text`] did with a text.
#[derive(Debug, Default, PartialEq)]
struct Settled {
    added: usize,
    /// What stays in the editor: the refused pieces, then the unfinished last piece.
    text: String,
    /// Each refused piece with why, in order.
    refused: Vec<(String, Refused)>,
}

impl Rules<'_> {
    /// Whether `tag` (trimmed, not empty) may join `tags`.
    fn check(&self, tags: &[String], tag: &str) -> Result<(), Refused> {
        let lower = tag.to_lowercase();
        if let Some(there) = tags.iter().find(|t| t.to_lowercase() == lower) {
            return Err(Refused::Duplicate(there.clone()));
        }
        let chars = tag.chars().count();
        if chars > self.chars_max {
            return Err(Refused::TooLong {
                chars,
                max: self.chars_max,
            });
        }
        if tags.len() >= self.tags_max {
            return Err(Refused::TooMany(self.tags_max));
        }
        match self.validate {
            Some(validate) => validate(tag).map_err(Refused::Invalid),
            None => Ok(()),
        }
    }

    /// Adds the pieces of `text` between commas and newlines, trimmed, empty ones dropped. The last piece is
    /// added only when `finished` (Enter, a paste); otherwise it stays typed.
    fn add_text(&self, tags: &mut Vec<String>, text: &str, finished: bool) -> Settled {
        let mut pieces: Vec<&str> = text.split([',', '\n', '\r']).collect();
        let last = if finished { None } else { pieces.pop() };
        let mut settled = Settled::default();
        let mut kept: Vec<&str> = Vec::new();
        for piece in pieces.into_iter().map(str::trim).filter(|p| !p.is_empty()) {
            match self.check(tags, piece) {
                Ok(()) => {
                    tags.push(piece.to_owned());
                    settled.added += 1;
                }
                Err(why) => {
                    kept.push(piece);
                    settled.refused.push((piece.to_owned(), why));
                }
            }
        }
        if let Some(last) = last {
            kept.push(last.trim_start());
        }
        settled.text = kept.join(", ");
        settled
    }
}

/// The line under the field for a refusal.
fn refusal_line(refused: &[(String, Refused)]) -> String {
    match refused {
        [(tag, why)] => format!("\"{tag}\" not added: {why}"),
        many => {
            let each: Vec<String> = many
                .iter()
                .map(|(tag, why)| format!("\"{tag}\" {why}"))
                .collect();
            format!("{} not added: {}", many.len(), each.join("; "))
        }
    }
}

/// Where each chip and the editor sit, as offsets from the field's inner top left.
#[derive(Debug, PartialEq)]
struct Placement {
    chips: Vec<Rect>,
    editor: Rect,
    rows: usize,
}

/// Places chips of `widths` left to right, a new row when one does not fit in `inner_width`; the editor takes
/// the rest of the last row, or a row of its own when less than `editor_min` is left.
fn place(widths: &[f32], inner_width: f32, gap: f32, editor_min: f32) -> Placement {
    let row_step = CHIP_HEIGHT + gap;
    let (mut x, mut row) = (0.0_f32, 0_usize);
    let mut chips = Vec::with_capacity(widths.len());
    for &w in widths {
        let w = w.min(inner_width);
        if x > 0.0 && x + w > inner_width {
            row += 1;
            x = 0.0;
        }
        chips.push(Rect::from_min_size(
            pos2(x, row as f32 * row_step),
            vec2(w, CHIP_HEIGHT),
        ));
        x += w + gap;
    }
    if x > 0.0 && x + editor_min > inner_width {
        row += 1;
        x = 0.0;
    }
    let editor = Rect::from_min_max(
        pos2(x, row as f32 * row_step),
        pos2(inner_width.max(x), row as f32 * row_step + CHIP_HEIGHT),
    );
    Placement {
        chips,
        editor,
        rows: row + 1,
    }
}

/// Suggestions that match `query` and are not tags yet, best first: the index into `suggestions` and the
/// matched chars to mark.
fn matching(suggestions: &[&str], tags: &[String], query: &str) -> Vec<(usize, Vec<usize>)> {
    let mut found: Vec<(i32, usize, Vec<usize>)> = suggestions
        .iter()
        .take(SUGGESTIONS_MAX)
        .enumerate()
        .filter(|(_, s)| !tags.iter().any(|t| t.to_lowercase() == s.to_lowercase()))
        .filter_map(|(i, s)| ve_basics::actions::match_query(s, query).map(|(sc, h)| (sc, i, h)))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().map(|(_, i, h)| (i, h)).collect()
}

/// The field's editing state, kept in egui memory by the field's id (transient).
#[derive(Clone, Debug, Default)]
struct EditState {
    text: String,
    /// The last chip is marked: the next Backspace on the empty editor removes it.
    armed: bool,
    /// The refusal shown while the editor still holds `text` (the editor's text then), and its line.
    refusal: Option<(String, String)>,
    /// The picked suggestion, an index into the current matches.
    pick: Option<usize>,
    /// The suggestions were closed with Esc for this text.
    dismissed: Option<String>,
}

/// Keys read before the editor sees them.
#[derive(Default)]
struct Keys {
    enter: bool,
    up: bool,
    down: bool,
    escape: bool,
    backspace: bool,
    /// Text pasted with a separator in it: taken from the editor and split whole.
    paste: Option<String>,
}

fn read_keys(ui: &mut Ui, empty: bool) -> Keys {
    ui.input_mut(|i| {
        let mut paste = None;
        i.events.retain(|e| match e {
            Event::Paste(p) if paste.is_none() && p.contains([',', '\n', '\r']) => {
                paste = Some(p.clone());
                false
            }
            _ => true,
        });
        Keys {
            enter: i.consume_key(Modifiers::NONE, Key::Enter),
            up: i.consume_key(Modifiers::NONE, Key::ArrowUp),
            down: i.consume_key(Modifiers::NONE, Key::ArrowDown),
            escape: i.key_pressed(Key::Escape),
            backspace: empty && i.consume_key(Modifiers::NONE, Key::Backspace),
            paste,
        }
    })
}

/// Tags as removable chips in a field, an editor after the last chip; the field grows a row as the chips
/// wrap, so every tag stays in sight.
///
/// - Enter or a comma adds the typed text; a paste of `a, b, c` (or lines) adds each piece.
/// - × on a chip removes it. Backspace on the empty editor marks the last chip, a second one removes it, so one
///   key never loses a tag unseen; Esc or typing keeps it.
/// - A refused tag (a duplicate in any case, too long, too many, the caller's [`TagField::validate`]) stays
///   in the editor and the line under the field says why, for as long as the editor holds it.
/// - Optional [`TagField::suggestions`] in a list under the field, matched as the command palette matches
///   (ve_basics `match_query`); arrows pick, Enter or a click adds.
/// - Neutral chips; [`TagField::category`] gives a tag a categorical colour.
///
/// The response is the field's, changed when a tag was added or removed.
///
/// ```ignore
/// ui.add(TagField::new("tracks", &mut tracks).hint("add a track").suggestions(["dev", "gui", "dash"]));
/// ```
pub struct TagField<'a> {
    id: Id,
    tags: &'a mut Vec<String>,
    hint: Option<String>,
    tooltip: Option<WidgetText>,
    disabled_because: Option<String>,
    suggestions: Vec<&'a str>,
    validate: Option<Box<Check<'a>>>,
    category: Option<Box<Category<'a>>>,
    tags_max: usize,
    chars_max: usize,
}

impl<'a> TagField<'a> {
    /// A field over `tags`, keyed by `id_salt` (its typed text, its marked chip).
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, tags: &'a mut Vec<String>) -> Self {
        Self {
            id: Id::unique(("ve_theme::TagField", id_salt)),
            tags,
            hint: None,
            tooltip: None,
            disabled_because: None,
            suggestions: Vec::new(),
            validate: None,
            category: None,
            tags_max: TAGS_MAX,
            chars_max: TAG_CHARS_MAX,
        }
    }

    /// The editor's placeholder after the chips while nothing is typed, such as "add a label"; "Add a tag"
    /// without one.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// What the tags mean, on hover over the field.
    pub fn tooltip(mut self, tooltip: impl Into<WidgetText>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Off when `why` is `Some`: the chips stay, nothing adds or removes, and the line under the field says why.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }

    /// Words to offer while typing; those already tags are left out.
    pub fn suggestions(mut self, suggestions: impl IntoIterator<Item = &'a str>) -> Self {
        self.suggestions = suggestions.into_iter().take(SUGGESTIONS_MAX).collect();
        self
    }

    /// The caller's check of a new tag (trimmed); `Err` holds the reason the field shows.
    pub fn validate(mut self, validate: impl Fn(&str) -> Result<(), String> + 'a) -> Self {
        self.validate = Some(Box::new(validate));
        self
    }

    /// A tag's colour: an index into `Palette::cat` (taken modulo its length), `None` for neutral.
    pub fn category(mut self, category: impl Fn(&str) -> Option<usize> + 'a) -> Self {
        self.category = Some(Box::new(category));
        self
    }

    /// Hold at most `max` tags.
    ///
    /// # Panics
    ///
    /// When `max` is 0 or above [`TAGS_MAX`].
    pub fn max_tags(mut self, max: usize) -> Self {
        assert!(max > 0, "a tag field holds at least one tag");
        assert!(max <= TAGS_MAX, "a tag field holds {TAGS_MAX} tags at most");
        self.tags_max = max;
        self
    }

    /// Take tags of at most `max` chars.
    ///
    /// # Panics
    ///
    /// When `max` is 0 or above [`TAG_CHARS_MAX`].
    pub fn max_chars(mut self, max: usize) -> Self {
        assert!(max > 0, "a tag has at least one char");
        assert!(
            max <= TAG_CHARS_MAX,
            "a tag has {TAG_CHARS_MAX} chars at most"
        );
        self.chars_max = max;
        self
    }
}

/// One frame's look of the field: tokens, theme and whether it takes input.
struct Look {
    t: std::sync::Arc<Tokens>,
    theme: Theme,
    enabled: bool,
}

impl Look {
    /// A chip's fill, edge and text: tinted with its category's colour, neutral without one; the chip
    /// Backspace marked takes the selection.
    fn chip_colors(&self, cat: Option<Color32>, armed: bool) -> (Color32, Color32, Color32) {
        let t = &self.t;
        let field = input_fill(t, self.theme);
        let (fill, edge, hue) = if armed {
            (t.colors.selection, t.colors.primary, t.colors.text)
        } else {
            let hue = cat.unwrap_or(t.colors.text);
            (
                field.lerp_to_gamma(hue, CHIP_TINT),
                hue.gamma_multiply(CHIP_EDGE),
                hue,
            )
        };
        let ink = if self.enabled {
            t.legible(hue, fill)
        } else {
            t.colors.text_muted.gamma_multiply(0.7)
        };
        (fill, edge, ink)
    }
}

impl TagField<'_> {
    /// The field's limits and the tags they guard, borrowed apart so the tags can grow.
    fn parts(&mut self) -> (Rules<'_>, &mut Vec<String>) {
        let rules = Rules {
            tags_max: self.tags_max,
            chars_max: self.chars_max,
            validate: self.validate.as_deref(),
        };
        (rules, self.tags)
    }

    /// Adds `text`, keeps what was refused in the editor with its line; true when a tag was added.
    fn settle(&mut self, state: &mut EditState, text: &str, finished: bool) -> bool {
        let (rules, tags) = self.parts();
        let settled = rules.add_text(tags, text, finished);
        state.text = settled.text;
        state.refusal = (!settled.refused.is_empty())
            .then(|| (state.text.clone(), refusal_line(&settled.refused)));
        state.pick = None;
        settled.added > 0
    }

    /// Adds one suggestion as it is written.
    fn add_suggestion(&mut self, state: &mut EditState, index: usize) -> bool {
        let Some(word) = self.suggestions.get(index).copied() else {
            return false;
        };
        let (rules, tags) = self.parts();
        match rules.check(tags, word) {
            Ok(()) => {
                tags.push(word.to_owned());
                state.text.clear();
                state.refusal = None;
                state.pick = None;
                true
            }
            Err(why) => {
                state.refusal = Some((state.text.clone(), refusal_line(&[(word.to_owned(), why)])));
                false
            }
        }
    }

    /// The keys of a focused field: Enter adds, arrows pick a suggestion, Backspace marks then removes.
    fn on_keys(&mut self, state: &mut EditState, keys: Keys, matches: usize) -> bool {
        let mut changed = false;
        if let Some(paste) = keys.paste {
            let text = format!("{}{paste}", state.text);
            changed |= self.settle(state, &text, true);
            state.armed = false;
        }
        if matches > 0 {
            if keys.down {
                state.pick = Some(state.pick.map_or(0, |p| (p + 1).min(matches - 1)));
            }
            if keys.up {
                state.pick = state.pick.and_then(|p| p.checked_sub(1));
            }
        }
        if keys.enter {
            let picked = state.pick.filter(|&p| p < matches);
            changed |= match picked {
                Some(p) => {
                    let index = matching(&self.suggestions, self.tags, &state.text)[p].0;
                    self.add_suggestion(state, index)
                }
                None => {
                    let text = std::mem::take(&mut state.text);
                    self.settle(state, &text, true)
                }
            };
        }
        if keys.escape {
            state.armed = false;
            state.dismissed = Some(state.text.clone());
        }
        if keys.backspace && !self.tags.is_empty() {
            if state.armed {
                self.tags.pop();
                state.armed = false;
                changed = true;
            } else {
                state.armed = true;
            }
        }
        changed
    }

    /// Paints one chip at `rect`; returns true when its × was clicked.
    fn chip(&self, ui: &mut Ui, look: &Look, index: usize, rect: Rect, armed: bool) -> bool {
        let t = &look.t;
        let tag = &self.tags[index];
        let cat = self
            .category
            .as_ref()
            .and_then(|f| f(tag))
            .map(|i| t.colors.cat[i % t.colors.cat.len()]);
        let (fill, stroke, ink) = look.chip_colors(cat, armed);
        let radius = CornerRadius::same((CHIP_HEIGHT * 0.5) as u8);
        ui.painter().rect(
            rect,
            radius,
            fill,
            Stroke::new(t.stroke.thin, stroke),
            StrokeKind::Inside,
        );

        let cross_center = pos2(
            rect.right() - CHIP_PAD + (CROSS_HIT - CROSS_GLYPH) * 0.5 - CROSS_HIT * 0.5,
            rect.center().y,
        );
        let text_room =
            (cross_center.x - CROSS_HIT * 0.5 - t.space.xs - rect.left() - CHIP_PAD).max(0.0);
        let galley = ui
            .painter()
            .layout_job(chip_job(tag, caption_font(t), ink, text_room));
        let cut = galley.elided;
        ui.painter().galley(
            pos2(
                rect.left() + CHIP_PAD,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            ink,
        );
        let body = ui.interact(rect, self.id.with(("chip", index)), Sense::hover());
        let tag_text = tag.clone();
        body.widget_info(|| WidgetInfo::labeled(Role::Label, look.enabled, &tag_text));
        if cut {
            body.on_hover_text(tag.clone());
        }

        let hit = Rect::from_center_size(cross_center, Vec2::splat(CROSS_HIT));
        let sense = if look.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let cross = ui.interact(hit, self.id.with(("remove", index)), sense);
        if cross.hovered() && look.enabled {
            ui.painter()
                .circle_filled(cross_center, CROSS_HIT * 0.5, ink.gamma_multiply(0.18));
        }
        let cross_ink = if cross.hovered() && look.enabled {
            ink
        } else {
            ink.gamma_multiply(0.7)
        };
        let arm = CROSS_GLYPH * 0.35;
        for (a, b) in [
            (vec2(-arm, -arm), vec2(arm, arm)),
            (vec2(-arm, arm), vec2(arm, -arm)),
        ] {
            ui.painter().line_segment(
                [cross_center + a, cross_center + b],
                Stroke::new(t.stroke.medium, cross_ink),
            );
        }
        let label = format!("Remove {tag}");
        cross.widget_info(|| WidgetInfo::labeled(Role::Button, look.enabled, &label));
        let clicked = cross.clicked() && look.enabled;
        match &self.disabled_because {
            Some(why) => {
                cross.on_hover_text(why.clone());
            }
            None => {
                cross.on_hover_text(format!("Remove \"{tag}\""));
            }
        }
        clicked
    }

    /// A chip's width for `tag`: padding, text, the cross.
    fn chip_width(ui: &Ui, t: &Tokens, tag: &str) -> f32 {
        let galley = ui
            .painter()
            .layout_no_wrap(tag.to_owned(), caption_font(t), t.colors.text);
        CHIP_PAD + galley.size().x + t.space.xs + CROSS_HIT + CHIP_PAD
            - (CROSS_HIT - CROSS_GLYPH) * 0.5
    }

    /// The list of matching suggestions under the field; returns the index into `suggestions` clicked.
    fn suggestion_list(
        &self,
        ui: &Ui,
        look: &Look,
        field: Rect,
        matches: &[(usize, Vec<usize>)],
        pick: Option<usize>,
    ) -> Option<usize> {
        let t = &look.t;
        let popup = Popup::new(
            self.id.with("suggest"),
            ui.ctx().clone(),
            field,
            ui.layer_id(),
        )
        .open(true)
        .gap(t.space.xs)
        .width(field.width());
        let shown = popup.show(|ui| {
            ui.set_min_width(field.width() - ui.spacing().menu_margin.sum().x);
            ScrollArea::vertical()
                .max_height(SUGGESTIONS_HEIGHT_MAX)
                .show(ui, |ui| {
                    let mut clicked = None;
                    for (n, (index, hits)) in matches.iter().enumerate() {
                        let job = marked_job(self.suggestions[*index], hits, t);
                        let r = ui.selectable_label(pick == Some(n), job);
                        if pick == Some(n) {
                            r.scroll_to_me(None);
                        }
                        if r.on_hover_text("Add this tag").clicked() {
                            clicked = Some(*index);
                        }
                    }
                    clicked
                })
                .inner
        });
        shown.and_then(|r| r.inner)
    }

    /// The line under the field: a refusal, the marked chip, why it is off, or how to use it.
    fn status_line(&self, ui: &mut Ui, look: &Look, state: &EditState) {
        let t = &look.t;
        let refusal = state
            .refusal
            .as_ref()
            .filter(|(text, _)| *text == state.text)
            .map(|(_, line)| line.clone());
        let (text, color) = if let Some(why) = &self.disabled_because {
            (why.clone(), t.colors.text_muted)
        } else if let Some(line) = refusal {
            (line, t.legible(t.colors.warn, ui.visuals().panel_fill))
        } else if state.armed {
            let last = self.tags.last().map_or("", String::as_str);
            (
                format!("Backspace again removes \"{last}\"; Esc keeps it"),
                t.colors.text_muted,
            )
        } else {
            let count = if self.tags_max < TAGS_MAX {
                format!("{} of {} · ", self.tags.len(), self.tags_max)
            } else {
                String::new()
            };
            (
                format!("{count}Enter or a comma adds a tag"),
                t.colors.text_muted,
            )
        };
        ui.add(Label::new(RichText::new(text).font(caption_font(t)).color(color)).truncate());
    }
}

/// A chip's text in one line, cut with an ellipsis past `width`.
fn chip_job(tag: &str, font: egui::FontId, color: Color32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::single_section(tag.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping::truncate_at_width(width);
    job
}

/// A suggestion with its matched chars in the accent colour.
fn marked_job(text: &str, hits: &[usize], t: &Tokens) -> LayoutJob {
    let font = t.type_scale.body.font_id();
    let mut job = LayoutJob::default();
    for (i, c) in text.chars().enumerate() {
        let color = if hits.binary_search(&i).is_ok() {
            t.colors.accent
        } else {
            t.colors.text
        };
        job.append(&c.to_string(), 0.0, TextFormat::simple(font.clone(), color));
    }
    job
}

impl Widget for TagField<'_> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let look = Look {
            t: Tokens::of_ui(ui),
            theme: theme_of(ui),
            enabled: ui.is_enabled() && self.disabled_because.is_none(),
        };
        let t = look.t.clone();
        let edit_id = self.id.with("edit");
        let mut state: EditState = ui.data_mut(|d| d.get_temp(self.id)).unwrap_or_default();
        let focused = look.enabled && ui.memory(|m| m.has_focus(edit_id));
        let mut changed = false;
        if focused {
            let matches = matching(&self.suggestions, self.tags, state.text.trim()).len();
            let keys = read_keys(ui, state.text.is_empty());
            changed |= self.on_keys(&mut state, keys, matches);
        } else {
            state.armed = false;
            state.pick = None;
        }

        let pad = (FIELD_HEIGHT_MIN - CHIP_HEIGHT) * 0.5;
        let width = ui.available_width();
        let inner_width = (width - 2.0 * pad).max(EDITOR_WIDTH_MIN);
        let widths: Vec<f32> = self
            .tags
            .iter()
            .map(|tag| Self::chip_width(ui, &t, tag))
            .collect();
        let placed = place(&widths, inner_width, t.space.s, EDITOR_WIDTH_MIN);
        let height =
            2.0 * pad + placed.rows as f32 * CHIP_HEIGHT + (placed.rows - 1) as f32 * t.space.s;
        let (rect, mut response) = ui.allocate_exact_size(
            vec2(width, height),
            if look.enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let stroke = if focused {
            t.colors.focus
        } else if response.hovered() && look.enabled {
            t.colors.line_strong
        } else {
            t.colors.line
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(t.radius.m),
            input_fill(&t, look.theme),
            Stroke::new(t.stroke.thin, stroke),
            StrokeKind::Inside,
        );
        let origin = rect.min.to_vec2() + Vec2::splat(pad);

        let mut remove = None;
        let last = self.tags.len().checked_sub(1);
        for (i, chip) in placed.chips.iter().enumerate() {
            if self.chip(
                ui,
                &look,
                i,
                chip.translate(origin),
                state.armed && Some(i) == last,
            ) {
                remove = Some(i);
            }
        }

        let before = state.text.clone();
        // after the last chip too: the field says what it takes; a field that is off takes nothing
        let hint = if look.enabled {
            self.hint.clone().unwrap_or_else(|| "Add a tag".to_owned())
        } else {
            String::new()
        };
        let editor = ui
            .put(
                placed.editor.translate(origin),
                TextEdit::singleline(&mut state.text)
                    .id(edit_id)
                    .hint_text(hint)
                    .frame(egui::Frame::NONE)
                    .margin(Margin::ZERO)
                    .char_limit(INPUT_CHARS_MAX)
                    .return_key(None)
                    .interactive(look.enabled)
                    .desired_width(placed.editor.width()),
            )
            .accessible_name(self.hint.as_deref().unwrap_or("Add a tag"));
        if editor.changed() {
            state.armed = false;
            state.pick = None;
            let text = state.text.clone();
            if text.contains([',', '\n', '\r']) {
                changed |= self.settle(&mut state, &text, false);
            }
        }
        if state.text != before {
            state.dismissed = None;
        }
        if response.clicked() {
            ui.memory_mut(|m| m.request_focus(edit_id));
        }
        if let Some(i) = remove {
            self.tags.remove(i);
            state.armed = false;
            changed = true;
        }

        let query = state.text.trim().to_owned();
        let open =
            focused && !query.is_empty() && state.dismissed.as_deref() != Some(state.text.as_str());
        let matches = if open {
            matching(&self.suggestions, self.tags, &query)
        } else {
            Vec::new()
        };
        if !matches.is_empty()
            && let Some(index) = self.suggestion_list(ui, &look, rect, &matches, state.pick)
        {
            changed |= self.add_suggestion(&mut state, index);
            ui.memory_mut(|m| m.request_focus(edit_id));
        }

        self.status_line(ui, &look, &state);
        ui.data_mut(|d| d.insert_temp(self.id, state));
        if changed {
            response.mark_changed();
        }
        let summary = format!("Tags: {}", self.tags.join(", "));
        response.widget_info(|| WidgetInfo::labeled(Role::Unknown, look.enabled, &summary));
        match (self.disabled_because, self.tooltip) {
            (Some(why), _) => response
                .on_disabled_hover_text(why.clone())
                .on_hover_text(why),
            (None, Some(tip)) => response.on_hover_text(tip),
            (None, None) => response,
        }
    }
}

/// The tags the gallery starts with.
pub(crate) fn gallery_tags() -> Vec<String> {
    ["dev", "gui", "firmware"].map(str::to_owned).to_vec()
}

/// The gallery's sub-pane: a tag field with suggestions and colours, and a disabled one.
pub(crate) fn gallery(ui: &mut Ui, tags: &mut Vec<String>) {
    const TRACKS: [&str; 8] = [
        "dev", "gui", "dash", "firmware", "hardware", "docs", "ops", "theme",
    ];
    super::SubPane::new("Tags")
        .summary(format!("{} tags", tags.len()))
        .tooltip("Tag field: a set of short words as removable chips")
        .show(ui, |ui| {
            super::PropertyRow::new("Tracks").show(ui, |ui| {
                ui.add(
                    TagField::new("gallery tracks", tags)
                        .hint("add a track")
                        .suggestions(TRACKS)
                        .max_tags(8)
                        .category(|tag| TRACKS.iter().position(|t| *t == tag).map(|i| i % 2 + 1))
                        .validate(|tag| match tag.contains(' ') {
                            true => Err("a track is one word".to_owned()),
                            false => Ok(()),
                        })
                        .tooltip("The tracks a task belongs to"),
                );
            });
            super::PropertyRow::new("Locked").show(ui, |ui| {
                let mut fixed = vec!["release".to_owned(), "0.46".to_owned()];
                ui.add(
                    TagField::new("gallery locked", &mut fixed)
                        .disabled_because(Some("not editable: the release is tagged")),
                );
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(tags_max: usize) -> Rules<'static> {
        Rules {
            tags_max,
            chars_max: 8,
            validate: None,
        }
    }

    #[test]
    fn a_comma_adds_the_finished_pieces_and_keeps_the_last_typed() {
        let mut tags = vec!["dev".to_owned()];
        let s = rules(TAGS_MAX).add_text(&mut tags, "gui, dash,wi", false);
        assert_eq!(tags, ["dev", "gui", "dash"]);
        assert_eq!(s.added, 2);
        assert_eq!(s.text, "wi");
        assert!(s.refused.is_empty());
    }

    #[test]
    fn a_finished_text_adds_every_piece_and_drops_empty_ones() {
        let mut tags = Vec::new();
        let s = rules(TAGS_MAX).add_text(&mut tags, " a ,, b\nc\r\n", true);
        assert_eq!(tags, ["a", "b", "c"]);
        assert_eq!(s.text, "");
    }

    #[test]
    fn refused_pieces_stay_typed_and_say_why() {
        let mut tags = vec!["Dev".to_owned()];
        let s = rules(3).add_text(&mut tags, "dev, toolongtag, ok, more", true);
        assert_eq!(tags, ["Dev", "ok", "more"]);
        assert_eq!(s.text, "dev, toolongtag");
        assert_eq!(
            s.refused,
            [
                ("dev".to_owned(), Refused::Duplicate("Dev".to_owned())),
                (
                    "toolongtag".to_owned(),
                    Refused::TooLong { chars: 10, max: 8 }
                ),
            ]
        );
        let s = rules(3).add_text(&mut tags, "x", true);
        assert_eq!(s.refused, [("x".to_owned(), Refused::TooMany(3))]);
        assert_eq!(
            refusal_line(&s.refused),
            "\"x\" not added: the field holds 3 tags at most"
        );
    }

    #[test]
    fn the_callers_check_refuses_with_its_reason() {
        let no_spaces = |tag: &str| {
            if tag.contains(' ') {
                Err("no spaces in a track".to_owned())
            } else {
                Ok(())
            }
        };
        let r = Rules {
            tags_max: TAGS_MAX,
            chars_max: TAG_CHARS_MAX,
            validate: Some(&no_spaces),
        };
        let mut tags = Vec::new();
        let s = r.add_text(&mut tags, "a b, c", true);
        assert_eq!(tags, ["c"]);
        assert_eq!(
            refusal_line(&s.refused),
            "\"a b\" not added: no spaces in a track"
        );
    }

    #[test]
    fn chips_wrap_and_the_editor_takes_the_rest_or_a_row() {
        let p = place(&[40.0, 40.0, 40.0], 100.0, 4.0, 30.0);
        assert_eq!(p.rows, 2);
        assert_eq!(p.chips[1].min, pos2(44.0, 0.0));
        assert_eq!(p.chips[2].min, pos2(0.0, 22.0), "a new row is 22 pt down");
        assert_eq!(p.editor.min, pos2(44.0, 22.0));
        assert_eq!(p.editor.max.x, 100.0);
        let p = place(&[80.0], 100.0, 4.0, 30.0);
        assert_eq!(p.rows, 2, "16 pt left after the chip: the editor wraps");
        assert_eq!(
            p.editor,
            Rect::from_min_max(pos2(0.0, 22.0), pos2(100.0, 40.0))
        );
        let p = place(&[500.0], 100.0, 4.0, 30.0);
        assert_eq!(p.chips[0].width(), 100.0, "a chip never outgrows the field");
        assert_eq!(place(&[], 100.0, 4.0, 30.0).rows, 1);
    }

    #[test]
    fn suggestions_skip_tags_and_come_best_first() {
        let words = ["firmware", "gui", "fw-tools", "dash"];
        let tags = vec!["GUI".to_owned()];
        let found: Vec<usize> = matching(&words, &tags, "fw")
            .into_iter()
            .map(|(i, _)| i)
            .collect();
        assert_eq!(found, [2, 0]);
        assert!(matching(&words, &tags, "gui").is_empty());
    }
}
