//! The sheet's parts on the pixel grid: ground, input, prefix line, group headings, rows, footer. Sizes and
//! colours are [`Tokens`]; rows are `Chrome::row` high with a `Chrome::icon` column and key chips, as the menus.

use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Color32, FontId, Id, Rect, Response, RichText, ScrollArea, Sense, Ui, UiBuilder, Vec2,
    WidgetInfo, WidgetType, pos2, vec2,
};
use ve_basics::actions::QUERY_CHARS_MAX;

use super::results::{Row, Section, split_prefix};
use super::{
    COMMANDS, COMMANDS_PREFIX, Group, INPUT_HINT, INPUT_LABEL, PaletteState, ROWS_SHOWN_MAX, Sheet,
};
use crate::Tokens;
use crate::icons::ph;
use crate::panel::glide;
use crate::topbar::{Ctx, Pixels};

/// Where the parts below the input go.
struct Parts {
    prefixes: Option<Rect>,
    list: Rect,
    footer: Rect,
}

/// A group heading's height.
fn header_height(t: &Tokens) -> f32 {
    t.type_scale.caption.line_height + t.space.m
}

/// The input row's height when it heads the sheet.
fn input_row_height(t: &Tokens) -> f32 {
    t.chrome.text_field + 2.0 * t.space.s
}

/// The prefix line's height.
fn prefix_height(t: &Tokens) -> f32 {
    t.type_scale.caption.line_height + t.space.m
}

/// The list's content height and the height it shows: at most [`ROWS_SHOWN_MAX`] rows.
fn list_heights(t: &Tokens, sections: &[Section]) -> (f32, f32) {
    let content: f32 = if sections.is_empty() {
        t.chrome.row
    } else {
        sections
            .iter()
            .map(|s| header_height(t) + s.rows.len() as f32 * t.chrome.row)
            .sum()
    };
    (content, content.min(ROWS_SHOWN_MAX as f32 * t.chrome.row))
}

/// The prefixes the line names: `>` commands when there are actions, then each prefixed group's.
pub(super) fn prefixes(has_actions: bool, groups: &[Group<'_>]) -> Vec<(char, String)> {
    let mut out = Vec::new();
    if has_actions {
        out.push((COMMANDS_PREFIX, COMMANDS.to_lowercase()));
    }
    out.extend(
        groups
            .iter()
            .filter_map(|g| g.prefix.map(|p| (p, g.title.to_lowercase()))),
    );
    out
}

/// The whole sheet's height: input row (when it heads the sheet), prefix line (two prefixes or more), list,
/// footer.
pub(super) fn sheet_height(
    t: &Tokens,
    sections: &[Section],
    input_row: bool,
    prefix_line: bool,
) -> f32 {
    let (_, shown) = list_heights(t, sections);
    let input = if input_row { input_row_height(t) } else { 0.0 };
    let line = if prefix_line { prefix_height(t) } else { 0.0 };
    input + line + shown + 2.0 * t.space.s + t.chrome.row
}

/// The input's rectangle when it heads the sheet `rect`.
pub(super) fn input_row(t: &Tokens, rect: Rect) -> Rect {
    Rect::from_min_size(
        pos2(rect.left() + t.space.s, rect.top() + t.space.s),
        vec2(rect.width() - 2.0 * t.space.s, t.chrome.text_field),
    )
}

fn parts(t: &Tokens, sheet: &Sheet) -> Parts {
    let r = sheet.rect;
    let mut y = r.top();
    if !sheet.in_place {
        y += input_row_height(t);
    }
    let prefixes = (sheet.prefixes.len() >= 2).then(|| {
        let p = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), prefix_height(t)));
        y = p.bottom();
        p
    });
    let (_, shown) = list_heights(t, &sheet.sections);
    let list = Rect::from_min_size(pos2(r.left(), y + t.space.s), vec2(r.width(), shown));
    let footer = Rect::from_min_max(pos2(r.left(), r.bottom() - t.chrome.row), r.max);
    Parts {
        prefixes,
        list,
        footer,
    }
}

