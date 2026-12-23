//! [`PathField`]: a path shown as clickable steps and edited as text (THM-32).
//!
//! One widget for every "where": a capture folder, a node path, a register in a tree, a settings page. Each
//! level is one click away as a step; a click past the steps, or F2, turns the field into a text box for paste
//! and typing. The field does no I/O: an existence check is the caller's `validate`, the file dialog the
//! caller's picker behind the browse button.

use std::ops::Range;
use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Color32, CornerRadius, Galley, Id, Key, Margin, Pos2, Rect, Response, Sense, Shape,
    Stroke, StrokeKind, TextEdit, Ui, UiBuilder, WidgetInfo, WidgetText, WidgetType, pos2, vec2,
};

use super::{caption_font, field_height, input_fill, theme_of};
use crate::{Tokens, Tone};

/// The longest text the edit box takes, in characters.
pub const PATH_CHARS_MAX: usize = 4096;

/// The text of the `…` step that holds the folded middle steps.
const FOLD_TEXT: &str = "…";

type Validate<'a> = Box<dyn Fn(&str) -> Result<(), String> + 'a>;

/// A path as clickable steps, edited as text.
///
/// - Every step but the last is a link: a click returns the path through that step in
///   [`PathFieldResponse::picked`]; what to do with it (go there, open it) is the caller's. The last step is
///   plain text.
/// - A click on the last step (the cursor goes to the char clicked), past the steps (the cursor at the end), or
///   F2 while the field has focus, edits the whole path as text: Enter applies it
///   through the caller's [`PathField::validate`], Esc keeps the old one. A refused path keeps the box open with
///   the reason in the line under the field, which is reserved whenever there is a `validate`, so nothing jumps.
/// - When the steps do not fit, the middle ones fold into a `…` step whose menu lists them all; the first step
///   and the last two stay.
/// - An optional label inside the field on the left ([`PathField::label`]) and a browse button on the right
///   ([`PathField::browse`]) that only reports its click: the app opens its own picker.
///
/// The separator is any char (`/`, `\`, `.`, `›`); blanks around a step are dropped, so `Display › Colours`
/// shows two steps. A path that starts with the separator gets a root step (`/`).
///
/// ```ignore
/// let r = PathField::new(&mut self.capture_dir)
///     .label("Folder")
///     .browse("Choose the capture folder…")
///     .validate(|p| if p.starts_with('/') { Ok(()) } else { Err("give an absolute path".to_owned()) })
///     .tooltip("Where new captures are written")
///     .show(ui);
/// if let Some(dir) = r.picked { self.capture_dir = dir; }
/// if r.browse { self.dialogs.pick_folder(); }
/// ```
pub struct PathField<'a> {
    path: &'a mut String,
    separator: char,
    label: Option<String>,
    browse: Option<String>,
    validate: Option<Validate<'a>>,
    placeholder: Option<String>,
    width: Option<f32>,
    tooltip: Option<WidgetText>,
    disabled_because: Option<String>,
    id_salt: Option<Id>,
}

/// What a [`PathField`] did this frame.
#[derive(Debug)]
#[must_use = "read `picked` and `browse`: the field only reports them"]
pub struct PathFieldResponse {
    /// The field; `changed()` when an edit was applied to the path.
    pub response: Response,
    /// The path through the step clicked, from a step or the `…` menu.
    pub picked: Option<String>,
    /// The browse button was clicked: open the picker.
    pub browse: bool,
}

/// The edit in progress, in egui memory under the field's id.
#[derive(Clone, Default)]
struct PathEdit {
    text: String,
    error: Option<String>,
    focused: bool,
    /// Where the click that opened the box put the cursor; `None`: at the end.
    cursor: Option<usize>,
}

/// The last step as drawn, in egui memory under the field's id, so a click on its text opens the edit box with
/// the cursor at the char clicked.
#[derive(Clone)]
struct LastStep {
    galley: Arc<Galley>,
    origin: Pos2,
    /// The path's char where the step starts.
    first_char: usize,
    /// The step's length in chars (its galley may be cut with `…`).
    chars: usize,
}

/// One step of a path: its text and the byte where it ends, so `&path[..end]` is the path through it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Step<'p> {
    pub(crate) name: &'p str,
    pub(crate) end: usize,
}

/// A step on screen, or the `…` that holds the folded ones (their indices).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Item {
    Step(usize),
    Fold(Range<usize>),
}

