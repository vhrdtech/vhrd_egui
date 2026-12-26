//! What a person does: the wheel, drags and the keyboard.

use egui::{Event, EventFilter, Key, Modifiers, PointerButton, Pos2, Rect, Response, Ui};
use ve_chart::{
    AxisSide, Chart, Hit, Place, Side, Way, hit, mark_at, next_fault, next_peak, start, step,
};

use super::{BoxDoes, Boxed, ChartView, Frame, Read};
use crate::gestures::Turn;

/// How near the pointer must be to a mark to read it, in points.
const REACH: f32 = 20.0;
/// A box smaller than this was a click, in points.
const BOX_MIN: f32 = 5.0;
/// What a key zooms by.
const KEY_ZOOM: f64 = 1.25;
/// How far a longer step of the reading goes, in points.
const LONG_STEP: f32 = 24.0;

impl ChartView {
    /// The pointer over the last frame's chart. Gives the box that was drawn.
    pub(super) fn point(
        &mut self,
        ui: &Ui,
        response: &Response,
        frame: Frame<'_>,
    ) -> Option<Boxed> {
        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        if response.double_clicked() {
            self.show_whole();
        }
        match response.hover_pos() {
            Some(at) => self.turn(ui, frame, at),
            None => self.wheel.stop(),
        }
        self.pan(ui, response, frame);
        self.draw_box(ui, response, frame)
    }

    fn turn(&mut self, ui: &Ui, frame: Frame<'_>, at: Pos2) {
        let at = frame.to_chart(at);
        let strip = self.strip_at(at);
        let Turn { zoom, pan } = self.wheel.read(ui, self.gestures, strip.is_some());
        let (pane, sides) = match strip {
            Some((pane, side)) => (pane, only(side)),
            None => match self.pane_at(at) {
                Some(pane) => (pane, &AxisSide::ALL[..]),
                None => return,
            },
        };
        if zoom != 1.0 {
            let turned = self
                .view
                .zoom(frame.chart, &self.layout, pane, (sides, at), zoom);
            self.has_moved |= turned;
        }
        let pan = match strip {
            Some((_, AxisSide::Across)) => [pan.x, 0.0],
            Some(_) => [0.0, pan.y],
            None => pan.into(),
        };
        if pan != [0.0; 2] {
            self.has_moved |= self.view.pan(frame.chart, &self.layout, pane, pan);
        }
    }

    /// Moves the chart with the middle or the right button.
    fn pan(&mut self, ui: &Ui, response: &Response, frame: Frame<'_>) {
        let is_held = [PointerButton::Middle, PointerButton::Secondary]
            .into_iter()
            .any(|b| response.dragged_by(b));
        if !is_held {
            self.panning = None;
            return;
        }
        if self.panning.is_none() {
            let from = ui.input(|i| i.pointer.press_origin());
            self.panning = from.and_then(|p| self.pane_at(frame.to_chart(p)));
        }
        let by = response.drag_delta();
        if let Some(pane) = self.panning
            && by != egui::Vec2::ZERO
        {
            self.has_moved |= self.view.pan(frame.chart, &self.layout, pane, by.into());
        }
    }

    fn draw_box(&mut self, ui: &Ui, response: &Response, frame: Frame<'_>) -> Option<Boxed> {
        if response.drag_started_by(PointerButton::Primary) {
            let from = ui.input(|i| i.pointer.press_origin());
            self.boxing = from.and_then(|p| Some((p, self.pane_at(frame.to_chart(p))?)));
        }
        let (from, pane) = self.boxing?;
        if response.dragged_by(PointerButton::Primary) {
            return None;
        }
        self.boxing = None;
        if !response.drag_stopped_by(PointerButton::Primary) {
            return None;
        }
        let to = response.interact_pointer_pos()?;
        let area = self.layout.scene().panes().get(pane)?;
        let drawn = Rect::from_two_pos(from, to).intersect(frame.rect_of(&area.rect));
        if drawn.width() < BOX_MIN || drawn.height() < BOX_MIN {
            return None;
        }
        let ends = [drawn.left_bottom(), drawn.right_top()].map(|p| frame.to_chart(p));
        let value = |p: [f32; 2]| area.place.value(Side::Left, p.map(f64::from));
        let ([x0, y0], [x1, y1]) = (value(ends[0])?, value(ends[1])?);
        if self.drag == BoxDoes::Zoom {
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
        })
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
            escape: self.reading.is_some() || self.boxing.is_some(),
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
                self.boxing = None;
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
        let what = (&AxisSide::ALL[..], at);
        self.has_moved |= self.view.zoom(chart, &self.layout, pane, what, by);
    }

    /// The mark that is read, in the new scene: where the keyboard left it, or under the pointer.
    pub(super) fn settle(&mut self, ui: &Ui, response: &Response, frame: Frame<'_>) {
        let (now, has_moved) = ui.input(|i| (i.time, i.pointer.delta() != egui::Vec2::ZERO));
        let hover = response
            .hover_pos()
            .filter(|_| self.boxing.is_none() && self.panning.is_none());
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
    fn pane_at(&self, at: [f32; 2]) -> Option<usize> {
        let panes = self.layout.scene().panes();
        panes.iter().position(|p| p.rect.holds(at))
    }

    /// The axis whose numbers are at `at`.
    fn strip_at(&self, at: [f32; 2]) -> Option<(usize, AxisSide)> {
        if self.pane_at(at).is_some() {
            return None;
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

fn only(side: AxisSide) -> &'static [AxisSide] {
    match side {
        AxisSide::Across => &[AxisSide::Across],
        AxisSide::Up => &[AxisSide::Up],
        AxisSide::Right => &[AxisSide::Right],
    }
}
