//! [`SideTabs`] (THM-57): tabs down the side of a panel that keeps one size.

use egui::{Align2, Rect, ScrollArea, Sense, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};

use super::look::Look;
use super::panel::SIDE;
use super::picture::Picture;
use super::say::{Say, says};
use crate::UiExt as _;

/// Width of a panel with [`SideTabs`], points.
pub const TABBED_WIDTH: f32 = 372.0;
/// Height of the tabs and the page beside them, points: seven rows and a group's line.
const HEIGHT: f32 = 218.0;
const COLUMN: f32 = 62.0;
/// Around the tabs, points.
const COLUMN_PAD: f32 = 4.0;
const TAB_HEIGHT: f32 = 41.0;
const TAB_GAP: f32 = 2.0;
/// Between a tab's picture and its name, points.
const NAME_GAP: f32 = 3.0;
/// Above and below the page, points.
const PAGE_PAD: f32 = 6.0;

/// One tab: a picture over a name.
#[must_use = "add it with SideTabs::tab"]
pub struct SideTab<T> {
    value: T,
    name: String,
    picture: Picture,
    say: Say,
}

impl<T> SideTab<T> {
    /// The tab that shows `value`, called `name`.
    pub fn new(value: T, picture: Picture, name: impl Into<String>) -> Self {
        Self {
            value,
            name: name.into(),
            picture,
            say: Say::default(),
        }
    }

    says!();
}

/// A page beside a column of tabs. The height is the same whatever the page holds, so the panel never jumps when the
/// tab changes; a page that needs more scrolls. A tab that has nothing here stays, off, and says why.
///
/// ```ignore
/// menu_panel(ui, TABBED_WIDTH, |ui| {
///     SideTabs::new(&mut tab)
///         .tab(SideTab::new(Tab::Look, look, "Look"))
///         .tab(SideTab::new(Tab::Numbers, digits, "Numbers").disabled_because(no_numbers))
///         .show(ui, |ui, tab| page(ui, *tab));
/// });
/// ```
#[must_use = "call .show()"]
pub struct SideTabs<'a, T> {
    tab: &'a mut T,
    tabs: Vec<SideTab<T>>,
    height: f32,
}

impl<'a, T: PartialEq + Clone> SideTabs<'a, T> {
    /// Tabs on `tab`, the one shown.
    pub fn new(tab: &'a mut T) -> Self {
        Self {
            tab,
            tabs: Vec::new(),
            height: HEIGHT,
        }
    }

    /// Adds a tab.
    pub fn tab(mut self, tab: SideTab<T>) -> Self {
        self.tabs.push(tab);
        self
    }

    /// The height in points; the tabs themselves are its least.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Draws the tabs and, beside them, the page `add` draws for the one shown. While that one is off, the page gives
    /// its reason instead.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui, &T) -> R) -> Option<R> {
        let look = Look::of(ui);
        let least = self.tabs.len() as f32 * (TAB_HEIGHT + TAB_GAP) - TAB_GAP + 2.0 * COLUMN_PAD;
        let size = vec2(ui.available_width(), self.height.max(least));
        let (id, rect) = ui.allocate_space(size);
        let mut off = None;
        for (i, tab) in self.tabs.into_iter().enumerate() {
            let min = rect.min + vec2(COLUMN_PAD, COLUMN_PAD + i as f32 * (TAB_HEIGHT + TAB_GAP));
            let at = Rect::from_min_size(min, vec2(COLUMN - 2.0 * COLUMN_PAD, TAB_HEIGHT));
            if show_tab(ui, &look, &tab, at, (id.with(i), *self.tab == tab.value)) {
                *self.tab = tab.value.clone();
            }
            if *self.tab == tab.value {
                off = tab.say.off;
            }
        }
        let x = rect.left() + COLUMN;
        ui.painter().vline(x, rect.y_range(), look.thin(look.line));
        let y = rect.bottom() - look.tokens.stroke.thin * 0.5;
        ui.painter().hline(rect.x_range(), y, look.thin(look.line));
        let page = Rect::from_min_max(
            pos2(x + SIDE, rect.top() + PAGE_PAD),
            rect.max - vec2(SIDE, PAGE_PAD),
        );
        let mut page = ui.new_child(UiBuilder::new().id_salt("page").max_rect(page));
        if let Some(why) = off {
            page.muted_label(why);
            return None;
        }
        let shown = ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut page, |ui| add(ui, self.tab));
        Some(shown.inner)
    }
}

/// Draws one tab; true when it was picked.
fn show_tab<T>(
    ui: &Ui,
    look: &Look,
    tab: &SideTab<T>,
    rect: Rect,
    (id, shown): (egui::Id, bool),
) -> bool {
    let part = tab.say.place(ui, rect, id, Sense::click());
    let radius = look.tokens.radius.m;
    let p = &part.painter;
    if shown {
        p.rect_filled(rect, radius, look.wash);
        let bar = Rect::from_min_size(rect.min, vec2(look.edge_width(), rect.height()));
        p.rect_filled(bar, 0.0, look.primary);
    } else if part.hot() {
        p.rect_filled(rect, radius, look.raised);
    }
    let ink = if shown || part.hot() {
        look.ink
    } else {
        look.muted
    };
    let picture = tab.picture.size();
    let font = look.tokens.type_scale.small;
    let top = rect.center().y - (picture.y + NAME_GAP + font.line_height) * 0.5;
    let at = Rect::from_min_size(pos2(rect.center().x - picture.x * 0.5, top), picture);
    tab.picture.paint(p, &look.tokens, at, ink);
    p.text(
        pos2(rect.center().x, at.bottom() + NAME_GAP),
        Align2::CENTER_TOP,
        &tab.name,
        font.font_id(),
        ink,
    );
    look.focus_ring(p, rect, radius, &part.r);
    part.r.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, part.on, shown, &tab.name)
    });
    let clicked = part.r.clicked() && part.on;
    tab.say.on(part.r, &tab.name);
    clicked
}
