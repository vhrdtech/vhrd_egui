//! The popovers an item opens and the bar's context menu.

use egui::{
    Align, AreaState, Popup, PopupCloseBehavior, Rect, RectAlign, Response, RichText, Sense, Shape,
    Ui, vec2,
};
use ve_theme::{Tip, Tone, UiExt};

use super::cells::{Cell, FoldRow, Metrics, Popover};
use super::draw::Px;
use super::item::Item;
use super::track::{JobView, Messages, Row};
use super::{BarOutput, BarSettings, Contents, ProgressStrip, paint};
use crate::sparkline::age_label;

/// The first widget in a popover that can be used (a link, a button): where the keyboard focus goes when the
/// popover opens, so Tab then moves inside it.
type First = Option<Response>;

/// Open the item's popover when it is clicked (or Enter is pressed on it); a second click or Escape closes it.
/// The popover is no wider than the window; the keyboard focus goes into it when it opens and comes back to the
/// item when it closes from the keyboard. Returns whether it is open after this frame.
pub(super) fn show(
    m: &Metrics,
    resp: &Response,
    cell: &Cell,
    data: &mut Data<'_, '_>,
    out: &mut BarOutput,
) -> bool {
    if !cell.opens() || cell.disabled.is_some() {
        return false;
    }
    let ctx = resp.ctx.clone();
    let id = resp.id.with("popover");
    let width = m
        .chrome
        .toast_width
        .min(ctx.content_rect().width() - 2.0 * m.tokens.space.m)
        .max(0.0);
    // The popover opens upwards: no taller than the window above the item, so it never leaves the window.
    let room = (resp.rect.min.y - 2.0 * m.tokens.space.m).max(m.tokens.space.xl);
    let was_open = Popup::is_id_open(&ctx, id);
    let mut first: First = None;
    let size = |ctx: &egui::Context| AreaState::load(ctx, id).and_then(|area| area.size);
    let last_size = size(&ctx);
    let lists_messages = match &cell.popover {
        Popover::Messages => true,
        Popover::Fold(rows) => rows.iter().any(|r| matches!(r.content, Popover::Messages)),
        _ => false,
    };
    // Room under the list for "4 more not seen", while anything is not seen
    let foot = if lists_messages && data.messages.has_unseen() {
        ctx.global_style().spacing.interact_size.y + ctx.global_style().spacing.item_spacing.y
    } else {
        0.0
    };
    let room = (room - foot).max(m.tokens.space.xl);
    let scroll_key = id.with("scroll_to");
    data.scroll_to = ctx.data_mut(|d| d.remove_temp(scroll_key));
    Popup::from_toggle_button_response(resp)
        .id(id)
        .align(RectAlign::TOP_START)
        // The app's content is clicked inside (checkboxes, scrubbers): only a click outside or Escape closes. The
        // entries that end the popover (a pick, a button, an action) close it themselves.
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(width)
        .show(|ui| {
            ui.set_width(width);
            egui::ScrollArea::vertical()
                .max_height(room)
                // The popup offers the height it had last frame: without a minimum, content that grows stays cut
                .min_scrolled_height(room)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let own = Own {
                        id: &cell.id,
                        disabled: None,
                    };
                    content(ui, m, own, &cell.popover, data, out, &mut first);
                });
            if let Some(next) = data.unseen.next
                && more_unseen(ui, data.unseen.count)
            {
                ui.ctx().data_mut(|d| d.insert_temp(scroll_key, next));
                ui.ctx().request_repaint();
            }
        });
    let open = Popup::is_id_open(&ctx, id);
    // egui places the popup by the size it had last frame: a new size takes one more frame to stand above the item
    if open && size(&ctx) != last_size {
        ctx.request_repaint();
    }
    if open
        && !was_open
        && let Some(f) = first
    {
        f.request_focus();
    }
    // Only a popover closed from the keyboard (Escape, Enter on an entry) gives the focus back: after a click the
    // pointer is the user's tool, and a returned focus would paint the item's focus ring.
    if was_open && !open && !ctx.input(|i| i.pointer.any_click()) {
        resp.request_focus();
    }
    open
}

/// The item a popover's content belongs to.
#[derive(Clone, Copy)]
struct Own<'a> {
    id: &'a str,
    disabled: Option<&'a str>,
}

/// What popovers read: the bar's messages and jobs, and the app's own contents by item id.
pub(super) struct Data<'d, 'a> {
    pub messages: &'d Messages,
    pub jobs: &'d [JobView],
    pub contents: &'d mut Contents<'a>,
    /// The message the list scrolls to this frame.
    pub scroll_to: Option<u64>,
    /// What the list found off screen this frame.
    pub unseen: Unseen,
}

