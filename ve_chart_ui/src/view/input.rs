//! What a person does: the wheel, drags and the keyboard.

use egui::{
    CursorIcon, Event, EventFilter, Key, Modifiers, PointerButton, Pos2, Rangef, Rect, Response, Ui,
};
use ve_chart::{
    AxisSide, Chart, Hit, Mark, Place, Rule, Side, Way, hit, mark_at, next_fault, next_peak, start,
    step,
};

use super::{Boxed, ChartView, Drag, Frame, Held, Moved, Read};
use crate::turn::{ChartTurn, StripTurn};

/// How near the pointer must be to a mark to read it, in points.
const REACH: f32 = 20.0;
/// How near to a rule it takes it, in points.
const RULE_REACH: f32 = 5.0;
/// A box smaller than this was a click, in points.
const BOX_MIN: f32 = 5.0;
/// How far an axis is dragged by its numbers for a zoom by e, in points.
const DRAG_PER_E: f32 = 100.0;
/// What a key zooms by.
const KEY_ZOOM: f64 = 1.25;
/// How far a longer step of the reading goes, in points.
const LONG_STEP: f32 = 24.0;

impl ChartView {
    /// The pointer over the last frame's chart. Gives the box that was drawn and the layer that is moved.
    pub(super) fn point(
        &mut self,
        ui: &Ui,
        response: &Response,
        frame: Frame<'_>,
    ) -> (Option<Boxed>, Option<Moved>) {
        // from the press on, so that Esc gives up a box that was only just begun
        if response.is_pointer_button_down_on() || response.clicked() {
            response.request_focus();
        }
        if response.double_clicked() {
            let strip = response
                .interact_pointer_pos()
                .and_then(|at| self.strip_at(frame.to_chart(at)));
            match strip {
                Some((pane, side)) => {
                    self.has_moved |= self.view.part(frame.chart, pane, side).is_some();
                    self.view.show(frame.chart, pane, side, None);
                }
                None => self.show_whole(),
            }
        }
        // also where a widget of the app lies over the chart, such as a handle
        let at = ui.input(|i| i.pointer.latest_pos());
        if let Some(at) = at.filter(|_| response.contains_pointer()) {
            self.turn(ui, frame, (response, at));
        }
        self.follow_motion(ui, response, frame);
        if let Some(at) = response.hover_pos() {
            self.point_out(ui, frame, at);
        }
        self.drag(ui, response, frame)
    }

    fn turn(&mut self, ui: &Ui, frame: Frame<'_>, (response, at): (&Response, Pos2)) {
        let id = response.id.with("wheel");
        let at = frame.to_chart(at);
        let (pane, sides, zoom, pan) = if let Some((pane, side)) = self.strip_at(at) {
            let StripTurn { along_px, zoom } = StripTurn::take(ui, id, self.keys.1);
            let pan = match side {
                AxisSide::Across => [-along_px, 0.0],
                AxisSide::Up | AxisSide::Right => [0.0, along_px],
            };
            (pane, only(side), zoom, pan)
        } else if let Some(pane) = self.pane_at(at) {
            let turn = ChartTurn::take(ui, id, self.keys.0, self.does_wheel_move_up);
            let pan = [-turn.across_px, -turn.down_px];
            (pane, self.zooms, turn.zoom, pan)
        } else {
            return;
        };
        if zoom != 1.0 {
            let what = (sides, at);
            self.has_moved |= self.view.zoom(frame.chart, &self.layout, pane, what, zoom);
        }
        if pan != [0.0; 2] {
            self.has_moved |= self.view.pan(frame.chart, &self.layout, pane, pan);
        }
    }

    /// The pointer's shape says what it can take.
    fn point_out(&self, ui: &Ui, frame: Frame<'_>, at: Pos2) {
        let at = frame.to_chart(at);
        let across = match self.held {
            Some(Held::Rule { at, .. }) => self.is_upright(frame.chart, at),
            Some(Held::Axis(_, side)) => Some(side == AxisSide::Across),
            Some(Held::Pane(_) | Held::Box { .. }) => None,
            None => match self.rule_at(frame.chart, at) {
                Some((layer, _)) => self.is_upright(frame.chart, layer),
                None => self.strip_at(at).map(|(_, side)| side == AxisSide::Across),
            },
        };
        if let Some(is_across) = across {
            ui.ctx().set_cursor_icon(if is_across {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::ResizeVertical
            });
        }
    }

