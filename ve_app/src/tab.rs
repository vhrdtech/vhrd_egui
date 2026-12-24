//! The tab bar of the tiles (WID-14): the frame header's band, a tab per widget with its LED, icon and title, the
//! active widget's controls at the right ([`crate::tiles`]), so a widget in a tile takes one row of chrome.

use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Color32, CursorIcon, Galley, Id, Layout, Rect, Response, Sense, Stroke, Ui, UiBuilder,
    Vec2, WidgetInfo, WidgetType, pos2, vec2,
};
use ve_dash::{Status, Theme};
use ve_frame::{TitleIcon, header_fill, header_led, title_font};
use ve_theme::segments::{Segment, Segments, picture};
use ve_theme::{Tokens, UiExt as _};

/// Room at each end of a tab.
const PAD: f32 = 8.0;
/// Room the LED takes, with the gap after it.
const LED_W: f32 = 19.0;
/// The gap after the icon.
const ICON_GAP: f32 = 5.0;
/// The close button's box, and the gap before it.
const CLOSE: f32 = 14.0;
const CLOSE_GAP: f32 = 4.0;
/// The least room for a title beside the close button: a narrower tab leaves the button out.
const TITLE_MIN: f32 = 20.0;
/// How thick the active tab's bar on the band's bottom edge is.
const ACTIVE_BAR: f32 = 2.0;

/// The bar's colours, the frame header's: its band and the line under it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BarLook {
    pub(crate) fill: Color32,
    pub(crate) line: Color32,
}

impl BarLook {
    /// From the tokens of `ui`'s theme.
    pub(crate) fn of(ui: &Ui) -> Self {
        let theme = Theme::from_tokens(&Tokens::of_ui(ui));
        Self {
            fill: header_fill(&theme),
            line: theme.border,
        }
    }
}