/// The warnings and errors of the open list that were never on screen.
#[derive(Default)]
pub(super) struct Unseen {
    pub count: usize,
    /// The one to scroll to: the first below, else the last above.
    pub next: Option<u64>,
}

/// The link under the list that scrolls to what was never on screen; whether it was clicked.
fn more_unseen(ui: &mut Ui, count: usize) -> bool {
    // spirit-level: allow(ui-more-count) every message is in the list above; the link scrolls to it
    let link = ui.link(format!("{count} more not seen"));
    let tip = Tip::new("Not seen").text(
        "Warnings and errors that were not on screen yet: the bar counts them. A click scrolls to the next one",
    );
    tip.show(link).clicked()
}

fn content(
    ui: &mut Ui,
    m: &Metrics,
    own: Own<'_>,
    popover: &Popover,
    data: &mut Data<'_, '_>,
    out: &mut BarOutput,
    first: &mut First,
) {
    match popover {
        Popover::None | Popover::Button { .. } => {}
        Popover::Messages => history(ui, m, data, out, first),
        Popover::Jobs => job_list(ui, m, data.jobs, first),
        Popover::Fold(rows) => fold_list(ui, m, rows, data, out, first),
        Popover::Custom | Popover::Slot => {
            if let Some((_, add)) = data.contents.iter_mut().find(|(id, _)| id == own.id) {
                add(ui);
            } else {
                ui.label(
                    RichText::new(format!("Nothing to show: no content for \"{}\"", own.id))
                        .color(m.tokens.colors.text_muted),
                );
            }
        }
        Popover::Choice { options, selected } => {
            choice_list(ui, own, options, *selected, out, first);
        }
    }
}

/// A choice's options, the selected one marked; a pick reports it and closes the popover. An off choice never
/// gets here: it opens nothing, and in the fold its reason shows instead.
fn choice_list(
    ui: &mut Ui,
    own: Own<'_>,
    options: &[String],
    selected: usize,
    out: &mut BarOutput,
    first: &mut First,
) {
    for (i, option) in options.iter().enumerate() {
        let r = ui.add(egui::Button::selectable(i == selected, option));
        if r.clicked() {
            out.chosen = Some((own.id.to_owned(), i));
            ui.close();
        }
        if i == selected || first.is_none() {
            *first = Some(r);
        }
    }
}

/// Whether a row at `row` can be read in a list that shows `view`: half of it is on screen, or half the view is it.
fn is_on_screen(row: Rect, view: Rect) -> bool {
    let shown = row.intersect(view).height();
    shown > 0.0 && 2.0 * shown >= row.height().min(view.height())
}

/// The session's messages. The rows on screen are seen from now on; the others stay in `data.unseen`.
fn history(
    ui: &mut Ui,
    m: &Metrics,
    data: &mut Data<'_, '_>,
    out: &mut BarOutput,
    first: &mut First,
) {
    let rows = data.messages.history();
    if rows.is_empty() {
        let c = &m.tokens.colors;
        ui.label(RichText::new("No messages in this session.").color(c.text_muted));
    }
    // A popover is measured before it shows: nobody sees those rows.
    let view = ui.is_visible().then(|| ui.clip_rect());
    let mut seen = Vec::new();
    let mut below = None;
    for row in &rows {
        let id = row.version.id;
        let shown = ui.push_id(id, |ui| message(ui, m, row, out, first));
        let rect = shown.response.rect;
        if data.scroll_to == Some(id) {
            ui.scroll_to_rect(rect, Some(Align::Min));
        }
        if !row.unseen {
            continue;
        }
        if view.is_some_and(|view| is_on_screen(rect, view)) {
            seen.push(row.version);
            continue;
        }
        data.unseen.count += 1;
        if rect.center().y < ui.clip_rect().center().y {
            data.unseen.next = Some(id);
        } else {
            below.get_or_insert(id);
        }
    }
    data.unseen.next = below.or(data.unseen.next);
    if !seen.is_empty() {
        data.messages.mark_seen(&seen);
        // The bar drew its counts before the list
        ui.ctx().request_repaint();
    }
}