    /// Whether the rule `[pane, layer]` stands upright and so moves across.
    fn is_upright(&self, chart: &Chart, [pane, layer]: [usize; 2]) -> Option<bool> {
        match chart.panes.get(pane)?.layers.get(layer)?.mark {
            Mark::Rule(rule) => Some(matches!(rule, Rule::X(_))),
            _ => None,
        }
    }

    /// What the pointer holds: a rule, the numbers of an axis, a box or the chart.
    fn drag(
        &mut self,
        ui: &Ui,
        response: &Response,
        frame: Frame<'_>,
    ) -> (Option<Boxed>, Option<Moved>) {
        let pressed = ui.input(|i| {
            i.events.iter().rev().find_map(|e| match e {
                Event::PointerButton {
                    pressed: true,
                    modifiers,
                    ..
                } => Some(*modifiers),
                _ => None,
            })
        });
        self.pressed_with = pressed.unwrap_or(self.pressed_with);
        if response.drag_started() {
            let from = ui.input(|i| i.pointer.press_origin());
            let is_first = response.drag_started_by(PointerButton::Primary);
            self.held = from.and_then(|from| self.taken(frame, from, is_first));
        }
        let Some(held) = self.held else {
            return (None, None);
        };
        if response.dragged() {
            let by = response.drag_delta();
            match held {
                Held::Pane(pane) if by != egui::Vec2::ZERO => {
                    self.has_moved |= self.view.pan(frame.chart, &self.layout, pane, by.into());
                }
                Held::Axis(pane, side) => self.stretch(frame, (pane, side), by),
                Held::Rule { .. } => return (None, self.moved(response, frame, held, false)),
                Held::Pane(_) | Held::Box { .. } => {}
            }
            return (None, None);
        }
        self.held = None;
        if !response.drag_stopped() {
            return (None, None);
        }
        // egui ends a drag at Esc, which here gives the box up
        let is_given_up = ui.input(|i| i.key_pressed(Key::Escape));
        let boxed = if is_given_up {
            None
        } else {
            self.boxed(response, frame, held)
        };
        (boxed, self.moved(response, frame, held, true))
    }

    /// What a press at `from` takes, with the first button or another.
    fn taken(&self, frame: Frame<'_>, from: Pos2, is_first: bool) -> Option<Held> {
        let at = frame.to_chart(from);
        if !is_first {
            return self.pane_at(at).map(Held::Pane);
        }
        if let Some((layer, off)) = self.rule_at(frame.chart, at) {
            return Some(Held::Rule { at: layer, off });
        }
        if let Some((pane, side)) = self.strip_at(at) {
            return Some(Held::Axis(pane, side));
        }
        let pane = self.pane_at(at)?;
        let held = self.pressed_with;
        if self.drag == Drag::Pan && !held.shift {
            return Some(Held::Pane(pane));
        }
        let adds = held.command;
        Some(Held::Box { from, pane, adds })
    }

    /// Up and to the right makes what an axis shows larger.
    fn stretch(&mut self, frame: Frame<'_>, (pane, side): (usize, AxisSide), by: egui::Vec2) {
        let along = if side == AxisSide::Across {
            by.x
        } else {
            -by.y
        };
        let area = self.layout.scene().panes().get(pane);
        if let Some(middle) = area.map(|a| a.rect.middle())
            && along != 0.0
        {
            let zoom = f64::from((along / DRAG_PER_E).exp());
            let what = (only(side), middle);
            self.has_moved |= self.view.zoom(frame.chart, &self.layout, pane, what, zoom);
        }
    }

