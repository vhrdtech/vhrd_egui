//! The open documents as tabs in the top bar's centre (CHR-38): a tab per document with its name, unsaved dot,
//! colour band, tag and close button, a button that opens a new one, and a menu with every document once
//! the tabs do not all fit. A tab's context menu holds the entries the app gives ([`DocTabs::menu`], CHR-40).
//! The bar only reports what the person did ([`DocTabsOutput`]); the app picks, closes, adds and runs the
//! menu's entries.

use egui::{Color32, CursorIcon, FontId, PointerButton, Rect, Sense, Ui, WidgetInfo, WidgetType};
use egui::{pos2, vec2};

use super::parts::{Ctx, Look, Pressable, document_whole};
use crate::icons::ph;

/// The documents' kind in the fold's header when the app names none.
const KIND_DEFAULT: &str = "documents";

/// One open document as a tab ([`DocTabs::tab`]).
#[derive(Clone, Debug)]
pub struct DocTab<'a> {
    pub(crate) id: &'a str,
    pub(crate) name: &'a str,
    pub(crate) path: &'a str,
    pub(crate) dirty: bool,
    pub(crate) color: Option<Color32>,
    pub(crate) tag: Option<(&'a str, &'a str)>,
    /// Entries of the tab's menu that cannot be used on this document, by entry id, each with why.
    pub(crate) menu_off: Vec<(&'a str, &'a str)>,
    /// Renaming in place: how many characters a name may have, or why it is off.
    pub(crate) rename: Rename<'a>,
}

/// Whether a tab's name can be edited in place ([`DocTab::renamable`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Rename<'a> {
    /// The app did not offer renaming: a double-click does nothing.
    #[default]
    Unoffered,
    /// A double-click or F2 edits the name in place, up to this many characters.
    On(usize),
    /// Offered but off, with why.
    Off(&'a str),
}

impl<'a> DocTab<'a> {
    /// The document keyed `id`, which comes back in [`DocTabsOutput`], shown as `name`.
    pub fn new(id: &'a str, name: &'a str) -> Self {
        Self {
            id,
            name,
            path: "",
            dirty: false,
            color: None,
            tag: None,
            menu_off: Vec::new(),
            rename: Rename::Unoffered,
        }
    }

    /// A double-click on the tab, or F2 on it when focused, edits its name in place: Enter keeps the text,
    /// Escape drops it, leaving the field keeps it. The bar reports it in [`DocTabsOutput::rename`]; the app
    /// renames. A name has at most `max_chars` characters.
    pub fn renamable(mut self, max_chars: usize) -> Self {
        self.rename = Rename::On(max_chars);
        self
    }

    /// Renaming is offered but cannot be used on this document now; `why` says why and what enables it, in
    /// the tab's tooltip.
    pub fn rename_off(mut self, why: &'a str) -> Self {
        self.rename = Rename::Off(why);
        self
    }

    /// Its folder or full path, shown whole when the tab is hovered.
    pub fn path(mut self, path: &'a str) -> Self {
        self.path = path;
        self
    }

    /// Whether it has unsaved changes: a dot after the name.
    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    /// A band of `color` along the tab's top edge: the document's own colour.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// A short tag after the name (`read-only`), and why it is there, in the tab's tooltip.
    pub fn tag(mut self, text: &'a str, why: &'a str) -> Self {
        self.tag = Some((text, why));
        self
    }

    /// The menu entry `entry` ([`DocMenuEntry::new`]) is disabled on this document, saying `why` and what
    /// would enable it.
    pub fn menu_off(mut self, entry: &'a str, why: &'a str) -> Self {
        self.menu_off.push((entry, why));
        self
    }

    /// Why the menu entry `entry` cannot be used on this document, if it cannot.
    pub(crate) fn off_why(&self, entry: &DocMenuEntry<'a>) -> Option<&'a str> {
        self.menu_off
            .iter()
            .find(|(id, _)| *id == entry.id)
            .map(|(_, why)| *why)
            .or(entry.off)
    }
}

/// An entry of every tab's context menu ([`DocTabs::menu`]): picking it on a tab reports
/// [`DocTabsOutput::menu`].
#[derive(Clone, Copy, Debug)]
pub struct DocMenuEntry<'a> {
    pub(crate) id: &'a str,
    pub(crate) label: &'a str,
    pub(crate) tooltip: Option<&'a str>,
    pub(crate) off: Option<&'a str>,
}

