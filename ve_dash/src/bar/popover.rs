//! The popovers an item opens and the bar's context menu.

use egui::{Key, Popup, RectAlign, Response, RichText, Sense, Shape, Ui, vec2};
use ve_theme::Tone;

use super::cells::{Cell, FoldRow, Metrics, Popover};
use super::draw::Px;
use super::item::Item;
use super::track::{JobView, Messages, eta_text};
use super::{BarOutput, BarSettings, ProgressStrip, paint};
use crate::sparkline::age_label;

/// Below this progress no time left is shown: the estimate would be noise.
const ETA_MIN_FRACTION: f32 = 0.02;

/// The first widget in a popover that can be used (a link, a button): where the keyboard focus goes when the
/// popover opens, so Tab then moves inside it.
type First = Option<Response>;

/// Open the item's popover when it is clicked (or Enter is pressed on it). The popover is no wider than the
/// window; the keyboard focus goes into it when it opens and comes back to the item when Escape closes it.
pub(super) fn show(
    m: &Metrics,
    resp: &Response,
    cell: &Cell,
    messages: &Messages,
    jobs: &[JobView],
    out: &mut BarOutput,
) {
    if matches!(cell.popover, Popover::None) {
        return;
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
    Popup::from_toggle_button_response(resp)
        .id(id)
        .align(RectAlign::TOP_START)
        .width(width)
        .show(|ui| {
            ui.set_width(width);
            egui::ScrollArea::vertical()
                .max_height(room)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    content(ui, m, &cell.popover, messages, jobs, out, &mut first);
                });
        });
    let open = Popup::is_id_open(&ctx, id);
    if open
        && !was_open
        && let Some(f) = first
    {
        f.request_focus();
    }
    if was_open && !open && ctx.input(|i| i.key_pressed(Key::Escape)) {
        resp.request_focus();
    }
}

fn content(
    ui: &mut Ui,
    m: &Metrics,
    popover: &Popover,
    messages: &Messages,
    jobs: &[JobView],
    out: &mut BarOutput,
    first: &mut First,
) {
    match popover {
        Popover::None => {}
        Popover::Messages => history(ui, m, messages, out, first),
        Popover::Jobs => job_list(ui, m, jobs, first),
        Popover::Fold(rows) => fold_list(ui, m, rows, messages, jobs, out, first),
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
            }
            first.get_or_insert(r);
        }
    }
}

fn job_list(ui: &mut Ui, m: &Metrics, jobs: &[JobView], first: &mut First) {
    let c = &m.tokens.colors;
    for j in jobs {
        ui.horizontal_wrapped(|ui| {
            ui.label(&j.name);
            let (r, _) =
                ui.allocate_exact_size(vec2(m.job_bar(), m.tokens.space.s), Sense::hover());
            let mut px = Px::new(m.ppp);
            paint::bar(&mut px, m, r, j.fraction);
            ui.painter().add(Shape::mesh(px.mesh));
            let left = match j.fraction {
                Some(f) if f > ETA_MIN_FRACTION && j.elapsed > 0.0 => {
                    eta_text(j.elapsed * (1.0 - f) / f)
                }
                _ => "time left unknown".to_owned(),
            };
            ui.label(RichText::new(left).color(c.text_muted));
            let cancel = ui.small_button("Cancel");
            if cancel.clicked() {
                j.cancel();
            }
            first.get_or_insert(cancel);
        });
    }
}

/// The folded items, each keeping what it can do: a readout is a line, the messages and the jobs show their own
/// popover's content under their heading.
fn fold_list(
    ui: &mut Ui,
    m: &Metrics,
    rows: &[FoldRow],
    messages: &Messages,
    jobs: &[JobView],
    out: &mut BarOutput,
    first: &mut First,
) {
    let c = &m.tokens.colors;
    for row in rows {
        if matches!(row.content, Popover::None) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&row.label).color(c.text_muted));
                ui.label(RichText::new(&row.value).monospace());
            });
        } else {
            ui.separator();
            ui.label(RichText::new(&row.label).strong());
            content(ui, m, &row.content, messages, jobs, out, first);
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
            if ui.checkbox(&mut shown, it.name()).changed() {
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