    /// The box between two places on screen, within the pane at `area`.
    pub(super) fn box_between(&self, [from, to]: [Pos2; 2], area: Rect) -> Rect {
        let mut drawn = Rect::from_two_pos(from, to).intersect(area);
        match self.box_along {
            Some(AxisSide::Across) => (drawn.min.y, drawn.max.y) = (area.min.y, area.max.y),
            Some(_) => (drawn.min.x, drawn.max.x) = (area.min.x, area.max.x),
            None => {}
        }
        drawn
    }

    /// The box that was let go.
    fn boxed(&mut self, response: &Response, frame: Frame<'_>, held: Held) -> Option<Boxed> {
        let Held::Box { from, pane, adds } = held else {
            return None;
        };
        let to = response.interact_pointer_pos()?;
        let area = self.layout.scene().panes().get(pane)?;
        let drawn = self.box_between([from, to], frame.rect_of(&area.rect));
        if drawn.width() < BOX_MIN || drawn.height() < BOX_MIN {
            return None;
        }
        let ends = [drawn.left_bottom(), drawn.right_top()].map(|p| frame.to_chart(p));
        let value = |p: [f32; 2]| area.place.value(Side::Left, p.map(f64::from));
        let ([x0, y0], [x1, y1]) = (value(ends[0])?, value(ends[1])?);
        if self.drag == Drag::Zoom {
            let rect = ve_chart::Rect {
                min: frame.to_chart(drawn.min),
                max: frame.to_chart(drawn.max),
            };
            self.has_moved |= self.view.zoom_to(frame.chart, &self.layout, pane, rect);
        }
        Some(Boxed {
            pane,
            x: [x0.min(x1), x0.max(x1)],
            y: [y0.min(y1), y0.max(y1)],
            rect: drawn,
            adds,
        })
    }

    /// The movable rule at `at`, by its pane and layer, and how far it is from there across its line.
    fn rule_at(&self, chart: &Chart, at: [f32; 2]) -> Option<([usize; 2], f32)> {
        let pane = self.pane_at(at)?;
        let place = &self.layout.scene().panes()[pane].place;
        let layers = chart.panes.get(pane)?.layers.iter().enumerate().rev();
        let off = |layer: &ve_chart::Layer| {
            let (axis, value, at) = match (place, &layer.mark) {
                (Place::Xy { x, .. }, Mark::Rule(Rule::X(v))) => (x, *v, at[0]),
                (Place::Xy { y, right, .. }, Mark::Rule(Rule::Y(v))) => {
                    let axis = match layer.side {
                        Side::Left => y,
                        Side::Right => right.as_ref()?,
                    };
                    (axis, *v + layer.lift, at[1])
                }
                _ => return None,
            };
            Some(axis.px(value)? as f32 - at)
        };
        let near = layers.filter(|(_, l)| l.is_movable).filter_map(|(i, l)| {
            let off = off(l)?;
            (off.abs() <= RULE_REACH).then_some(([pane, i], off))
        });
        near.min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
    }

    /// Where the rule that is held is moved to, within its pane.
    fn moved(
        &self,
        response: &Response,
        frame: Frame<'_>,
        held: Held,
        is_done: bool,
    ) -> Option<Moved> {
        let Held::Rule { at, off } = held else {
            return None;
        };
        let [pane, layer] = at;
        let marked = frame.chart.panes.get(pane)?.layers.get(layer)?;
        let area = self.layout.scene().panes().get(pane)?;
        let to = frame.to_chart(response.interact_pointer_pos()?);
        let i = usize::from(!self.is_upright(frame.chart, at)?);
        let mut px = area.rect.middle();
        px[i] = (to[i] + off).clamp(area.rect.min[i], area.rect.max[i]);
        let value = area.place.value(marked.side, px.map(f64::from))?[i];
        Some(Moved {
            pane,
            layer,
            value: if i == 0 { value } else { value - marked.lift },
            is_done,
        })
    }

    /// The values at `at`, a place in the chart, and their pane.
    pub(super) fn values_at(&self, at: [f32; 2]) -> Option<(usize, [f64; 2])> {
        let pane = self.pane_at(at)?;
        let place = &self.layout.scene().panes()[pane].place;
        Some((pane, place.value(Side::Left, at.map(f64::from))?))
    }