impl<'a> DocMenuEntry<'a> {
    /// The entry keyed `id`, which comes back in [`DocMenuPick::entry`], shown as `label`.
    pub fn new(id: &'a str, label: &'a str) -> Self {
        Self {
            id,
            label,
            tooltip: None,
            off: None,
        }
    }

    /// What picking it does, shown on hover.
    pub fn tooltip(mut self, text: &'a str) -> Self {
        self.tooltip = Some(text);
        self
    }

    /// Disabled on every tab, saying `why` and what would enable it; [`DocTab::menu_off`] disables it on one.
    pub fn off(mut self, why: &'a str) -> Self {
        self.off = Some(why);
        self
    }
}

/// A pick in a tab's context menu: which entry, on which document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocMenuPick {
    /// The document's id ([`DocTab::new`]).
    pub document: String,
    /// The entry's id ([`DocMenuEntry::new`]).
    pub entry: String,
}

/// The open documents as tabs in the top bar ([`super::TopBar::documents`]), between the menus and the
/// command field, which stays centred.
///
/// ```ignore
/// let mut tabs = DocTabs::new().kind("projects").new_button("New project");
/// for s in &sessions {
///     tabs = tabs.tab(DocTab::new(&s.id, &s.name).path(&s.folder).dirty(s.dirty));
/// }
/// let out = bar.documents(tabs.focused(&current)).show(ui);
/// if let Some(id) = out.documents.picked { current = id; }
/// ```
#[derive(Clone, Debug, Default)]
#[must_use = "pass to TopBar::documents"]
pub struct DocTabs<'a> {
    pub(crate) tabs: Vec<DocTab<'a>>,
    pub(crate) focused: Option<&'a str>,
    pub(crate) new_button: Option<&'a str>,
    pub(crate) kind: Option<&'a str>,
    pub(crate) menu: Vec<DocMenuEntry<'a>>,
}

impl<'a> DocTabs<'a> {
    /// No tabs yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// A tab after the ones added before.
    pub fn tab(mut self, tab: DocTab<'a>) -> Self {
        self.tabs.push(tab);
        self
    }

    /// The focused document, by id: drawn raised, and kept in the bar when other tabs fold.
    pub fn focused(mut self, id: &'a str) -> Self {
        self.focused = Some(id);
        self
    }

    /// A `+` button after the tabs that asks for a new document; `label` is its tooltip and accessible name
    /// (`New project`).
    pub fn new_button(mut self, label: &'a str) -> Self {
        self.new_button = Some(label);
        self
    }

    /// An entry of every tab's context menu (a secondary click on the tab), after the ones added before. A tab
    /// without entries has no context menu.
    pub fn menu(mut self, entry: DocMenuEntry<'a>) -> Self {
        self.menu.push(entry);
        self
    }

    /// What the documents are called, plural, in the fold's header ("3 more projects"); `documents` when
    /// not set.
    pub fn kind(mut self, plural: &'a str) -> Self {
        self.kind = Some(plural);
        self
    }

    fn focused_at(&self) -> Option<usize> {
        let id = self.focused?;
        self.tabs.iter().position(|t| t.id == id)
    }

    /// The kind with a capital, as the menu button's submenu of every document is titled.
    pub(crate) fn title(&self) -> String {
        let kind = self.kind.unwrap_or(KIND_DEFAULT);
        let mut chars = kind.chars();
        chars.next().map_or_else(String::new, |c| {
            c.to_uppercase().chain(chars).collect::<String>()
        })
    }

    fn fold_label(&self, n: usize) -> String {
        format!("{n} more {}", self.kind.unwrap_or(KIND_DEFAULT))
    }
}

/// What the person did with the document tabs this frame, each by the document's id. Nothing happens by
/// itself: the app focuses, closes (asking first when unsaved) and adds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocTabsOutput {
    /// A tab, or an entry of the fold's menu, was clicked: focus this document.
    pub picked: Option<String>,
    /// A tab's close button was clicked, or the tab middle-clicked: close this document.
    pub close: Option<String>,
    /// The `+` button was clicked: open a new document.
    pub new: bool,
    /// An entry of a tab's context menu was picked ([`DocTabs::menu`]).
    pub menu: Option<DocMenuPick>,
    /// A name was edited in place ([`DocTab::renamable`]) and kept: the document and its new name. Never an
    /// empty or an unchanged name.
    pub rename: Option<DocRename>,
}

