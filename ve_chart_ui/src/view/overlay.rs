//! What lies over a chart: the mark that is read, a linked moment, a box, the cards.

use egui::accesskit::Role as Reads;
use egui::{
    Area, Color32, Frame as Border, Order, Painter, Rect, Response, Role, Stroke, StrokeKind,
    Tooltip, Ui, Vec2, WidgetInfo,
};
use ve_chart::{AxisSide, Chart, Hit, Reading, Side, describe, mark_at, read};
use ve_i18n::t;
use ve_theme::Tokens;
use ve_theme::icons::ph;
use ve_theme::menu::{IconButton, Picture};

use super::{ChartView, Frame, Held, ICON};
use crate::card::Card;

/// How long the pointer rests before the first card, in seconds.
pub(super) const CARD_DELAY: f64 = 0.15;
/// The radius of the ring about a mark, in points.
const RING: f32 = 5.0;
/// Between a mark and its card, in points.
const GAP: f32 = 12.0;

impl ChartView {
    pub(super) fn overlays(&self, painter: &Painter, tokens: &Tokens, frame: Frame<'_>) {
        let ink = tokens.colors.text;
        let hair = Stroke::new(tokens.stroke.thin, tokens.colors.text_muted);
        if let Some(x) = self.link_x {
            self.moment(
                painter,
                frame,
                (0, x),
                (Stroke::new(tokens.stroke.medium, ink), true),
            );
        }
        if let Some(at) = self.tagged_at(frame)
            && let Some((pane, [x, _])) = self.values_at(frame.to_chart(at))
        {
            self.moment(painter, frame, (pane, x), (hair, false));
            let area = &self.layout.scene().panes()[pane];
            if matches!(area.place, ve_chart::Place::Xy { .. }) {
                painter.hline(frame.rect_of(&area.rect).x_range(), at.y, hair);
            }
        }
        for hit in self.pins.iter().chain(self.reading.iter().map(|r| &r.hit)) {
            if let Some(at) = self.place_of(frame.chart, hit) {
                ring(painter, frame.to_screen(at), ink, tokens.colors.bg);
            }
        }
        let to = painter.ctx().input(|i| i.pointer.latest_pos());
        if let (Some(Held::Box { from, pane, .. }), Some(to)) = (self.held, to)
            && let Some(area) = self.layout.scene().panes().get(pane)
        {
            let drawn = self.box_between([from, to], frame.rect_of(&area.rect));
            painter.rect(drawn, 0.0, tokens.colors.wash, hair, StrokeKind::Inside);
        }
    }

    /// The value `x` of the axis across of `pane`, in every pane that has this axis. `with_marks` rings what each
    /// layer has there.
    fn moment(
        &self,
        painter: &Painter,
        frame: Frame<'_>,
        (pane, x): (usize, f64),
        (stroke, with_marks): (Stroke, bool),
    ) {
        let axis = |pane| frame.chart.axis(pane, AxisSide::Across);
        let Some(own) = axis(pane) else { return };
        for (i, area) in self.layout.scene().panes().iter().enumerate() {
            let ve_chart::Place::Xy { x: across, .. } = &area.place else {
                continue;
            };
            if !axis(i).is_some_and(|a| std::ptr::eq(a, own)) {
                continue;
            }
            let rect = frame.rect_of(&area.rect);
            let Some(px) = across.px(x).map(|px| rect_x(frame, px)) else {
                continue;
            };
            if !rect.x_range().contains(px) {
                continue;
            }
            painter.vline(px, rect.y_range(), stroke);
            if !with_marks {
                continue;
            }
            for layer in &frame.chart.panes[i].layers {
                let Some(Reading::Point { values, .. }) = read(layer, x) else {
                    continue;
                };
                let at = area
                    .place
                    .px(layer.side, [values[0], values[1] + layer.lift]);
                let at = at.map(|p| frame.to_screen(p.map(|v| v as f32)));
                if let Some(at) = at.filter(|p| rect.contains(*p)) {
                    ring(
                        painter,
                        at,
                        stroke.color,
                        painter.ctx().global_style().visuals.panel_fill,
                    );
                }
            }
        }
    }