    /// The keys, while the chart has the keyboard. Says whether the mark that is read was chosen.
    pub(super) fn press(&mut self, ui: &Ui, response: &Response, chart: &Chart) -> bool {
        if !response.has_focus() {
            return false;
        }
        let takes = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            // the first Esc stops reading, the next one leaves the chart
            escape: self.reading.is_some() || matches!(self.held, Some(Held::Box { .. })),
            ..EventFilter::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, takes));
        let presses = ui.input(|i| {
            let press = |e: &Event| match e {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            };
            // an empty list, as in most frames, allocates nothing
            i.events.iter().filter_map(press).collect::<Vec<_>>()
        });
        let mut is_chosen = false;
        for (key, held) in presses {
            if key == Key::Enter {
                is_chosen = self.reading.is_some();
            } else {
                self.key(chart, key, held, ui.input(|i| i.time));
            }
        }
        is_chosen
    }

    fn key(&mut self, chart: &Chart, key: Key, held: Modifiers, now: f64) {
        let scene = self.layout.scene();
        let least = if held.command || held.ctrl {
            LONG_STEP
        } else if held.shift {
            0.0
        } else {
            1.0
        };
        let from = self.reading.map(|r| r.hit);
        let walk = |to: &dyn Fn(&Hit) -> Option<Hit>| match &from {
            Some(from) => to(from),
            None => start(chart, scene),
        };
        let next = match key {
            Key::ArrowLeft => walk(&|h| step(chart, scene, h, Way::Left, least)),
            Key::ArrowRight => walk(&|h| step(chart, scene, h, Way::Right, least)),
            Key::ArrowUp => walk(&|h| step(chart, scene, h, Way::Up, least)),
            Key::ArrowDown => walk(&|h| step(chart, scene, h, Way::Down, least)),
            Key::N => walk(&|h| next_peak(chart, scene, h, !held.shift)),
            Key::F => walk(&|h| next_fault(chart, scene, h, !held.shift)),
            Key::Plus | Key::Equals => return self.zoom_by_key(chart, KEY_ZOOM),
            Key::Minus => return self.zoom_by_key(chart, 1.0 / KEY_ZOOM),
            Key::Home => return self.show_whole(),
            Key::P => return self.pin(),
            Key::Escape => {
                self.reading = None;
                self.held = self.held.filter(|h| !matches!(h, Held::Box { .. }));
                return;
            }
            _ => return,
        };
        if let Some(hit) = next {
            self.has_moved |= self.view.follow(chart, &self.layout, hit.pane, hit.at);
            self.reading = Some(Read {
                hit,
                by_keys: true,
                since: now,
            });
        }
    }

    /// Pins the mark that is read, or takes its card away.
    fn pin(&mut self) {
        let Some(read) = &self.reading else { return };
        let hit = read.hit;
        let is_it = |p: &Hit| {
            (p.pane, p.layer, p.row) == (hit.pane, hit.layer, hit.row) && p.values == hit.values
        };
        match self.pins.iter().position(is_it) {
            Some(at) => {
                self.pins.remove(at);
            }
            None => self.pins.push(hit),
        }
    }

    fn show_whole(&mut self) {
        self.has_moved |= !self.view.is_whole();
        self.view.show_whole();
    }

    /// Zooms about the mark that is read, or the middle of the first pane.
    fn zoom_by_key(&mut self, chart: &Chart, by: f64) {
        let (pane, at) = match &self.reading {
            Some(read) => (read.hit.pane, read.hit.at),
            None => match self.layout.scene().panes().first() {
                Some(first) => (0, first.rect.middle()),
                None => return,
            },
        };
        let what = (self.zooms, at);
        self.has_moved |= self.view.zoom(chart, &self.layout, pane, what, by);
    }

    /// The mark that is read, in the new scene: where the keyboard left it, or under the pointer.
    pub(super) fn settle(&mut self, ui: &Ui, response: &Response, frame: Frame<'_>) {
        let (now, has_moved) = ui.input(|i| (i.time, i.pointer.delta() != egui::Vec2::ZERO));
        let hover = response.hover_pos().filter(|_| self.held.is_none());
        let scene = self.layout.scene();
        if let Some(read) = &mut self.reading
            && read.by_keys
            && !(has_moved && hover.is_some())
        {
            let hit = read.hit;
            let again = match hit.row {
                Some(row) => mark_at(frame.chart, scene, [hit.pane, hit.layer], row),
                None => Some(hit),
            };
            match again {
                Some(hit) => read.hit = hit,
                None => self.reading = None,
            }
            return;
        }
        let found = hover.and_then(|p| hit(frame.chart, scene, frame.to_chart(p), REACH));
        // another mark takes the card on at once; only the first one waits for the pointer to rest
        let since = match &self.reading {
            Some(read) if !has_moved || now - read.since >= super::overlay::CARD_DELAY => {
                read.since
            }
            _ => now,
        };
        self.reading = found.map(|hit| Read {
            hit,
            by_keys: false,
            since,
        });
    }

    /// The pane at `at`.
    pub(super) fn pane_at(&self, at: [f32; 2]) -> Option<usize> {
        let panes = self.layout.scene().panes();
        panes.iter().position(|p| p.rect.holds(at))
    }

    /// The room of the numbers of an axis of `pane`, in points from the corner of the chart's scene: where a person zooms it
    /// alone, and where an app can take something dropped on it. `None` where the pane has no such axis.
    pub fn strip(&self, pane: usize, side: AxisSide) -> Option<ve_chart::Rect> {
        let scene = self.layout.scene();
        let own = scene.panes().get(pane)?;
        let Place::Xy { right, .. } = &own.place else {
            return None;
        };
        if side == AxisSide::Right && right.is_none() {
            return None;
        }
        let (i, is_after) = match side {
            AxisSide::Across => (1, true),
            AxisSide::Up => (0, false),
            AxisSide::Right => (0, true),
        };
        let edge = if is_after {
            own.rect.max[i]
        } else {
            own.rect.min[i]
        };
        let ends = |r: &ve_chart::Rect, i: usize| Rangef::new(r.min[i], r.max[i]);
        let beside = scene.panes().iter().map(|p| &p.rect);
        let beside = beside.filter(|r| ends(r, 1 - i).intersects(ends(&own.rect, 1 - i)));
        // up to the next pane on that side, or to the end of the chart
        let end = if is_after {
            let next = beside.map(|r| r.min[i]).filter(|v| *v >= edge);
            next.fold(scene.size()[i], f32::min)
        } else {
            let next = beside.map(|r| r.max[i]).filter(|v| *v <= edge);
            next.fold(0.0, f32::max)
        };
        let mut strip = own.rect;
        (strip.min[i], strip.max[i]) = (edge.min(end), edge.max(end));
        Some(strip)
    }

    /// The axis whose numbers are at `at`.
    pub(super) fn strip_at(&self, at: [f32; 2]) -> Option<(usize, AxisSide)> {
        if self.pane_at(at).is_some() {
            return None;
        }
        if let Some(named) = self.named_at(at) {
            return Some(named);
        }
        let beside = self.layout.scene().panes().iter().enumerate();
        let near = beside.filter_map(|(i, pane)| {
            let Place::Xy { right, .. } = &pane.place else {
                return None;
            };
            let (min, max) = (pane.rect.min, pane.rect.max);
            let is_in = |k: usize| (min[k]..=max[k]).contains(&at[k]);
            let (off, side) = if is_in(0) {
                ((min[1] - at[1]).max(at[1] - max[1]), AxisSide::Across)
            } else if is_in(1) && at[0] < min[0] {
                (min[0] - at[0], AxisSide::Up)
            } else if is_in(1) && right.is_some() {
                (at[0] - max[0], AxisSide::Right)
            } else {
                return None;
            };
            Some((off, (i, side)))
        });
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, it)| it)
    }
}

pub(super) fn only(side: AxisSide) -> &'static [AxisSide] {
    match side {
        AxisSide::Across => &[AxisSide::Across],
        AxisSide::Up => &[AxisSide::Up],
        AxisSide::Right => &[AxisSide::Right],
    }
}