/// The steps of `path` split at `separator`: blanks around a step dropped, empty steps skipped, a leading
/// separator its own root step.
pub(crate) fn split_steps(path: &str, separator: char) -> Vec<Step<'_>> {
    let mut steps = Vec::new();
    let lead = path.len() - path.trim_start().len();
    if path[lead..].starts_with(separator) {
        let end = lead + separator.len_utf8();
        steps.push(Step {
            name: &path[lead..end],
            end,
        });
    }
    let mut offset = 0;
    for part in path.split(separator) {
        let name = part.trim();
        if !name.is_empty() {
            let start = offset + part.len() - part.trim_start().len();
            steps.push(Step {
                name,
                end: start + name.len(),
            });
        }
        offset += part.len() + separator.len_utf8();
    }
    steps
}

/// The steps to fold into `…` so the rest fits in `room`: `None` when all fit or there are three steps or
/// fewer. The first step and at least the last two stay; as many more from the end as fit.
pub(crate) fn fold_range(
    widths: &[f32],
    separator_w: f32,
    fold_w: f32,
    room: f32,
) -> Option<Range<usize>> {
    let n = widths.len();
    let all = widths.iter().sum::<f32>() + separator_w * n.saturating_sub(1) as f32;
    if all <= room || n <= 3 {
        return None;
    }
    let mut used = widths[0] + separator_w + fold_w;
    let mut kept_from = n;
    while kept_from > 2 {
        let w = separator_w + widths[kept_from - 1];
        if n - kept_from >= 2 && used + w > room {
            break;
        }
        used += w;
        kept_from -= 1;
    }
    Some(1..kept_from)
}

impl<'a> PathField<'a> {
    /// A field on `path`, separated by `/`.
    pub fn new(path: &'a mut String) -> Self {
        Self {
            path,
            separator: '/',
            label: None,
            browse: None,
            validate: None,
            placeholder: None,
            width: None,
            tooltip: None,
            disabled_because: None,
            id_salt: None,
        }
    }

    /// The char between steps: `/` (the default), `\`, `.`, `›`.
    pub fn separator(mut self, separator: char) -> Self {
        self.separator = separator;
        self
    }

    /// A short label inside the field on the left, before a divider (`Folder`, `Node`).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// A browse button at the right, with `tooltip` (`Choose the capture folder…`); its click comes back as
    /// [`PathFieldResponse::browse`].
    pub fn browse(mut self, tooltip: impl Into<String>) -> Self {
        self.browse = Some(tooltip.into());
        self
    }

    /// Check a typed path before it is applied: `Err(why)` keeps the edit open with `why` under the field.
    /// Runs on the UI thread, so no I/O in it; reserves the line under the field.
    pub fn validate(mut self, validate: impl Fn(&str) -> Result<(), String> + 'a) -> Self {
        self.validate = Some(Box::new(validate));
        self
    }

    /// The muted text shown when the path is empty (default: how to type one).
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// The width; default: the width on offer.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// What the path is, on hover (the full path and the keys are added).
    pub fn tooltip(mut self, tooltip: impl Into<WidgetText>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Off when `why` is `Some`: greyed, no steps to click, no editing, and `why` on hover.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }

    /// Key its edit state by this (two fields that would otherwise share an automatic id).
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = Some(Id::new(salt));
        self
    }

    /// Draw the field, and the reserved line under it when there is a `validate`.
    pub fn show(mut self, ui: &mut Ui) -> PathFieldResponse {
        let t = Tokens::of_ui(ui);
        let enabled = ui.is_enabled() && self.disabled_because.is_none();
        let h = field_height(ui, &t);
        let w = self
            .width
            .unwrap_or_else(|| ui.available_width())
            .max(h * 4.0);
        let (auto_id, rect) = ui.allocate_space(vec2(w, h));
        let id = self.id_salt.map_or(auto_id, |s| ui.id().with(s));
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut response = ui.interact(rect, id, sense);
        let edit_id = id.with("edit");
        if !enabled {
            ui.data_mut(|d| d.remove::<PathEdit>(edit_id));
        }
        let mut edit: Option<PathEdit> = ui.data(|d| d.get_temp(edit_id));
        if edit.is_none()
            && enabled
            && (response.clicked()
                || (response.has_focus() && ui.input(|i| i.key_pressed(Key::F2))))
        {
            // a click on the last step's text puts the cursor there, anywhere else at the end
            let cursor = response
                .interact_pointer_pos()
                .filter(|_| response.clicked())
                .zip(ui.data(|d| d.get_temp::<LastStep>(id.with("last"))))
                .and_then(|(pos, last)| {
                    let c = super::text_cursor::char_at(&last.galley, last.origin, pos)?;
                    Some(last.first_char + c.min(last.chars))
                });
            edit = Some(PathEdit {
                text: self.path.clone(),
                cursor,
                ..PathEdit::default()
            });
        }

        let parts = self.paint_frame(ui, &t, rect, &response, enabled, edit.as_ref());
        let mut out = PathFieldResponse {
            response: response.clone(),
            picked: None,
            browse: false,
        };
        if let Some(browse) = parts.browse {
            out.browse = self.browse_button(ui, &t, browse, id, enabled);
        }
        let editing = edit.is_some();
        match edit {
            Some(ed) => {
                if let Some(ed) = self.edit_box(ui, &t, parts.steps, edit_id, ed, &mut response) {
                    ui.data_mut(|d| d.insert_temp(edit_id, ed));
                } else {
                    ui.data_mut(|d| d.remove::<PathEdit>(edit_id));
                }
            }
            None => out.picked = self.steps(ui, &t, parts.steps, id, enabled),
        }
        if self.validate.is_some() {
            let error = ui
                .data(|d| d.get_temp::<PathEdit>(edit_id))
                .and_then(|e| e.error);
            hint_line(ui, &t, w, error.as_deref(), editing);
        }

        let path = self.path.clone();
        let label = self.label.clone().unwrap_or_else(|| "Path".to_owned());
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(WidgetType::Other, enabled, &label);
            info.current_text_value = Some(path.clone());
            info
        });
        out.response = match &self.disabled_because {
            Some(why) => response.on_hover_text(why.clone()),
            None => response.on_hover_text(self.field_tip()),
        };
        out
    }

    fn field_tip(&self) -> String {
        let mut tip = String::new();
        if let Some(tt) = &self.tooltip {
            tip.push_str(tt.text());
            tip.push('\n');
        }
        if !self.path.is_empty() {
            tip.push_str(self.path);
            tip.push('\n');
        }
        tip.push_str("Click a step to pick it; click past the steps or press F2 to type the path");
        tip
    }

    /// The box, the label and its divider; returns where the steps and the browse button go.
    fn paint_frame(
        &self,
        ui: &Ui,
        t: &Tokens,
        rect: Rect,
        response: &Response,
        enabled: bool,
        edit: Option<&PathEdit>,
    ) -> FrameParts {
        let painter = ui.painter_at(rect.expand(1.0));
        let stroke_color = if !enabled {
            t.colors.line
        } else if edit.is_some_and(|e| e.error.is_some()) {
            Tone::Warn.ink(t)
        } else if response.has_focus() || edit.is_some() {
            t.colors.focus
        } else if ui.rect_contains_pointer(rect) {
            // one hover for the whole field: its steps and the browse button sit on top of it
            t.colors.line_strong
        } else {
            t.colors.line
        };
        painter.rect(
            rect,
            CornerRadius::same(t.radius.m),
            input_fill(t, theme_of(ui)),
            Stroke::new(t.stroke.thin, stroke_color),
            StrokeKind::Inside,
        );
        let divider = |x: f32| {
            painter.vline(
                x,
                (rect.top() + t.space.s)..=(rect.bottom() - t.space.s),
                Stroke::new(t.stroke.thin, t.colors.line),
            );
        };
        let mut left = rect.left() + t.space.xs;
        if let Some(label) = &self.label {
            let g = painter.layout_no_wrap(label.clone(), caption_font(t), t.colors.text_muted);
            let x = rect.left() + t.space.m;
            painter.galley(
                pos2(x, rect.center().y - g.size().y * 0.5),
                g.clone(),
                t.colors.text_muted,
            );
            left = x + g.size().x + t.space.m;
            divider(left);
            left += t.stroke.thin + t.space.xs;
        }
        let mut right = rect.right() - t.space.xs;
        let browse = self.browse.as_ref().map(|_| {
            let side = rect.height();
            let b = Rect::from_min_size(pos2(rect.right() - side, rect.top()), vec2(side, side));
            divider(b.left());
            right = b.left() - t.space.xs;
            b
        });
        FrameParts {
            steps: Rect::from_x_y_ranges(left..=right.max(left), rect.y_range()),
            browse,
        }
    }

    /// The steps, separators and the `…` fold, with their links; returns the path through a clicked step.
    fn steps(&self, ui: &mut Ui, t: &Tokens, area: Rect, id: Id, enabled: bool) -> Option<String> {
        let path = self.path.as_str();
        let steps = split_steps(path, self.separator);
        let painter = ui.painter_at(area);
        let pad = t.space.s;
        if steps.is_empty() {
            let text = self
                .placeholder
                .as_deref()
                .unwrap_or("no path: click to type one");
            let g = step_galley(&painter, text, t, t.colors.text_muted, area.width() - pad);
            let y = area.center().y - g.size().y * 0.5;
            painter.galley(pos2(area.left() + pad, y), g, t.colors.text_muted);
            return None;
        }
        let sep_w = t.chrome.icon_small;
        let font = t.type_scale.body.font_id();
        let width_of = |text: &str| {
            let g = painter.layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER);
            g.size().x + 2.0 * pad
        };
        let widths: Vec<f32> = steps.iter().map(|s| width_of(s.name)).collect();
        let items: Vec<Item> = match fold_range(&widths, sep_w, width_of(FOLD_TEXT), area.width()) {
            Some(r) => std::iter::once(Item::Step(0))
                .chain(std::iter::once(Item::Fold(r.clone())))
                .chain((r.end..steps.len()).map(Item::Step))
                .collect(),
            None => (0..steps.len()).map(Item::Step).collect(),
        };
        let last = steps.len() - 1;
        let mut picked = None;
        let mut x = area.left();
        for (n, item) in items.into_iter().enumerate() {
            if n > 0 {
                let c = pos2(x + sep_w * 0.5, area.center().y);
                separator_chevron(&painter, c, sep_w, t.colors.text_muted);
                x += sep_w;
            }
            let (text, w, key) = match &item {
                Item::Step(i) => (steps[*i].name, widths[*i], id.with(("step", *i))),
                Item::Fold(_) => (FOLD_TEXT, width_of(FOLD_TEXT), id.with("fold")),
            };
            let room = (area.right() - x).max(0.0);
            let cell = Rect::from_min_size(pos2(x, area.top()), vec2(w.min(room), area.height()));
            x += w;
            let link = item != Item::Step(last);
            let look = match (enabled, link) {
                (false, _) => StepLook::Off,
                (true, true) => StepLook::Link,
                (true, false) => StepLook::Current,
            };
            let (r, galley, origin) = step_cell(ui, t, &painter, cell, key, text, look);
            if item == Item::Step(last) {
                let start = steps[last].end - steps[last].name.len();
                let step = LastStep {
                    galley,
                    origin,
                    first_char: path[..start].chars().count(),
                    chars: steps[last].name.chars().count(),
                };
                ui.data_mut(|d| d.insert_temp(id.with("last"), step));
            }
            match item {
                Item::Step(i) => {
                    let typ = if link {
                        WidgetType::Link
                    } else {
                        WidgetType::Label
                    };
                    let prefix = &path[..steps[i].end];
                    r.widget_info(|| WidgetInfo::labeled(typ, enabled, steps[i].name));
                    // The last step is under the field's own tooltip, which names the whole path.
                    let r = if link { self.hover_tip(r, prefix) } else { r };
                    if r.clicked() {
                        picked = Some(prefix.to_owned());
                    }
                }
                Item::Fold(folded) => {
                    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, FOLD_TEXT));
                    picked = picked.or_else(|| self.fold_menu(r, path, &steps[folded]));
                }
            }
        }
        picked
    }

    /// The `…` step's tooltip and menu of the folded steps; returns the path through the one clicked.
    fn fold_menu(&self, r: Response, path: &str, folded: &[Step<'_>]) -> Option<String> {
        let names: Vec<&str> = folded.iter().map(|s| s.name).collect();
        let tip = format!(
            "{} steps folded: {}; click to list them",
            names.len(),
            names.join(", ")
        );
        let r = self.hover_tip(r, &tip);
        let mut picked = None;
        egui::Popup::menu(&r).show(|ui| {
            for s in folded {
                let prefix = &path[..s.end];
                if ui.button(s.name).on_hover_text(prefix).clicked() {
                    picked = Some(prefix.to_owned());
                }
            }
        });
        picked
    }

    /// `tip` on hover while enabled; disabled, the field under it shows the reason (one tooltip, not two).
    fn hover_tip(&self, r: Response, tip: &str) -> Response {
        if self.disabled_because.is_some() {
            r
        } else {
            r.on_hover_text(tip.to_owned())
        }
    }

    /// The text box over the steps; `None` once the edit is applied or cancelled.
    fn edit_box(
        &mut self,
        ui: &mut Ui,
        t: &Tokens,
        area: Rect,
        edit_id: Id,
        mut ed: PathEdit,
        response: &mut Response,
    ) -> Option<PathEdit> {
        let inner = area.shrink2(vec2(t.space.s, 0.0));
        let box_ = TextEdit::singleline(&mut ed.text)
            .id(edit_id.with("text"))
            .frame(egui::Frame::NONE)
            .font(t.type_scale.body.font_id())
            .text_color(t.colors.text)
            .char_limit(PATH_CHARS_MAX)
            .desired_width(inner.width())
            .margin(Margin::ZERO);
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::left_to_right(Align::Center)),
        );
        let r = child.add(box_);
        if r.changed() {
            ed.error = None;
        }
        if !ed.focused {
            r.request_focus();
            ed.focused = true;
            let chars = ed.text.chars().count();
            super::text_cursor::start_cursor(ui, r.id, chars, Some(ed.cursor.unwrap_or(chars)));
        }
        if !r.lost_focus() {
            return Some(ed);
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            response.request_focus();
            return None;
        }
        let text = ed.text.trim().to_owned();
        let verdict = self.validate.as_ref().map_or(Ok(()), |v| v(&text));
        match verdict {
            Ok(()) => {
                if *self.path != text {
                    *self.path = text;
                    response.mark_changed();
                }
                response.request_focus();
                None
            }
            Err(why) => {
                ed.error = Some(why);
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    r.request_focus();
                }
                Some(ed)
            }
        }
    }

    /// The browse button: a folder drawn in a square cell; returns its click.
    fn browse_button(&self, ui: &mut Ui, t: &Tokens, cell: Rect, id: Id, enabled: bool) -> bool {
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let r = ui.interact(cell, id.with("browse"), sense);
        let painter = ui.painter_at(cell);
        let hot = enabled && r.hovered();
        if hot {
            painter.rect_filled(
                cell.shrink(t.space.xs),
                CornerRadius::same(t.radius.s),
                t.colors.focus.gamma_multiply(0.12),
            );
        }
        let ink = if hot {
            t.colors.text
        } else {
            t.colors.text_muted
        };
        folder_icon(
            &painter,
            cell.center(),
            t.chrome.icon,
            t.stroke.thin * 1.25,
            ink,
        );
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, "Browse…"));
        let tip = self.browse.clone().unwrap_or_default();
        crate::Tip::new("Browse…")
            .text(tip)
            .off_because(self.disabled_because.as_deref())
            .show(r)
            .clicked()
    }
}