/// A kept in-place rename of a tab ([`DocTabsOutput::rename`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocRename {
    /// The document's id ([`DocTab::new`]).
    pub document: String,
    /// Its new name, trimmed.
    pub name: String,
}

/// The accessible label of a tab's close button.
pub fn close_label(name: &str) -> String {
    format!("Close {name}")
}

/// The room the tabs take with every tab standing ([`super::ladder::Widths::tabs_want`]), at their least
/// (`tabs_min`) and with every tab folded (`tabs_fold`): then the fold's control is a square button.
pub(crate) fn measure(ui: &Ui, cx: &Ctx, tabs: &DocTabs<'_>) -> (f32, f32, f32) {
    let c = &cx.tokens.chrome;
    let gap = cx.tokens.space.xs;
    let new = if tabs.new_button.is_some() {
        gap + c.bar_button
    } else {
        0.0
    };
    let n = tabs.tabs.len();
    let fold = fold_width(ui, cx, &tabs.fold_label(n));
    let least = match n {
        0 => 0.0,
        1 => c.doc_tab_min,
        _ => c.doc_tab_min + gap + fold,
    };
    let folded = if n == 0 { 0.0 } else { cx.square_width() };
    let whole = tabs
        .tabs
        .iter()
        .map(|d| tab_width(ui, cx, d) + gap)
        .sum::<f32>()
        - gap;
    (whole.max(least) + new, least + new, folded + new)
}

/// Which tabs stand in `room`: their indexes in order, each with its width; the rest fold. Every tab stands
/// when all fit. Otherwise a run from the first stands, with the focused one kept, in the room the fold's
/// control leaves; the focused one shrinks to `min` before it folds too.
pub(crate) fn fit(
    widths: &[f32],
    focused: Option<usize>,
    room: f32,
    gap: f32,
    fold: f32,
    min: f32,
) -> Vec<(usize, f32)> {
    let total = widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32;
    if total <= room {
        return widths.iter().copied().enumerate().collect();
    }
    let room = room - fold - gap;
    let mut shown = Vec::new();
    let mut used = 0.0;
    if let Some(f) = focused {
        let w = widths[f].min(room);
        if w >= min {
            shown.push((f, w));
            used = w;
        }
    }
    for (i, &w) in widths.iter().enumerate() {
        if Some(i) == focused {
            continue;
        }
        let need = if used > 0.0 { w + gap } else { w };
        if used + need > room {
            break;
        }
        shown.push((i, w));
        used += need;
    }
    shown.sort_by_key(|&(i, _)| i);
    shown
}

/// Draws the tabs from `x0`, within `x1`; returns how many folded.
pub(crate) fn show(
    ui: &mut Ui,
    cx: &Ctx,
    tabs: &DocTabs<'_>,
    x0: f32,
    x1: f32,
    out: &mut DocTabsOutput,
) -> usize {
    let t = &cx.tokens;
    let gap = t.space.xs;
    let new_w = if tabs.new_button.is_some() {
        gap + t.chrome.bar_button
    } else {
        0.0
    };
    let room = x1 - x0 - new_w;
    let widths: Vec<f32> = tabs.tabs.iter().map(|d| tab_width(ui, cx, d)).collect();
    let focused = tabs.focused_at();
    let n = tabs.tabs.len();
    let fold_w = fold_width(ui, cx, &tabs.fold_label(n));
    let shown = fit(&widths, focused, room, gap, fold_w, t.chrome.doc_tab_min);
    let mut x = x0;
    for &(i, w) in &shown {
        let seat = Seat {
            focused: Some(i) == focused,
            x,
            w,
        };
        tab(ui, cx, tabs, &tabs.tabs[i], seat, out);
        x += w + gap;
    }
    let folded = n - shown.len();
    if folded > 0 {
        let names: Vec<&str> = (0..n)
            .filter(|i| !shown.iter().any(|&(s, _)| s == *i))
            .map(|i| tabs.tabs[i].name)
            .collect();
        let r = if shown.is_empty() {
            let label = format!("{n} {}", tabs.kind.unwrap_or(KIND_DEFAULT));
            cx.icon_button(
                ui,
                x,
                cx.id.with("doc_fold"),
                Some(ph::CARDS.into()),
                Pressable::Ready,
                &label,
            )
            .on_hover_text(format!("{label}\n\n{}", names.join("\n")))
        } else {
            fold_control(ui, cx, x, &tabs.fold_label(folded), &names.join("\n"))
        };
        if let Some(i) = super::menus::doc_menu(ui, cx, &r, tabs) {
            out.picked = Some(tabs.tabs[i].id.to_owned());
        }
        x = r.rect.right() + gap;
    } else if !shown.is_empty() {
        x -= gap;
    }
    if let Some(label) = tabs.new_button {
        let x = if n == 0 { x } else { x + gap };
        let r = cx
            .icon_button(
                ui,
                x,
                cx.id.with("doc_new"),
                Some(ph::PLUS.into()),
                Pressable::Ready,
                label,
            )
            .on_hover_text(label);
        if r.clicked() {
            out.new = true;
        }
    }
    folded
}

