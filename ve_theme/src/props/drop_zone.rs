//! [`DropZone`]: a box to drop files on or click to browse (THM-35).
//!
//! The zone returns [`egui::DroppedFileHandle`]s (an absolute path on desktop, the bare name in the browser, bytes read through the handle), so the same code runs on
//! both. It does no I/O: the file dialog is the caller's picker behind the click, and what a file may be is the
//! caller's [`DropZone::accept`].

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Color32, DroppedFileHandle, Id, Pos2, Rect, Response, Sense, Shape, Stroke, Ui,
    WidgetInfo, WidgetText, WidgetType, pos2, vec2,
};

use super::caption_font;
use crate::paint::{self, Gradient};
use crate::{Tokens, Tone, motion};

/// The height of the box, in points.
pub const DROP_ZONE_HEIGHT: f32 = 72.0;
/// The height of the one-row form, in points.
pub const DROP_ZONE_COMPACT_HEIGHT: f32 = 32.0;
/// The length of a dash and of the gap after it, in points.
const DASH: f32 = 5.0;

type Accept<'a> = Box<dyn Fn(&DroppedFileHandle) -> Result<(), String> + 'a>;

/// A dashed box that lights while files hover the window.
///
/// - Files dropped on the box come back in [`DropZoneResponse::files`]; a click or Enter / Space on it comes
///   back as [`DropZoneResponse::browse`]: the app opens its own picker and feeds the result back the same way.
/// - [`DropZone::accept`] refuses a file with a reason, [`DropZone::max_files`] caps one drop. Refused files
///   are not returned; the reasons stay in the line under the box (reserved whenever either is set, so nothing
///   jumps) until the next drop.
/// - While files hover the window the box lights and says `Release to drop`.
/// - [`DropZone::compact`]: the one-row form for a toolbar or a property row.
///
/// ```ignore
/// let r = DropZone::new()
///     .hint("Drop captures here")
///     .accept(|f| if f.name.ends_with(".csv") { Ok(()) } else { Err("only .csv".to_owned()) })
///     .show(ui);
/// self.import(r.files);
/// if r.browse { self.dialogs.pick_files(); }
/// ```
pub struct DropZone<'a> {
    hint: Option<String>,
    detail: Option<String>,
    compact: bool,
    accept: Option<Accept<'a>>,
    max_files: Option<usize>,
    width: Option<f32>,
    tooltip: Option<WidgetText>,
    disabled_because: Option<String>,
    id_salt: Option<Id>,
}

/// What a [`DropZone`] did this frame.
#[derive(Debug)]
#[must_use = "read `files` and `browse`: the zone only reports them"]
pub struct DropZoneResponse {
    /// The box.
    pub response: Response,
    /// The files dropped on the box this frame that passed [`DropZone::accept`] and [`DropZone::max_files`].
    pub files: Vec<DroppedFileHandle>,
    /// The box was clicked (or activated by key): open the picker.
    pub browse: bool,
}

/// The refusals of the last drop, in egui memory under the zone's id.
#[derive(Clone, Default)]
struct Refusals(Vec<(String, String)>);