    /// Where a mark is now, if it is in its pane.
    fn place_of(&self, chart: &Chart, hit: &Hit) -> Option<[f32; 2]> {
        let scene = self.layout.scene();
        let area = scene.panes().get(hit.pane)?;
        let at = match hit.row {
            Some(row) => mark_at(chart, scene, [hit.pane, hit.layer], row)?.at,
            None => {
                let layer = chart.panes.get(hit.pane)?.layers.get(hit.layer);
                let side = layer.map_or(Side::Left, |l| l.side);
                area.place.px(side, hit.values)?.map(|v| v as f32)
            }
        };
        area.rect.grown(1.0).holds(at).then_some(at)
    }

    /// The card at the mark that is read, and the pinned ones.
    pub(super) fn cards(
        &mut self,
        ui: &Ui,
        frame: Frame<'_>,
        fill: &mut impl FnMut(&Hit, &mut Card),
    ) {
        let mut card = |hit: &Hit, words: &ve_chart::Words| {
            let mut card = Card::of(frame.chart, hit, words);
            fill(hit, &mut card);
            card
        };
        let mut gone = None;
        for (i, pin) in self.pins.iter().enumerate() {
            let Some(at) = self.place_of(frame.chart, pin) else {
                continue;
            };
            let card = card(pin, &self.words.0);
            let id = self.id.with(("pin", pin.pane, pin.layer, pin.row));
            let area = Area::new(id)
                .order(Order::Middle)
                .fixed_pos(frame.to_screen(at) + Vec2::splat(GAP))
                .constrain_to(ui.ctx().content_rect());
            area.show(ui.ctx(), |ui| {
                border(ui).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| card.ui(ui, true));
                        let cross = Picture::icon(ph::X, Vec2::splat(ICON));
                        if ui.add(IconButton::new(cross, t!("unpin"))).clicked() {
                            gone = Some(i);
                        }
                    });
                });
            });
        }
        if let Some(i) = gone {
            self.pins.remove(i);
        }
        let Some(r) = self.reading else { return };
        let left = r.since + CARD_DELAY - ui.input(|i| i.time);
        if !r.by_keys && left > 0.0 {
            let wait = std::time::Duration::from_secs_f64(left);
            ui.ctx().request_repaint_after(wait);
            return;
        }
        if self
            .pins
            .iter()
            .any(|p| (p.pane, p.layer, p.row) == (r.hit.pane, r.hit.layer, r.hit.row))
        {
            return;
        }
        let card = card(&r.hit, &self.words.0);
        let anchor = Rect::from_center_size(frame.to_screen(r.hit.at), Vec2::splat(2.0 * RING));
        let mut tooltip = Tooltip::always_open(
            ui.ctx().clone(),
            ui.layer_id(),
            self.id.with("card"),
            anchor,
        )
        .gap(GAP - RING);
        tooltip.popup = tooltip
            .popup
            .frame(border(ui))
            .align(egui::RectAlign::RIGHT_START);
        tooltip.show(|ui| card.ui(ui, false));
    }

    /// The chart for a reader who cannot see it.
    pub(super) fn describe(
        &self,
        ui: &Ui,
        response: &Response,
        chart: &Chart,
        fill: &mut impl FnMut(&Hit, &mut Card),
    ) {
        let label = || {
            let named = [&self.name, &self.title]
                .into_iter()
                .find(|n| !n.is_empty());
            named.cloned().unwrap_or_else(|| t!("chart"))
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Unknown, true, label()));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(Reads::GraphicsDocument);
            node.set_label(label());
            node.set_description(describe(chart));
            if let Some(r) = &self.reading {
                let mut card = Card::of(chart, &r.hit, &self.words.0);
                fill(&r.hit, &mut card);
                node.set_value(card.text());
            }
        });
    }
}

fn rect_x(frame: Frame<'_>, px: f64) -> f32 {
    frame.to_screen([px as f32, 0.0]).x
}

fn ring(painter: &Painter, at: egui::Pos2, ink: Color32, ground: Color32) {
    painter.circle_stroke(at, RING, Stroke::new(3.5, ground));
    painter.circle_stroke(at, RING, Stroke::new(1.5, ink));
}

/// The frame of a card.
fn border(ui: &Ui) -> Border {
    let tokens = Tokens::of_ui(ui);
    Border::popup(ui.style())
        .inner_margin(egui::Margin::symmetric(9, 6))
        .corner_radius(tokens.radius.s)
        .stroke(Stroke::new(tokens.stroke.thin, tokens.colors.line_strong))
}