/// The sheet's ground: the window shadow, `surface_raised`, a one pixel `line`.
pub(super) fn ground(ui: &Ui, t: &Tokens, rect: Rect) {
    let radius = f32::from(t.radius.l);
    let mut p = Pixels::new(ui.ctx().pixels_per_point());
    p.shadow(ui.ctx(), rect, radius, t.shadow.window);
    p.rounded(rect, radius, t.colors.surface_raised);
    p.outline(rect, radius, t.colors.line);
    ui.painter().add(p.finish());
}

/// The input: a field with the magnifier, the query and its placeholder; in place of the top bar's field or
/// heading the sheet. Under it, when there is room for two prefixes, the line naming them.
pub(super) fn input(
    ui: &mut Ui,
    t: &Arc<Tokens>,
    sheet: &Sheet,
    id: Id,
    groups: &[Group<'_>],
    state: &mut PaletteState,
) -> Response {
    let c = &t.colors;
    let rect = sheet.input;
    let radius = f32::from(t.radius.m);
    let mut p = Pixels::new(ui.ctx().pixels_per_point());
    let rect = p.snap(rect);
    p.rounded(rect, radius, c.bg);
    p.outline(rect, radius, c.focus);
    if !sheet.in_place {
        let y = sheet.rect.top() + input_row_height(t);
        p.rect(
            Rect::from_min_max(
                pos2(sheet.rect.left(), y),
                pos2(sheet.rect.right(), y + p.px()),
            ),
            c.line,
        );
    }
    ui.painter().add(p.finish());
    let cx = Ctx::new(ui, t, rect, id);
    let s = t.chrome.icon_small;
    let glass = Rect::from_min_size(
        pos2(rect.left() + t.space.m, rect.center().y - s / 2.0),
        vec2(s, s),
    );
    cx.icon(ui, ph::MAGNIFYING_GLASS.into(), glass, s, c.text_muted);
    let font = FontId::proportional(t.chrome.text_size);
    let line = ui.fonts_mut(|f| f.row_height(&font));
    let text = Rect::from_min_max(
        pos2(glass.right() + t.space.m, rect.center().y - line / 2.0),
        pos2(rect.right() - t.space.s, rect.center().y + line / 2.0),
    );
    let hint = hint(groups);
    let edit = egui::TextEdit::singleline(&mut state.query)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(font)
        .text_color(c.text)
        .hint_text(RichText::new(&hint).color(c.text_muted))
        .desired_width(text.width())
        .char_limit(QUERY_CHARS_MAX)
        // The palette's keys: Tab fills in, Up and Down move, Enter runs, Escape closes the modal one.
        .event_filter(egui::EventFilter {
            tab: true,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: sheet.scrim.is_some(),
        })
        .return_key(None);
    let r = ui.put(text, edit);
    r.widget_info(|| {
        let mut info = WidgetInfo::text_edit(true, &state.query, &state.query, &hint);
        info.label = Some(INPUT_LABEL.to_owned());
        info
    });
    if let Some(line) = parts(t, sheet).prefixes {
        prefix_line(ui, t, &cx, line, sheet, groups, &state.query);
    }
    r
}

/// The placeholder: what the palette searches.
fn hint(groups: &[Group<'_>]) -> String {
    let mut names = vec![COMMANDS.to_lowercase()];
    names.extend(groups.iter().map(|g| g.title.to_lowercase()));
    match names.as_slice() {
        [_] => INPUT_HINT.to_owned(),
        [first @ .., last] => format!("Search {} and {last}", first.join(", ")),
        [] => INPUT_HINT.to_owned(),
    }
}

/// The prefixes as chips with the group each narrows to; the one typed in `text`, the rest muted.
fn prefix_line(
    ui: &Ui,
    t: &Tokens,
    cx: &Ctx,
    line: Rect,
    sheet: &Sheet,
    groups: &[Group<'_>],
    query: &str,
) {
    let c = &t.colors;
    let has_actions = sheet
        .prefixes
        .first()
        .is_some_and(|(p, _)| *p == COMMANDS_PREFIX);
    let active = query
        .chars()
        .next()
        .filter(|_| split_prefix(query, has_actions, groups).0.is_some());
    let font = FontId::proportional(t.type_scale.caption.size);
    let mut x = line.left() + t.space.m;
    let cy = line.center().y;
    for (prefix, name) in &sheet.prefixes {
        let key = prefix.to_string();
        let w = cx.chips(ui, 0.0, 0.0, &[&key], false);
        cx.chips(ui, x + w, cy, &[&key], true);
        x += w + t.space.s;
        let ink = if active == Some(*prefix) {
            c.text
        } else {
            c.text_muted
        };
        let g = cx.galley(ui, name, font.clone(), ink);
        let width = g.size().x;
        cx.paint_galley(ui, x, cy, g);
        x += width + t.space.l;
    }
}

/// The groups and their rows in a scroll area at most [`ROWS_SHOWN_MAX`] rows high. Returns the index of a
/// clicked row; a row under a moving pointer becomes the selected one.
pub(super) fn list(
    ui: &mut Ui,
    t: &Arc<Tokens>,
    sheet: &Sheet,
    state: &mut PaletteState,
) -> Option<usize> {
    let parts = parts(t, sheet);
    let mut clicked = None;
    let mut child = ui.new_child(UiBuilder::new().max_rect(parts.list));
    let cx = Ctx::new(&child, t, parts.list, sheet.id);
    let (_, shown) = list_heights(t, &sheet.sections);
    ScrollArea::vertical()
        .id_salt(sheet.id.with("list"))
        .max_height(shown)
        .auto_shrink([false, true])
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            if sheet.sections.is_empty() {
                nothing(ui, t, &cx, &state.query);
            }
            // A row under a moving pointer becomes the selected one before any row is painted, so every row
            // and the plate show the pick in this frame. Only keys glide the plate (CHR-20).
            let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
            let hovered = moved.then(|| hovered_row(ui, t, &sheet.sections)).flatten();
            let by_pointer = hovered.is_some_and(|n| n != state.selected);
            if let Some(n) = hovered {
                state.selected = n;
            }
            let slot = glide::reserve(ui.painter());
            let top = ui.cursor().top();
            let mut plate = None;
            let mut n = 0;
            for s in &sheet.sections {
                header(ui, t, &cx, &s.title);
                for row in &s.rows {
                    let r = row_ui(ui, t, &cx, row, n == state.selected);
                    if r.clicked() {
                        clicked = Some(n);
                    }
                    if n == state.selected {
                        plate = Some((n, r.rect));
                    }
                    if n == state.selected && state.scroll {
                        ui.scroll_to_rect(r.rect, None);
                    }
                    n += 1;
                }
            }
            let at = plate.map(|(i, rect)| (i, rect.top() - top));
            let id = sheet.id.with("plate");
            if let Some(y) =
                glide::offset(ui, id, at.map(|a| a.0), at.map_or(0.0, |a| a.1), by_pointer)
            {
                let rect = plate.map_or(Rect::NOTHING, |(_, r)| r);
                let at = Rect::from_x_y_ranges(
                    rect.shrink2(vec2(t.space.xs, 0.0)).x_range(),
                    (top + y)..=(top + y + rect.height()),
                );
                glide::paint(ui.painter(), slot, t, at, t.radius.m, None);
            }
        });
    state.scroll = false;
    clicked
}

/// The row under the pointer, from the list's layout as [`list`] lays it out from `ui`'s cursor: each group's
/// heading, then its rows, one [`Chrome::row`](crate::Chrome) each. `None` when the pointer is over no row or
/// over something above the list (a tooltip).
fn hovered_row(ui: &Ui, t: &Tokens, sections: &[Section]) -> Option<usize> {
    let left = ui.cursor().left();
    let width = ui.available_width();
    let mut y = ui.cursor().top();
    let mut n = 0;
    for s in sections {
        y += header_height(t);
        for _ in &s.rows {
            let rect = Rect::from_min_size(pos2(left, y), vec2(width, t.chrome.row));
            if ui.rect_contains_pointer(rect) {
                return Some(n);
            }
            y += t.chrome.row;
            n += 1;
        }
    }
    None
}

/// The line shown when nothing matches.
fn nothing(ui: &mut Ui, t: &Tokens, cx: &Ctx, query: &str) {
    let (rect, r) =
        ui.allocate_exact_size(vec2(ui.available_width(), t.chrome.row), Sense::hover());
    let text = format!("Nothing matches \u{201c}{query}\u{201d}");
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &text));
    let g = cx.galley(ui, &text, cx.font(), t.colors.text_muted);
    cx.paint_galley(ui, rect.left() + t.space.m, rect.center().y, g);
}