impl<'a> Default for DropZone<'a> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> DropZone<'a> {
    /// A zone with the default text.
    pub fn new() -> Self {
        Self {
            hint: None,
            detail: None,
            compact: false,
            accept: None,
            max_files: None,
            width: None,
            tooltip: None,
            disabled_because: None,
            id_salt: None,
        }
    }

    /// The main text (default: `Drop files here or click to browse`).
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// A second muted line in the box, for what it takes (`.csv, up to 20 files`). Not in the compact form.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The one-row form, 32 pt high.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Check each dropped file: `Err(why)` refuses it with `why` under the box. Runs on the UI thread, so no
    /// I/O in it; reserves the line under the box.
    pub fn accept(
        mut self,
        accept: impl Fn(&DroppedFileHandle) -> Result<(), String> + 'a,
    ) -> Self {
        self.accept = Some(Box::new(accept));
        self
    }

    /// Take at most `n` files from one drop; the rest are refused. Reserves the line under the box.
    pub fn max_files(mut self, n: usize) -> Self {
        self.max_files = Some(n);
        self
    }

    /// The width; default: the width on offer.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// What the files are for, on hover (the ways to add them are added).
    pub fn tooltip(mut self, tooltip: impl Into<WidgetText>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Off when `why` is `Some`: greyed, nothing dropped or browsed, `why` on hover.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }

    /// Key its state by this (two zones that would otherwise share an automatic id).
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = Some(Id::new(salt));
        self
    }

    /// Draw the box, and the reserved line under it when there is an `accept` or a `max_files`.
    pub fn show(self, ui: &mut Ui) -> DropZoneResponse {
        let t = Tokens::of_ui(ui);
        let enabled = ui.is_enabled() && self.disabled_because.is_none();
        let h = if self.compact {
            DROP_ZONE_COMPACT_HEIGHT
        } else {
            DROP_ZONE_HEIGHT
        };
        let w = self
            .width
            .unwrap_or_else(|| ui.available_width())
            .max(h * 2.0);
        let (auto_id, rect) = ui.allocate_space(vec2(w, h));
        let id = self.id_salt.map_or(auto_id, |s| ui.id().with(s));
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect, id, sense);
        let refused_id = id.with("refused");

        let hovering = enabled && ui.input(|i| !i.raw.hovered_files.is_empty());
        let over = ui
            .input(|i| i.pointer.latest_pos())
            .is_some_and(|p| rect.contains(p));

        let mut files = Vec::new();
        if enabled && over {
            let dropped = ui.input(|i| i.raw.dropped_files.clone());
            if !dropped.is_empty() {
                let mut refused = Vec::new();
                for file in dropped {
                    match self.check(&file, files.len()) {
                        Ok(()) => files.push(file),
                        Err(why) => refused.push((file_label(&file), why)),
                    }
                }
                ui.data_mut(|d| d.insert_temp(refused_id, Refusals(refused)));
            }
        }
        if !enabled {
            ui.data_mut(|d| d.remove::<Refusals>(refused_id));
        }

        let lit = motion::fade(ui, id.with("lit"), hovering);
        let hot = motion::fade(ui, id.with("hot"), enabled && response.hovered());
        self.paint(ui, &t, rect, lit, hot, enabled);

        if self.accept.is_some() || self.max_files.is_some() {
            let refused = ui
                .data(|d| d.get_temp::<Refusals>(refused_id))
                .unwrap_or_default();
            refusal_line(ui, &t, w, &refused.0);
        }

        let browse = enabled && response.clicked();
        let name = self.shown(lit);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, &name));
        let response = match &self.disabled_because {
            Some(why) => response.on_hover_text(why.clone()),
            None => response.on_hover_text(self.tip()),
        };
        DropZoneResponse {
            response,
            files,
            browse,
        }
    }

    /// The main text now: the hint, or the release prompt while files hover.
    fn shown(&self, lit: f32) -> String {
        if lit > 0.5 {
            "Release to drop".to_owned()
        } else {
            self.text()
        }
    }

    fn text(&self) -> String {
        self.hint
            .clone()
            .unwrap_or_else(|| "Drop files here or click to browse".to_owned())
    }

    fn tip(&self) -> WidgetText {
        let ways = "Drop files on the box, or click it (Enter or Space with focus) to browse";
        match &self.tooltip {
            Some(tip) => format!("{}\n{ways}", tip.text()).into(),
            None => ways.into(),
        }
    }

    /// The first reason `file`, the `taken`th of its drop, is refused.
    fn check(&self, file: &DroppedFileHandle, taken: usize) -> Result<(), String> {
        if let Some(max) = self.max_files
            && taken >= max
        {
            return Err(format!("only {max} per drop"));
        }
        match &self.accept {
            Some(accept) => accept(file),
            None => Ok(()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(&self, ui: &Ui, t: &Tokens, rect: Rect, lit: f32, hot: f32, enabled: bool) {
        let radius = f32::from(t.radius.l);
        let tone = Tone::Accent;
        let glow = if enabled { tone.ink(t) } else { t.colors.off };
        let painter = ui.painter_at(rect.expand(1.0));
        // no fill at rest: the pane shows through the dashes, as the playground's zone
        if lit > 0.0 {
            let centre = ui
                .input(|i| i.pointer.latest_pos())
                .filter(|p| rect.contains(*p))
                .unwrap_or_else(|| rect.center());
            let ramp = Gradient::even(&[
                glow.gamma_multiply(0.30 * lit),
                glow.gamma_multiply(0.08 * lit),
            ]);
            paint::fill(
                &painter,
                rect,
                radius,
                paint::radial(ramp, centre, rect.width().max(rect.height())),
            );
        }
        let base = if enabled {
            t.colors.line_strong.lerp_to_gamma(t.colors.text_muted, hot)
        } else {
            t.colors.line
        };
        let edge = base.lerp_to_gamma(glow, lit);
        let outline = paint::rounded_rect_outline(rect.shrink(0.5), radius);
        let mut path: Vec<Pos2> = outline;
        if let Some(first) = path.first().copied() {
            path.push(first);
        }
        let stroke = Stroke::new(
            if lit > 0.5 {
                t.stroke.medium
            } else {
                t.stroke.thin
            },
            edge,
        );
        painter.extend(Shape::dashed_line(&path, stroke, DASH, DASH));

        let ink = if enabled {
            t.colors.text.lerp_to_gamma(glow, lit)
        } else {
            t.colors.off
        };
        let muted = if enabled {
            t.colors.text_muted
        } else {
            t.colors.off
        };
        let body = t.type_scale.body.font_id();
        let hint = self.shown(lit);
        let room = rect.width() - 2.0 * t.space.m;
        // the upload icon: muted, the accent while lit, lifting a little as files come near
        let icon_ink = muted.lerp_to_gamma(ink, lit);
        let lift = ICON_LIFT * lit;
        if self.compact {
            let side = upload_icon_side(true);
            let icon = Rect::from_min_size(
                rect.left_center() + vec2(t.space.m, -side / 2.0 - lift),
                vec2(side, side),
            );
            paint_upload_icon(&painter, t, icon, icon_ink);
            let shift = if side > 0.0 { side + t.space.s } else { 0.0 };
            let g = text_galley(&painter, hint, body, ink, room - shift);
            let at = rect.left_center() + vec2(t.space.m + shift, -g.size().y / 2.0);
            painter.galley(at, g, ink);
        } else {
            let detail = self.detail.as_deref();
            let main_h = t.type_scale.body.line_height;
            let sub_h = t.type_scale.caption.line_height;
            let side = upload_icon_side(false);
            let icon_h = if side > 0.0 { side + t.space.xs } else { 0.0 };
            let total = icon_h + main_h + detail.map_or(0.0, |_| sub_h + t.space.xs);
            let top = rect.center().y - total / 2.0;
            let icon = Rect::from_center_size(
                pos2(rect.center().x, top + side / 2.0 - lift),
                vec2(side, side),
            );
            paint_upload_icon(&painter, t, icon, icon_ink);
            let top = top + icon_h;
            painter.text(
                pos2(rect.center().x, top + main_h / 2.0),
                Align2::CENTER_CENTER,
                text_fit(&painter, &hint, &body, room),
                body,
                ink,
            );
            if let Some(detail) = detail {
                let font = caption_font(t);
                painter.text(
                    pos2(rect.center().x, top + main_h + t.space.xs + sub_h / 2.0),
                    Align2::CENTER_CENTER,
                    text_fit(&painter, detail, &font, room),
                    font,
                    muted,
                );
            }
        }
    }
}

/// How far the icon lifts while files hover the window, points.
const ICON_LIFT: f32 = 2.0;

/// The upload icon's side: 20 pt over the text, 16 pt left of it in the one-row form; 0 without the icon font.
fn upload_icon_side(compact: bool) -> f32 {
    if cfg!(feature = "phosphor") {
        if compact { 16.0 } else { 20.0 }
    } else {
        0.0
    }
}

/// The upload icon (a tray with an arrow up) in `rect`; nothing without the icon font.
#[cfg_attr(not(feature = "phosphor"), allow(unused_variables))]
fn paint_upload_icon(painter: &egui::Painter, t: &Tokens, rect: Rect, ink: Color32) {
    #[cfg(feature = "phosphor")]
    crate::icons::IconImage::new(crate::icons::ph::UPLOAD_SIMPLE)
        .size(rect.height())
        .ink(ink)
        .paint(painter, t, rect);
}

/// A one-line galley that ends in `…` at `room`.
fn text_galley(
    painter: &egui::Painter,
    text: String,
    font: egui::FontId,
    color: Color32,
    room: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text, font, color);
    job.wrap = TextWrapping::truncate_at_width(room.max(1.0));
    painter.layout_job(job)
}

/// `text` cut with `…` to fit `room`.
fn text_fit(painter: &egui::Painter, text: &str, font: &egui::FontId, room: f32) -> String {
    let g = text_galley(painter, text.to_owned(), font.clone(), Color32::WHITE, room);
    let shown = g.text();
    shown.to_owned()
}

/// The line under the box: the refusals of the last drop.
fn refusal_line(ui: &mut Ui, t: &Tokens, w: f32, refused: &[(String, String)]) {
    let h = t.type_scale.caption.line_height;
    let (rect, r) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if refused.is_empty() {
        return;
    }
    let text = refusal_text(refused);
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &text));
    let color = t.legible(Tone::Crit.ink(t), ui.visuals().panel_fill);
    let painter = ui.painter_at(rect);
    let g = text_galley(&painter, text, caption_font(t), color, w - t.space.xs);
    painter.galley(rect.left_top() + vec2(t.space.xs, 0.0), g, color);
}

