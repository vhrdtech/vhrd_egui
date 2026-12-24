//! The popovers an item opens and the bar's context menu.

use egui::{
    AreaState, Popup, PopupCloseBehavior, RectAlign, Response, RichText, Sense, Shape, Ui, vec2,
};
use ve_theme::Tone;
use ve_theme::UiExt;

use super::cells::{Cell, FoldRow, Metrics, Popover};
use super::draw::Px;
use super::item::Item;
use super::track::{JobView, Messages};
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
        Popover::Messages => history(ui, m, data.messages, out, first),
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

fn history(ui: &mut Ui, m: &Metrics, messages: &Messages, out: &mut BarOutput, first: &mut First) {
    let c = &m.tokens.colors;
    let history = messages.history();
    if history.is_empty() {
        ui.label(RichText::new("No messages in this session.").color(c.text_muted));
    }
    for (msg, age) in &history {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(age_label(*age))
                    .monospace()
                    .color(c.text_muted),
            );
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