/// A group's heading: its title in capitals, caption size, bold, in `title`.
fn header(ui: &mut Ui, t: &Tokens, cx: &Ctx, title: &str) {
    let (rect, r) =
        ui.allocate_exact_size(vec2(ui.available_width(), header_height(t)), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, title));
    let font = crate::brand_font(ui.ctx(), t.type_scale.caption.size);
    let g = cx.galley(ui, &title.to_uppercase(), font, t.colors.title);
    cx.paint_galley(ui, rect.left() + t.space.m, rect.center().y + t.space.xs, g);
}

/// One row: icon, title with its matched letters marked, where it lives (or why it is disabled), key chips.
/// The selection plate is the list's, under the rows.
fn row_ui(ui: &mut Ui, t: &Tokens, cx: &Ctx, row: &Row, selected: bool) -> Response {
    let c = &t.colors;
    let (rect, r) =
        ui.allocate_exact_size(vec2(ui.available_width(), t.chrome.row), Sense::click());
    let enabled = row.disabled.is_none();
    r.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, enabled, selected, &row.title)
    });
    let cy = rect.center().y;
    let ink = if enabled { c.text } else { c.off };
    let gs = t.chrome.icon;
    let icon_rect = Rect::from_min_size(pos2(rect.left() + t.space.m, cy - gs / 2.0), vec2(gs, gs));
    if let Some(icon) = row.icon {
        let icon_ink = if !enabled {
            c.off
        } else if selected {
            c.text
        } else {
            c.text_muted
        };
        cx.icon(ui, icon, icon_rect, gs, icon_ink);
    }
    let keys: Vec<&str> = row.keys.iter().map(String::as_str).collect();
    let chips = if keys.is_empty() {
        0.0
    } else {
        cx.chips(ui, rect.right() - t.space.m, cy, &keys, true) + t.space.m
    };
    let x = icon_rect.right() + t.space.m;
    let room = (rect.right() - t.space.m - chips - x).max(0.0);
    let ground = if selected {
        c.selection
    } else {
        c.surface_raised
    };
    let mark = if enabled {
        t.legible(c.accent, ground)
    } else {
        c.off
    };
    let job = title_job(ui, t, &row.title, &row.hits, ink, mark, room);
    let title = ui.painter().layout_job(job);
    let title_w = title.size().x;
    cx.paint_galley(ui, x, cy, title);
    let detail = row.disabled.as_deref().unwrap_or(&row.detail);
    let dx = x + title_w + t.space.m;
    let droom = rect.right() - t.space.m - chips - dx;
    if !detail.is_empty() && droom > t.space.xl {
        let mut job = LayoutJob::single_section(
            detail.to_owned(),
            TextFormat::simple(
                FontId::proportional(t.type_scale.caption.size),
                c.text_muted,
            ),
        );
        job.wrap = TextWrapping::truncate_at_width(droom);
        let g = ui.painter().layout_job(job);
        cx.paint_galley(ui, dx, cy, g);
    }
    let tip = tooltip(row);
    if tip.is_empty() {
        r
    } else {
        r.on_hover_text(tip)
    }
}