/// `name: why`, or the count with every reason when several files were refused.
fn refusal_text(refused: &[(String, String)]) -> String {
    match refused {
        [(name, why)] => format!("\"{name}\" not added: {why}"),
        many => {
            let each: Vec<String> = many.iter().map(|(n, w)| format!("\"{n}\" {w}")).collect();
            format!("{} not added: {}", many.len(), each.join("; "))
        }
    }
}

/// The name to show for a file: the last step of its path.
fn file_label(file: &DroppedFileHandle) -> String {
    file.path()
        .file_name()
        .map_or_else(|| "file".to_owned(), |n| n.to_string_lossy().into_owned())
}

/// The gallery's sub-pane: the box with its detail, a compact one that takes only `.csv`, a disabled one.
pub(crate) fn gallery(ui: &mut Ui, dropped: &mut Vec<String>) {
    super::SubPane::new("Drop zones")
        .summary(format!("{} files", dropped.len()))
        .tooltip("Drop zone: a box to drop files on or click to browse")
        .show(ui, |ui| {
            let r = DropZone::new()
                .id_salt("gallery drop")
                .detail("any file, up to 3 at once")
                .max_files(3)
                .show(ui);
            dropped.extend(r.files.iter().map(file_label));
            if r.browse {
                dropped.push("(picker opened)".to_owned());
            }
            let r = DropZone::new()
                .id_salt("gallery csv")
                .compact(true)
                .hint("Drop .csv here or click to browse")
                .accept(|f| {
                    if file_label(f).ends_with(".csv") {
                        Ok(())
                    } else {
                        Err("only .csv files".to_owned())
                    }
                })
                .show(ui);
            dropped.extend(r.files.iter().map(file_label));
            let _ = DropZone::new()
                .id_salt("gallery off")
                .compact(true)
                .disabled_because(Some("importing is off while the capture runs"))
                .show(ui);
            if let Some(last) = dropped.last() {
                super::PropertyRow::new("Last").show(ui, |ui| {
                    ui.label(last.as_str());
                });
            }
        });
}