/// Where the steps and the browse button go inside the box.
struct FrameParts {
    steps: Rect,
    browse: Option<Rect>,
}

/// The reserved line under the field: the refusal in the warning tone, the keys while editing, else blank.
fn hint_line(ui: &mut Ui, t: &Tokens, w: f32, error: Option<&str>, editing: bool) {
    let font = caption_font(t);
    let h = t.type_scale.caption.line_height;
    let (rect, r) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let (text, color) = match error {
        Some(e) => (e, t.legible(Tone::Warn.ink(t), ui.visuals().panel_fill)),
        None if editing => ("Enter applies, Esc keeps the old path", t.colors.text_muted),
        None => return,
    };
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    let painter = ui.painter_at(rect);
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(w);
    let g = painter.layout_job(job);
    painter.galley(rect.left_top() + vec2(t.space.xs, 0.0), g, color);
}

/// How a step is drawn and what it senses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepLook {
    /// A step before the last: a link, lit on hover.
    Link,
    /// The last step: plain text.
    Current,
    /// Any step of a disabled field.
    Off,
}

/// One step's cell: its text; a link also senses clicks and gets a hover plate in the link colour. Returns the
/// cell's response and its text as drawn, with the text's top left corner.
fn step_cell(
    ui: &mut Ui,
    t: &Tokens,
    painter: &egui::Painter,
    cell: Rect,
    key: Id,
    text: &str,
    look: StepLook,
) -> (Response, Arc<Galley>, Pos2) {
    let link = look == StepLook::Link;
    let sense = if link { Sense::click() } else { Sense::hover() };
    let r = ui.interact(cell, key, sense);
    let hot = link && r.hovered();
    if hot {
        painter.rect_filled(
            cell.shrink2(vec2(0.0, t.space.xs)),
            CornerRadius::same(t.radius.s),
            t.colors.focus.gamma_multiply(0.12),
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let color = if hot {
        t.legible(t.colors.focus, input_fill(t, theme_of(ui)))
    } else if look == StepLook::Current && ui.is_enabled() {
        t.colors.text
    } else {
        t.colors.text_muted
    };
    let pad = t.space.s;
    let g = step_galley(painter, text, t, color, cell.width() - 2.0 * pad);
    let origin = pos2(cell.left() + pad, cell.center().y - g.size().y * 0.5);
    painter.galley(origin, g.clone(), color);
    (r, g, origin)
}

/// A step's text in body type, cut with `…` past `max_width`.
fn step_galley(
    painter: &egui::Painter,
    text: &str,
    t: &Tokens,
    color: Color32,
    max_width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), t.type_scale.body.font_id(), color);
    job.wrap = TextWrapping::truncate_at_width(max_width.max(0.0));
    painter.layout_job(job)
}

