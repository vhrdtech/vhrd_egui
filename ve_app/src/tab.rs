//! The tab bar of the tiles (WID-14): the frame header's band, a tab per widget with its LED and title, the
//! active widget's controls at the right ([`crate::tiles`]), so a widget in a tile takes one row of chrome.

use egui::{
    Align, Color32, CursorIcon, Id, Layout, Rect, Response, Sense, Stroke, Ui, UiBuilder,
    WidgetInfo, WidgetType, pos2, vec2,
};
use ve_dash::{Status, Theme};
use ve_frame::{header_fill, header_led, title_font};
use ve_theme::Tokens;
use ve_theme::segments::{Segment, Segments, picture};

/// Room at each end of a tab.
const PAD: f32 = 8.0;
/// Room the LED takes, with the gap after it.
const LED_W: f32 = 19.0;
/// The close button's box, and the gap before it.
const CLOSE: f32 = 14.0;
const CLOSE_GAP: f32 = 4.0;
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
}

/// Draw `tab` at the cursor of the bar's tab strip, as tall as the bar.
pub(crate) fn show(ui: &mut Ui, id: Id, tab: &Tab<'_>) -> Drawn {
    let t = Tokens::of_ui(ui);
    let theme = Theme::from_tokens(&t);
    let galley = ui
        .painter()
        .layout_no_wrap(tab.title.to_owned(), title_font(), theme.text);
    let led_w = if tab.led.is_some() { LED_W } else { 0.0 };
    let close_w = if tab.closable { CLOSE_GAP + CLOSE } else { 0.0 };
    let width = PAD + led_w + galley.size().x + close_w + PAD;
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
    let (mut close, mut on_part) = (false, false);
    if !ui.is_rect_visible(rect) || tab.dragged {
        return Drawn {
            response,
            close,
            on_part,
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
    let y = rect.center().y - galley.size().y * 0.5;
    ui.painter().galley(pos2(x, y), galley, ink);
    if tab.closable {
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
        close = r.clicked() || response.clicked_by(egui::PointerButton::Middle);
    }
    Drawn {
        response,
        close,
        on_part,
    }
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