/// The caption font of a tab's tag.
fn tag_font(cx: &Ctx) -> FontId {
    FontId::proportional(cx.tokens.type_scale.caption.size)
}

/// A tab's close button's side.
fn close_side(cx: &Ctx) -> f32 {
    cx.tokens.chrome.text_field - 2.0 * cx.tokens.space.s
}

/// A tab's width with its whole name, between `Chrome::doc_tab_min` and `Chrome::doc_tab`.
fn tab_width(ui: &Ui, cx: &Ctx, d: &DocTab<'_>) -> f32 {
    let t = &cx.tokens;
    let fixed = t.space.m + t.space.s + close_side(cx) + t.space.xs;
    let dot = if d.dirty {
        t.chrome.dirty_dot + t.space.m
    } else {
        0.0
    };
    let tag = d.tag.map_or(0.0, |(text, _)| {
        cx.text_width(ui, text, tag_font(cx)) + 2.0 * t.space.s + t.space.m
    });
    // A pixel over, so snapping the tab to the pixel grid never cuts a name that fits.
    let want = (fixed + cx.text_width(ui, d.name, cx.font()) + dot + tag).ceil() + cx.pixels().px();
    want.clamp(t.chrome.doc_tab_min, t.chrome.doc_tab)
}

/// Where a tab stands: whether it is the focused one, its left edge and its width.
#[derive(Clone, Copy)]
struct Seat {
    focused: bool,
    x: f32,
    w: f32,
}