/// The `›` between two steps, drawn in a `side` square around `c`.
fn separator_chevron(painter: &egui::Painter, c: Pos2, side: f32, color: Color32) {
    let s = side / 12.0;
    painter.add(Shape::line(
        vec![
            c + vec2(-1.5, -3.5) * s,
            c + vec2(2.0, 0.0) * s,
            c + vec2(-1.5, 3.5) * s,
        ],
        Stroke::new(1.25 * s, color),
    ));
}

/// A folder outline in a `side` square around `c`.
fn folder_icon(painter: &egui::Painter, c: Pos2, side: f32, width: f32, color: Color32) {
    let s = side / 16.0;
    let o = c - vec2(8.0, 8.0) * s;
    let p = |x: f32, y: f32| o + vec2(x, y) * s;
    painter.add(Shape::closed_line(
        vec![
            p(1.5, 13.0),
            p(1.5, 3.0),
            p(6.0, 3.0),
            p(7.5, 4.5),
            p(14.5, 4.5),
            p(14.5, 13.0),
        ],
        Stroke::new(width, color),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names<'p>(steps: &[Step<'p>]) -> Vec<&'p str> {
        steps.iter().map(|s| s.name).collect()
    }

    #[test]
    fn splits_with_a_root_and_skips_empty_steps() {
        let p = "/home//roman/data/";
        let s = split_steps(p, '/');
        assert_eq!(names(&s), ["/", "home", "roman", "data"]);
        assert_eq!(&p[..s[0].end], "/");
        assert_eq!(&p[..s[2].end], "/home//roman");
        assert_eq!(&p[..s[3].end], "/home//roman/data");
    }

    #[test]
    fn splits_other_separators_and_trims_blanks() {
        let p = "Settings › Display › Colours";
        let s = split_steps(p, '›');
        assert_eq!(names(&s), ["Settings", "Display", "Colours"]);
        assert_eq!(&p[..s[1].end], "Settings › Display");
        let s = split_steps("can0.node.reg", '.');
        assert_eq!(names(&s), ["can0", "node", "reg"]);
        let s = split_steps(r"C:\Users\ana", '\\');
        assert_eq!(names(&s), ["C:", "Users", "ana"]);
        assert!(split_steps("  ", '/').is_empty());
    }

    #[test]
    fn folds_the_middle_keeping_the_first_and_last_two() {
        let w = [10.0; 6];
        assert_eq!(fold_range(&w, 2.0, 5.0, 100.0), None, "all fit");
        assert_eq!(fold_range(&w[..3], 2.0, 5.0, 1.0), None, "three never fold");
        // first + sep + fold = 17, each kept step 12 more: room 55 keeps three from the end
        assert_eq!(fold_range(&w, 2.0, 5.0, 55.0), Some(1..3));
        // no room at all: still the last two
        assert_eq!(fold_range(&w, 2.0, 5.0, 0.0), Some(1..4));
    }
}