/// The title as one line cut at `room`: the matched chars bold in `mark`, the rest in `ink`.
fn title_job(
    ui: &Ui,
    t: &Tokens,
    title: &str,
    hits: &[usize],
    ink: Color32,
    mark: Color32,
    room: f32,
) -> LayoutJob {
    let plain = TextFormat::simple(FontId::proportional(t.chrome.text_size), ink);
    let strong = TextFormat::simple(crate::brand_font(ui.ctx(), t.chrome.text_size), mark);
    let mut job = LayoutJob::default();
    let mut run = String::new();
    let mut run_hit = false;
    for (i, ch) in title.chars().enumerate() {
        let hit = hits.binary_search(&i).is_ok();
        if hit != run_hit && !run.is_empty() {
            let f = if run_hit { &strong } else { &plain };
            job.append(&std::mem::take(&mut run), 0.0, f.clone());
        }
        run_hit = hit;
        run.push(ch);
    }
    if !run.is_empty() {
        job.append(&run, 0.0, if run_hit { strong } else { plain });
    }
    job.wrap = TextWrapping::truncate_at_width(room);
    job
}

/// What a row's tooltip says: its title and where it lives when cut, its help, why it is disabled.
fn tooltip(row: &Row) -> String {
    let mut lines = Vec::new();
    if let Some(why) = &row.disabled {
        lines.push(format!("Cannot run: {why}"));
    }
    if !row.help.is_empty() {
        lines.push(row.help.clone());
    }
    if !row.detail.is_empty() {
        lines.push(format!("{} · {}", row.title, row.detail));
    }
    lines.join("\n\n")
}