/// One message with its age, and its action.
fn message(ui: &mut Ui, m: &Metrics, row: &Row, out: &mut BarOutput, first: &mut First) {
    let c = &m.tokens.colors;
    let msg = &row.message;
    ui.horizontal_wrapped(|ui| {
        let age = RichText::new(age_label(row.age)).monospace();
        ui.label(age.color(c.text_muted));
        let color = if msg.tone == Tone::Neutral {
            c.text
        } else {
            msg.tone.ink(&m.tokens)
        };
        ui.label(RichText::new(&msg.text).color(color));
    });
    // The action sits on a line of its own: a link that wraps out of a line of text has a box that spans both.
    if let Some(a) = &msg.action {
        let r = ui.link(&a.label);
        if r.clicked() {
            out.action = Some(a.id.clone());
            ui.close();
        }
        first.get_or_insert(r);
    }
}

fn job_list(ui: &mut Ui, m: &Metrics, jobs: &[JobView], first: &mut First) {
    let c = &m.tokens.colors;
    for j in jobs {
        let row = ui.horizontal_wrapped(|ui| {
            ui.label(&j.name);
            let (r, _) =
                ui.allocate_exact_size(vec2(m.job_bar(), m.tokens.space.s), Sense::hover());
            let mut px = Px::new(m.ppp);
            paint::bar(&mut px, m, r, j.fraction);
            ui.painter().add(Shape::mesh(px.mesh));
            let left = j.eta().unwrap_or_else(|| "time left unknown".to_owned());
            ui.label(RichText::new(left).color(c.text_muted));
            j.no_cancel.is_none().then(|| ui.small_button("Cancel"))
        });
        if let Some(reason) = &j.no_cancel {
            // row.response itself senses nothing (a plain layout group), so egui may pick a stray click-sensing
            // widget elsewhere in the popup as "closer" and suppress its tooltip; a fresh hover-sense widget over
            // the same rect, registered after the row, always wins.
            let hover = ui.interact(
                row.response.rect,
                row.response.id.with("no_cancel"),
                Sense::hover(),
            );
            hover.on_hover_text(reason);
        } else if let Some(cancel) = row.inner {
            if cancel.clicked() {
                j.cancel();
            }
            first.get_or_insert(cancel);
        }
    }
}

/// The folded items, each keeping what it can do: a readout is a line, the messages and the jobs show their own
/// popover's content under their heading.
fn fold_list(
    ui: &mut Ui,
    m: &Metrics,
    rows: &[FoldRow],
    data: &mut Data<'_, '_>,
    out: &mut BarOutput,
    first: &mut First,
) {
    let c = &m.tokens.colors;
    for row in rows {
        let own = Own {
            id: &row.id,
            disabled: row.disabled.as_deref(),
        };
        if let Popover::Button { on } = row.content {
            let button = match on {
                Some(on) => egui::Button::selectable(on, &row.label),
                None => egui::Button::new(&row.label),
            };
            let r = ui.add_enabled(own.disabled.is_none(), button);
            let r = match own.disabled {
                Some(why) => r.on_disabled_hover_text(why),
                None => r,
            };
            if r.clicked() {
                out.clicked = Some(row.id.clone());
                ui.close();
            }
            first.get_or_insert(r);
        } else if matches!(row.content, Popover::None) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&row.label).color(c.text_muted));
                ui.label(RichText::new(&row.value).monospace());
            });
        } else {
            ui.separator();
            ui.label(RichText::new(&row.label).strong());
            if let Some(why) = own.disabled {
                ui.label(RichText::new(why).color(c.text_muted));
            } else {
                content(ui, m, own, &row.content, data, out, first);
            }
            ui.separator();
        }
    }
}

/// The context menu of the bar and of every item on it: the item's own entries first, then the bar's.
pub(super) fn context_menu(
    resp: &Response,
    settings: &mut BarSettings,
    right: &[Item],
    own: Option<&Item>,
) {
    resp.context_menu(|ui| {
        if let Some(it) = own.filter(|i| i.is_readout()) {
            if ui.button(format!("Hide {}", it.name())).clicked() {
                settings.set_shown(&it.id, false);
                ui.close();
            }
            ui.separator();
        }
        ui.label("Readouts");
        for it in right.iter().filter(|i| i.is_readout()) {
            let mut shown = settings.shows(&it.id);
            if ui.check(&mut shown, it.name()).changed() {
                settings.set_shown(&it.id, shown);
            }
        }
        ui.separator();
        ui.label("Progress strip");
        for (v, name) in [
            (ProgressStrip::Vernier, "Vernier"),
            (ProgressStrip::Plain, "Plain line"),
            (ProgressStrip::Off, "Off"),
        ] {
            ui.radio_value(&mut settings.strip, v, name);
        }
    });
}