/// One tab of `tabs` at its seat: its plate, colour band, name, unsaved dot, tag, close button and context
/// menu.
fn tab(
    ui: &mut Ui,
    cx: &Ctx,
    tabs: &DocTabs<'_>,
    d: &DocTab<'_>,
    seat: Seat,
    out: &mut DocTabsOutput,
) {
    let Seat { focused, x, w } = seat;
    let t = &cx.tokens;
    let c = &t.colors;
    let h = t.chrome.text_field;
    let cy = cx.rect.center().y;
    let rect = cx
        .pixels()
        .snap(Rect::from_min_size(pos2(x, cy - h / 2.0), vec2(w, h)));
    let r = ui.interact(rect, cx.id.with(("doc", d.id)), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, focused, d.name));
    let radius = f32::from(t.radius.m);
    let mut p = cx.pixels();
    if focused {
        p.rounded(rect, radius, c.bg);
        p.outline(
            rect,
            radius,
            if crate::shows_focus(&r) {
                c.focus
            } else {
                c.line
            },
        );
    } else if r.hovered() {
        p.rounded(rect, radius, c.hover);
    }
    if !focused && crate::shows_focus(&r) {
        p.outline(rect, radius, c.focus);
    }
    if let Some(band) = d.color {
        let bh = 2.0 * t.stroke.thin;
        p.rect(
            Rect::from_min_size(
                pos2(rect.left() + radius, rect.top()),
                vec2(rect.width() - 2.0 * radius, bh),
            ),
            band,
        );
    }
    ui.painter().add(p.finish());

    let s = close_side(cx);
    let close = Rect::from_min_size(
        pos2(rect.right() - t.space.xs - s, cy - s / 2.0),
        vec2(s, s),
    );
    let tag = d.tag.map(|(text, _)| {
        let g = cx.galley(ui, text, tag_font(cx), c.text_muted);
        let tw = g.size().x + 2.0 * t.space.s;
        (g, tw)
    });
    let tag_w = tag.as_ref().map_or(0.0, |(_, tw)| tw + t.space.m);
    let dot = if d.dirty {
        t.chrome.dirty_dot + t.space.m
    } else {
        0.0
    };
    let tx = rect.left() + t.space.m;
    let room = close.left() - t.space.s - tx - tag_w - dot;
    let edit_id = cx.id.with(("doc_edit", d.id));
    let started = renaming_starts(ui, &r, d, focused);
    let name_rect = if started || ui.data(|data| data.get_temp::<String>(edit_id)).is_some() {
        edit_name(
            ui,
            cx,
            d,
            edit_id,
            started,
            Rect::from_min_size(pos2(tx, cy - h / 2.0), vec2(room, h)),
            out,
        )
    } else {
        cx.document_name(ui, tx, cy, room, d.name, d.dirty)
    };
    if let Some((g, tw)) = tag {
        let th = t.type_scale.caption.line_height + t.space.xs;
        let tr = cx.pixels().snap(Rect::from_min_size(
            pos2(name_rect.right() + t.space.m, cy - th / 2.0),
            vec2(tw, th),
        ));
        let mut p = cx.pixels();
        p.outline(tr, f32::from(t.radius.s), c.line_strong);
        ui.painter().add(p.finish());
        cx.paint_galley(ui, tr.left() + t.space.s, cy, g);
    }

    let mut tip = document_whole(d.name, d.path, d.dirty);
    if let Some((text, why)) = d.tag {
        tip.push_str(&format!("\n{text}: {why}"));
    }
    match d.rename {
        Rename::On(_) => tip.push_str("\nDouble-click or F2 to rename"),
        Rename::Off(why) => tip.push_str(&format!("\nCannot rename: {why}")),
        Rename::Unoffered => {}
    }
    let r = r
        .on_hover_text(tip)
        .on_hover_cursor(CursorIcon::PointingHand);
    if let Some(entry) = super::menus::doc_tab_menu(cx, &r, tabs, d) {
        out.menu = Some(DocMenuPick {
            document: d.id.to_owned(),
            entry,
        });
    }
    let label = close_label(d.name);
    let cr = ui.interact(close, cx.id.with(("doc_close", d.id)), Sense::click());
    cr.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &label));
    cx.plate(ui, &cr, close, Look::of(&cr, false));
    let ink = if cr.hovered() || focused {
        c.text
    } else {
        c.text_muted
    };
    cx.icon(ui, ph::X.into(), close, t.chrome.icon_small, ink);
    let cr = crate::Tip::new(&label).show(cr);
    if cr.clicked() || r.clicked_by(PointerButton::Middle) {
        out.close = Some(d.id.to_owned());
    } else if r.clicked() && !focused {
        out.picked = Some(d.id.to_owned());
    }
}

/// Whether this frame starts editing `d`'s name: a double-click on its tab, or F2 on it when focused.
fn renaming_starts(ui: &Ui, r: &egui::Response, d: &DocTab<'_>, focused: bool) -> bool {
    matches!(d.rename, Rename::On(_))
        && (r.double_clicked()
            || (focused && r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::F2))))
}