/// The footer: the keys and what they do; with a disabled row selected, why it cannot run.
pub(super) fn footer(ui: &Ui, t: &Arc<Tokens>, sheet: &Sheet, selected: Option<&Row>) {
    let c = &t.colors;
    let rect = parts(t, sheet).footer;
    let mut p = Pixels::new(ui.ctx().pixels_per_point());
    p.rect(
        Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + p.px())),
        c.line,
    );
    ui.painter().add(p.finish());
    let cx = Ctx::new(ui, t, rect, sheet.id);
    let cy = rect.center().y;
    let font = FontId::proportional(t.type_scale.caption.size);
    let mut x = rect.left() + t.space.m;
    if let Some(why) = selected.and_then(|r| r.disabled.as_deref()) {
        let text = format!("Cannot run: {why}");
        ui.interact(rect, sheet.id.with("why"), Sense::hover())
            .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &text));
        let mut job = LayoutJob::single_section(text, TextFormat::simple(font, c.text));
        job.wrap = TextWrapping::truncate_at_width(rect.width() - 2.0 * t.space.m);
        let g = ui.painter().layout_job(job);
        cx.paint_galley(ui, x, cy, g);
        return;
    }
    let hints: [(&[&str], &str); 4] = [
        (&["\u{2191}", "\u{2193}"], "move"),
        (&["Enter"], "run"),
        (&["Tab"], "fill in"),
        (&["Esc"], "close"),
    ];
    for (keys, what) in hints {
        let w = cx.chips(ui, 0.0, 0.0, keys, false);
        let g = cx.galley(ui, what, font.clone(), c.text_muted);
        if x + w + t.space.s + g.size().x > rect.right() - t.space.m {
            break;
        }
        cx.chips(ui, x + w, cy, keys, true);
        x += w + t.space.s;
        let gw = g.size().x;
        cx.paint_galley(ui, x, cy, g);
        x += gw + t.space.l;
    }
}