/// One tab as drawn this frame.
pub(crate) struct Tab<'a> {
    pub(crate) title: &'a str,
    /// The widget's LED and its state in words.
    pub(crate) led: Option<(Status, &'a str)>,
    pub(crate) icon: Option<&'a TitleIcon>,
    /// The owner band's colour and tooltip (CHR-64).
    pub(crate) band: Option<(Color32, &'a str)>,
    pub(crate) active: bool,
    /// The only tab of its bar: drawn as a frame's header, without the active tab's bar.
    pub(crate) alone: bool,
    pub(crate) closable: bool,
    pub(crate) dragged: bool,
    pub(crate) draggable: bool,
}

/// What came of a tab this frame: its response (click, drag, hover) and whether its × was clicked.
pub(crate) struct Drawn {
    pub(crate) response: Response,
    pub(crate) close: bool,
    /// The pointer is on the tab's LED or ×, which has a tooltip of its own: the tab shows none beside it.
    pub(crate) on_part: bool,
    /// The bar was too narrow for the whole title.
    pub(crate) is_cut: bool,
}

/// The title in the room a tab has for it: cut with an ellipsis when it is longer.
fn title_galley(ui: &Ui, title: &str, ink: Color32, room: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(title.to_owned(), title_font(), ink);
    job.wrap = TextWrapping::truncate_at_width(room.max(0.0));
    ui.painter().layout_job(job)
}

/// egui_tiles shows its scroll arrows by the width the tabs had last frame. A tab cut to a strip of another width than
/// before is drawn again at once, so no arrow comes up for a bar that has room for it.
fn settle(ui: &Ui, id: Id, strip: f32, is_cut: bool) {
    let key = id.with("strip");
    let before = ui.data_mut(|data| {
        let before = data.get_temp::<f32>(key);
        data.insert_temp(key, strip);
        before
    });
    if is_cut && before != Some(strip) {
        ui.ctx()
            .request_discard("the room of a tab with a cut title changed");
    }
}

/// Draw `tab` at the cursor of the bar's tab strip, as tall as the bar. It is never wider than the strip: the title is
/// cut, the LED and the icon stay. The × goes once the title would have no room beside it; a middle click still
/// closes it, as the tooltip says.
pub(crate) fn show(ui: &mut Ui, id: Id, tab: &Tab<'_>) -> Drawn {
    let t = Tokens::of_ui(ui);
    let theme = Theme::from_tokens(&t);
    let led_w = if tab.led.is_some() { LED_W } else { 0.0 };
    let icon_w = tab.icon.map_or(0.0, |icon| icon.side() + ICON_GAP);
    let strip = ui.clip_rect().width();
    let bare = PAD + led_w + icon_w + PAD;
    let has_close = tab.closable && strip >= bare + TITLE_MIN + CLOSE_GAP + CLOSE;
    let rest = bare + if has_close { CLOSE_GAP + CLOSE } else { 0.0 };
    let galley = title_galley(ui, tab.title, Color32::PLACEHOLDER, strip - rest);
    let is_cut = galley.elided;
    settle(ui, id, strip, is_cut);
    let width = rest + galley.size().x;
    let (_, rect) = ui.allocate_space(vec2(width, ui.available_height()));
    let sense = if tab.draggable {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let mut response = ui.interact(rect, id, sense);
    if tab.draggable {
        response = response.on_hover_cursor(CursorIcon::Grab);
    }
    let title = tab.title.to_owned();
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), tab.active, &title)
    });
    let mut close = tab.closable && response.clicked_by(egui::PointerButton::Middle);
    let mut on_part = false;
    if !ui.is_rect_visible(rect) || tab.dragged {
        return Drawn {
            response,
            close,
            on_part,
            is_cut,
        };
    }
    let lit = tab.active || response.hovered();
    if response.hovered() && !tab.active {
        ui.painter().rect_filled(rect, 0.0, t.colors.hover);
    }
    if let Some((color, why)) = tab.band {
        ve_frame::paint_band(ui, id, rect, color, why);
    }
    if tab.active && !tab.alone {
        let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - ACTIVE_BAR), rect.max);
        ui.painter().rect_filled(bar, 0.0, t.colors.primary);
    }
    let mut x = rect.left() + PAD;
    if let Some((status, why)) = tab.led {
        let led = Rect::from_min_max(pos2(x, rect.top()), pos2(x + LED_W, rect.bottom()));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(led)
                .layout(Layout::left_to_right(Align::Center)),
        );
        on_part = header_led(&mut child, &theme, status, why).hovered();
        x += LED_W;
    }
    let ink = if lit { theme.text } else { theme.text_muted };
    if let Some(icon) = tab.icon {
        let side = Vec2::splat(icon.side());
        let centre = pos2(x + side.x * 0.5, rect.center().y);
        icon.paint(ui, Rect::from_center_size(centre, side), ink);
        x += icon_w;
    }
    let y = rect.center().y - galley.size().y * 0.5;
    ui.painter().galley(pos2(x, y), galley, ink);
    if has_close {
        let at = Rect::from_center_size(
            pos2(rect.right() - PAD - CLOSE * 0.5, rect.center().y),
            vec2(CLOSE, CLOSE),
        );
        let r = ui
            .interact(at, id.with("close"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Close");
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), "Close"));
        if r.hovered() {
            ui.painter().rect_filled(at, t.radius.s, t.colors.hover);
        }
        let ink = if r.hovered() || lit {
            theme.text
        } else {
            theme.text_muted
        };
        let x = at.shrink(4.0);
        let stroke = Stroke::new(1.25, ink);
        ui.painter()
            .line_segment([x.left_top(), x.right_bottom()], stroke);
        ui.painter()
            .line_segment([x.right_top(), x.left_bottom()], stroke);
        on_part |= r.hovered();
        close |= r.clicked();
    }
    Drawn {
        response,
        close,
        on_part,
        is_cut,
    }
}

/// The tab's tooltip: `says`, what the widget tells of itself, a line each, then `drag`, what the pointer does here,
/// as a quiet last line.
pub(crate) fn hover(response: Response, says: &[&str], drag: &str) -> Response {
    response.on_hover_ui(|ui| {
        for line in says {
            ui.label(*line);
        }
        if says.is_empty() {
            ui.label(drag);
        } else {
            ui.muted_label(drag);
        }
    })
}

/// What follows the pointer while a tab is dragged: its title on a raised card.
pub(crate) fn drag_preview(ui: &mut Ui, title: &str) {
    let t = Tokens::of_ui(ui);
    egui::Frame::popup(ui.style())
        .fill(t.colors.surface_raised.gamma_multiply(0.85))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(title).font(title_font()));
        });
}

/// The ➕ at the bar's right end: a menu of the widgets and views to open as a new tab here.
/// `alone` where no widget's controls stand left of it: it draws the line there itself.
pub(crate) fn add_button(ui: &mut Ui, alone: bool, menu: impl FnOnce(&mut Ui)) {
    let add = Segment::picture(
        picture::PLUS,
        "Open a widget here",
        "Open a widget as a new tab here",
    );
    let mut control = Segments::new("add")
        .menus([((), add)])
        .in_bar(ui.available_height());
    if alone {
        control = control.left_line();
    }
    let shown = control.show(ui);
    if let Some(r) = shown.segment(&()) {
        egui::Popup::menu(r).show(menu);
    }
}