/// The name of `d` as a text field in `rect`, holding the edit in the context's temporary memory under `id`;
/// `started` opens it with the current name selected. Enter or leaving keeps a changed, non-empty name in
/// `out.rename`, Escape drops it. Returns the field's rectangle.
fn edit_name(
    ui: &mut Ui,
    cx: &Ctx,
    d: &DocTab<'_>,
    id: egui::Id,
    started: bool,
    rect: Rect,
    out: &mut DocTabsOutput,
) -> Rect {
    let max = match d.rename {
        Rename::On(max) => max,
        _ => usize::MAX,
    };
    let mut text = ui
        .data(|data| data.get_temp::<String>(id))
        .unwrap_or_else(|| d.name.to_owned());
    let field_id = id.with("field");
    let edit = egui::TextEdit::singleline(&mut text)
        .id(field_id)
        .frame(egui::Frame::NONE)
        .font(cx.font())
        .vertical_align(egui::Align::Center)
        .char_limit(max)
        .desired_width(rect.width());
    let output = ui.put(rect, edit);
    let field = output;
    // A host may take the focus back in the frame the edit opened: ask again until the field has had it once.
    let gained_id = id.with("gained");
    let gained = ui
        .data(|data| data.get_temp::<bool>(gained_id))
        .unwrap_or(false);
    let regained = field.has_focus() && !started && !gained;
    if regained {
        ui.data_mut(|data| data.insert_temp(gained_id, true));
    }
    if started || !gained {
        field.request_focus();
    }
    if (started || regained)
        && let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), field_id)
    {
        let end = egui::text::CCursor::new(text.chars().count());
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                end,
            )));
        state.store(ui.ctx(), field_id);
    }
    let escaped =
        (field.has_focus() || field.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Escape));
    let done = !started && (field.lost_focus() || escaped);
    if done {
        let kept = text.trim();
        if !escaped && !kept.is_empty() && kept != d.name {
            out.rename = Some(DocRename {
                document: d.id.to_owned(),
                name: kept.to_owned(),
            });
        }
        ui.data_mut(|data| {
            data.remove::<String>(id);
            data.remove::<bool>(gained_id);
        });
    } else {
        ui.data_mut(|data| data.insert_temp(id, text));
    }
    field.rect
}

/// The fold's control: its label and a chevron.
fn fold_width(ui: &Ui, cx: &Ctx, label: &str) -> f32 {
    cx.text_width(ui, label, cx.font()) + 2.0 * cx.tokens.space.m + cx.chevron_width()
}

/// The fold's control at `x`, whose menu lists every document; `names` the folded ones, for its tooltip.
fn fold_control(ui: &mut Ui, cx: &Ctx, x: f32, label: &str, names: &str) -> egui::Response {
    let t = &cx.tokens;
    let c = &t.colors;
    let rect = cx.button_rect(x, fold_width(ui, cx, label));
    let r = ui.interact(rect, cx.id.with("doc_fold"), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&r));
    cx.plate(ui, &r, rect, Look::of(&r, open));
    let g = cx.galley(ui, label, cx.font(), c.text_muted);
    let tr = cx.paint_galley(ui, rect.left() + t.space.m, rect.center().y, g);
    let s = t.chrome.icon_small;
    let chevron = Rect::from_min_size(
        pos2(tr.right() + t.space.s, rect.center().y - s / 2.0),
        vec2(s, s),
    );
    cx.icon(ui, ph::CARET_DOWN.into(), chevron, s, c.text_muted);
    r.on_hover_text(names)
}

#[cfg(test)]
mod tests {
    use super::fit;

    const GAP: f32 = 2.0;
    const FOLD: f32 = 100.0;
    const MIN: f32 = 80.0;

    fn shown(v: &[(usize, f32)]) -> Vec<usize> {
        v.iter().map(|&(i, _)| i).collect()
    }

    #[test]
    fn all_stand_when_they_fit() {
        let w = [120.0, 150.0, 90.0];
        assert_eq!(shown(&fit(&w, Some(2), 364.0, GAP, FOLD, MIN)), [0, 1, 2]);
    }

    #[test]
    fn a_run_from_the_first_stands_and_the_focused_one_stays() {
        let w = [120.0, 150.0, 90.0, 110.0];
        // Room 400: fold and its gap leave 298; the focused 3 takes 110, then 0 (120 + 2) fits, 1 does not.
        let v = fit(&w, Some(3), 400.0, GAP, FOLD, MIN);
        assert_eq!(shown(&v), [0, 3]);
        let used: f32 = v.iter().map(|&(_, w)| w).sum::<f32>() + GAP;
        assert!(used + GAP + FOLD <= 400.0, "{used}");
    }

    #[test]
    fn the_focused_one_shrinks_before_it_folds() {
        let w = [200.0, 200.0];
        let v = fit(&w, Some(1), 190.0, GAP, FOLD, MIN);
        assert_eq!(v, [(1, 88.0)]);
        assert!(fit(&w, Some(1), 170.0, GAP, FOLD, MIN).is_empty());
    }

    #[test]
    fn without_a_focused_one_the_first_stand() {
        let w = [120.0, 150.0, 90.0];
        assert_eq!(shown(&fit(&w, None, 300.0, GAP, FOLD, MIN)), [0]);
    }
}
