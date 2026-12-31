//! The axes on screen: where their parts are for an app, the whole of a cut name, the tags at the pointer.

use egui::{FontId, Painter, Pos2, Rect, Response};
use ve_chart::{AxisPart, AxisSide, NameRoom, Run};
use ve_ruler_ui::TagLook;
use ve_theme::Tokens;

use super::{ChartView, FONT, Frame, canvas};
use crate::painter::Fonts;

/// The room between the text of a tag and its ends, in points.
const TAG_PAD: f32 = 5.0;

/// Where the parts of an axis are on screen, for a button over its name or a menu at its numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct AxisSpot {
    /// Its pane.
    pub pane: usize,
    /// Which axis it is.
    pub of: AxisPart,
    /// Its name, with the room of [`ChartView::set_name_room`] about it. `None` where the chart is too small for names.
    pub name: Option<Rect>,
    /// Where its numbers stand.
    pub numbers: Rect,
    /// The whole name with its unit: `view.scene().text(spot.whole)`.
    pub whole: Run,
    /// Whether the name is drawn shorter than it is, or not at all.
    pub is_cut: bool,
    /// Whether there is no axis, only the room of [`NameRoom::free_right`].
    pub is_free: bool,
}

/// The tags of the axes at the pointer, kept from frame to frame.
#[derive(Default)]
pub(super) struct Tags {
    all: Vec<(Rect, String)>,
    used: usize,
    /// Where they point, in the chart.
    at: Option<[f32; 2]>,
}

impl ChartView {
    /// Where each axis is on screen, in the frame shown last: ask after [`Self::show`], in the same frame.
    pub fn axes(&self) -> impl Iterator<Item = AxisSpot> + '_ {
        let off = self.origin.to_vec2();
        let on_screen =
            move |r: &ve_chart::Rect| Rect::from_min_max(r.min.into(), r.max.into()).translate(off);
        self.layout.scene().axes().iter().map(move |a| AxisSpot {
            pane: a.pane,
            of: a.of,
            name: a.name.as_ref().map(on_screen),
            numbers: on_screen(&a.numbers),
            whole: a.whole,
            is_cut: a.is_cut,
            is_free: a.is_free,
        })
    }

    /// Keeps room beside the names of the axes, for a mark or a sign of a menu that the app puts there.
    pub fn set_name_room(&mut self, room: NameRoom) {
        self.name_room = room;
    }

    /// The axis whose name is at `at`, a place in the chart.
    pub(super) fn named_at(&self, at: [f32; 2]) -> Option<(usize, AxisSide)> {
        let axes = self.layout.scene().axes().iter();
        let mut named = axes.filter(|a| !a.is_free && a.name.is_some_and(|n| n.holds(at)));
        named.find_map(|a| match a.of {
            AxisPart::Axis(side) | AxisPart::Second(side) => Some((a.pane, side)),
            _ => None,
        })
    }

    /// The whole of a name that is cut, in a tooltip over it; over the numbers where there is no room for a name.
    pub(super) fn whole_name(&self, response: &Response, frame: Frame<'_>) {
        let Some(at) = response.hover_pos().filter(|_| self.held.is_none()) else {
            return;
        };
        let at = frame.to_chart(at);
        let scene = self.layout.scene();
        let cut = scene.axes().iter().filter(|a| a.is_cut);
        let place = |a: &ve_chart::AxisPlace| a.name.unwrap_or(a.numbers);
        if let Some(axis) = cut.into_iter().find(|a| place(a).holds(at)) {
            let over = response.clone().with_new_rect(frame.rect_of(&place(axis)));
            over.on_hover_text(scene.text(axis.whole));
        }
    }

    /// Lays out the tags for the pointer, or for the mark that the keyboard reads.
    pub(super) fn point_axes(&mut self, response: &Response, frame: Frame<'_>) {
        self.tags.used = 0;
        let by_keys = self.reading.filter(|r| r.by_keys).map(|r| r.hit.at);
        let hover = response.hover_pos().map(|p| frame.to_chart(p));
        self.tags.at = by_keys.or(hover).filter(|_| self.held.is_none());
        let Some(at) = self.tags.at else { return };
        let fonts = Fonts(&response.ctx);
        let canvas = canvas(frame.rect, &fonts, &self.words.0);
        for axis in self.layout.scene().axes() {
            if self.tags.used == self.tags.all.len() {
                self.tags.all.push((Rect::NOTHING, String::new()));
            }
            let (place, text) = &mut self.tags.all[self.tags.used];
            if let Some(rect) = self.layout.tag((frame.chart, &canvas), axis, at, text) {
                *place = frame.rect_of(&rect);
                self.tags.used += 1;
            }
        }
    }

    /// Where the tags are on screen.
    pub(super) fn tagged(&self) -> &[(Rect, String)] {
        &self.tags.all[..self.tags.used]
    }

    /// Where the tags point on screen.
    pub(super) fn tagged_at(&self, frame: Frame<'_>) -> Option<Pos2> {
        self.tags.at.map(|at| frame.to_screen(at))
    }

    /// The tags over the numbers, turned round so that they are told from them.
    pub(super) fn paint_tags(&self, painter: &Painter, tokens: &Tokens) {
        let font = FontId::proportional(FONT);
        let look = TagLook {
            ground: tokens.colors.text,
            ink: tokens.colors.bg,
            dim: tokens.colors.bg,
            font: font.clone(),
            beside_font: font,
            pad: TAG_PAD,
        };
        for (rect, text) in self.tagged() {
            ve_ruler_ui::tag(painter, *rect, &look, (text, None), false);
        }
    }
}
