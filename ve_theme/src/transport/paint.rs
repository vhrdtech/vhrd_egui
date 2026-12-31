//! The transport on the screen: its keys, its display, the clicks they take.

use egui::emath::GuiRounding as _;
use egui::text::LayoutJob;
use egui::{
    Button, Color32, CornerRadius, Id, Painter, Popup, Pos2, Rect, Response, Role, Sense,
    TextFormat, Ui, WidgetInfo, pos2, vec2,
};

use super::motion::{Memory, Moves};
use super::{
    KeyText, RecordLight, Transport, TransportAsk, TransportColors, TransportResponse, icons,
    player_clock, speed_text,
};
use crate::motion;
use crate::segments::{
    SegmentLook, paint::Touch, paint::paint_focus, paint::paint_line, paint::paint_mark,
    paint::paint_on, picture::caret, wash,
};

/// A line's width.
const LINE: f32 = 1.0;
/// The record key's width.
const RECORD: f32 = 30.0;
/// The width of each key from play to loop.
const KEY: f32 = 26.0;
/// The speed key's least width.
const SPEED_MIN: f32 = 46.0;
/// Room inside the speed key around its text and caret.
const SPEED_PAD: f32 = 6.0;
/// The display's least width.
const DISPLAY_MIN: f32 = 156.0;
/// Room at both ends of the display's text.
const DISPLAY_PAD: f32 = 9.0;
/// The line at the display's foot.
const TRACK: f32 = 3.0;
/// The texts' size.
const FONT: f32 = 11.5;
/// How far a short line between two keys keeps from the top and bottom.
const LINE_INSET: f32 = 8.0;
/// How long play takes to turn into pause.
const MORPH_SECS: f32 = 0.18;
/// How strong the record key's red ground is, closed and open.
const RECORD_GROUND: (f32, f32) = (0.13, 0.30);
/// How strong the looped range is on the display's line.
const LOOPED: f32 = 0.55;

/// Where the pieces sit, relative to the left end.
pub(super) struct Plan {
    pub width: f32,
    record: Option<(f32, f32)>,
    keys: [(f32, f32); 6],
    speed: (f32, f32),
    display: Option<Display>,
}

/// The display's place, and whether it shows the time alone.
#[derive(Clone, Copy)]
struct Display {
    place: (f32, f32),
    short: bool,
}

impl Plan {
    pub fn of(t: &Transport<'_>, painter: &Painter, look: &SegmentLook) -> Self {
        let measure = |text: String| {
            painter
                .layout_no_wrap(text, look.digit_font(FONT), Color32::PLACEHOLDER)
                .size()
                .x
        };
        let mut x = 0.0;
        let mut take = |width: f32| {
            let from = x;
            x += width;
            (from, x)
        };
        let record = t.state.record.as_ref().map(|_| take(RECORD));
        let keys = [(); 6].map(|()| take(KEY));
        let widest = t.state.speeds.iter().chain([&t.state.speed]);
        let speed = widest.map(|&s| measure(speed_text(s))).fold(0.0, f32::max);
        let speed = take((speed + 3.0 + 8.0 + 2.0 * SPEED_PAD).max(SPEED_MIN).ceil());
        let text = t.state.playhead.map_or_else(
            || measure(t.words.empty.clone()),
            |p| measure(format!("{0} / {0}", player_clock(p.length_s.max(p.at_s)))),
        );
        let padded = |text: f32| (text + 2.0 * DISPLAY_PAD).ceil() + LINE;
        let full = padded(text).max(DISPLAY_MIN + LINE);
        let time = t.state.playhead.map_or(padded(text), |p| {
            padded(measure(player_clock(p.length_s.max(p.at_s))))
        });
        let room = t.room - speed.1;
        let display = [(full, false), (time, true)]
            .into_iter()
            .find(|(width, _)| *width <= room)
            .map(|(width, short)| Display {
                place: take(width),
                short,
            });
        Self {
            width: x,
            record,
            keys,
            speed,
            display,
        }
    }
}

/// One key's look: its accent and how it is lit.
#[derive(Clone, Copy)]
struct Lit {
    color: Color32,
    /// 0 to 1.
    on: f32,
    /// A held toggle: turned round as every button that is on, in place of its accent.
    is_turned: bool,
}

/// What a transport being shown draws with.
struct Pen<'a> {
    ui: &'a Ui,
    painter: &'a Painter,
    look: &'a SegmentLook,
    colors: TransportColors,
    id: Id,
    rect: Rect,
}

impl Pen<'_> {
    fn place(&self, (from, to): (f32, f32)) -> Rect {
        let left = self.rect.left();
        Rect::from_min_max(
            pos2(left + from, self.rect.top()),
            pos2(left + to, self.rect.bottom()),
        )
    }

    /// The ground, clicks and hover text of the key at `rect`; its response, the ink and scale for its picture.
    fn key(
        &self,
        rect: Rect,
        (name, info): (&str, WidgetInfo),
        text: &KeyText,
        lit: Lit,
        open: bool,
    ) -> (Response, Color32, f32) {
        let enabled = self.ui.is_enabled() && text.off.is_none();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let r = self.ui.interact(rect, self.id.with(name), sense);
        r.widget_info(|| info.clone());
        let look = self.look;
        let touch = Touch::of(self.ui, &r, open, enabled);
        self.painter.rect_filled(rect, 0.0, touch.ground(look));
        let dark = self.ui.visuals().dark_mode;
        if lit.is_turned {
            paint_on(self.painter, rect, look.on, lit.on);
        } else {
            let mark = (wash(lit.color, dark), lit.color);
            paint_mark(self.painter, rect, CornerRadius::ZERO, mark, lit.on);
        }
        let lit_ink = if lit.is_turned {
            look.ink_on
        } else {
            lit.color
        };
        let ink = if enabled {
            touch.ink(look, look.ink_act).lerp_to_gamma(lit_ink, lit.on)
        } else {
            let tokens = crate::Tokens::of_ui(self.ui);
            let label = Rect::from_center_size(rect.center(), vec2(12.0, 12.0));
            crate::paint_disabled_hatch(self.painter, &tokens, rect, 0.0, &[label]);
            look.ink_off
        };
        if crate::shows_focus(&r) {
            paint_focus(self.painter, rect, CornerRadius::ZERO, look.focus);
        }
        let r = crate::Tip::new(info.label.as_deref().unwrap_or_default())
            .key(&text.key)
            .text(&text.tip)
            .off_because(text.off.as_deref())
            .show(r);
        (r, ink, touch.scale())
    }

    /// `on` as a key's lit look in the playback colour.
    fn lit(&self, name: &str, on: bool) -> Lit {
        Lit {
            color: self.colors.play,
            on: motion::fade(self.ui, self.id.with((name, "lit")), on),
            is_turned: false,
        }
    }
}

impl Transport<'_> {
    pub(super) fn show_planned(
        self,
        ui: &Ui,
        painter: &Painter,
        min: Pos2,
        (plan, look): (&Plan, &SegmentLook),
    ) -> TransportResponse {
        let min = min.round_to_pixels(painter.pixels_per_point());
        let rect = Rect::from_min_size(min, vec2(plan.width, self.height));
        let id = ui.scope_id().with(self.id_salt);
        let dark = ui.visuals().dark_mode;
        let pen = Pen {
            ui,
            painter,
            look,
            colors: self.colors.unwrap_or(TransportColors::new(dark)),
            id,
            rect,
        };
        let response = ui.interact(rect, id, Sense::hover());
        let state = self.state;
        let light = state.record.as_ref().map_or(RecordLight::Idle, |r| r.light);
        let mut memory = Memory::load(ui, id);
        let moves = memory.step(ui, state.playhead, light, state.looping);
        let mut ask = None;
        self.record_key(&pen, plan, &moves, &mut ask);
        self.play_keys(&pen, plan, &mut ask);
        self.jump_keys(&pen, plan, &moves, &mut ask);
        self.loop_key(&pen, plan, &mut ask);
        self.speed_key(&pen, plan, &mut ask);
        if let Some(display) = plan.display {
            self.display(&pen, display, &moves);
        }
        lines(&pen, plan);
        let now = ui.input(|i| i.time);
        match ask {
            Some(TransportAsk::Stop) => memory.stop(now),
            Some(TransportAsk::Rewind | TransportAsk::Back | TransportAsk::BackFine) => {
                memory.jump(now, false);
            }
            Some(TransportAsk::Next | TransportAsk::NextFine) => memory.jump(now, true),
            _ => {}
        }
        memory.store(ui, id);
        TransportResponse { ask, response }
    }

    fn record_key(
        &self,
        pen: &Pen<'_>,
        plan: &Plan,
        moves: &Moves,
        ask: &mut Option<TransportAsk>,
    ) {
        let (Some(key), Some(place)) = (&self.state.record, plan.record) else {
            return;
        };
        let rect = pen.place(place);
        let red = pen.colors.record;
        let info = info(&self.words.record, &key.text);
        let dark = Lit {
            color: red,
            on: 0.0,
            is_turned: false,
        };
        let going = key.light == RecordLight::Recording;
        // While recording the stronger red ground says that it is open.
        let pressed = key.open && !going;
        let (r, ink, scale) = pen.key(rect, ("record", info), &key.text, dark, pressed);
        let going = motion::fade(pen.ui, pen.id.with("recording"), going);
        let ground = if key.open {
            RECORD_GROUND.1
        } else {
            RECORD_GROUND.0
        };
        pen.painter
            .rect_filled(rect, 0.0, red.gamma_multiply(ground * going));
        let idle = ink.lerp_to_gamma(pen.look.ink_rest, 0.5);
        icons::led(
            pen.painter,
            rect.center(),
            (key.light, moves),
            (red, idle),
            scale,
        );
        if r.clicked() {
            *ask = Some(TransportAsk::Record);
        }
    }

    /// Play to the end of a recording or pause, play all the way, stop.
    fn play_keys(&self, pen: &Pen<'_>, plan: &Plan, ask: &mut Option<TransportAsk>) {
        let (state, words) = (self.state, &self.words);
        let [play, through, stop, ..] = plan.keys.map(|k| pen.place(k));
        let dark = pen.lit("rest", false);

        let name = if state.playing {
            &words.pause
        } else {
            &words.play
        };
        let lit = pen.lit("play", state.playing);
        let key = ("play", info(name, &state.play));
        let (r, ink, scale) = pen.key(play, key, &state.play, lit, false);
        let morph = pen.ui.ctx().animate_bool_with_time_and_easing(
            pen.id.with("morph"),
            state.playing,
            motion::duration(pen.ui, MORPH_SECS),
            motion::Easing::CubicOut.function(),
        );
        icons::play(pen.painter, play.center(), morph, ink, scale);
        if r.clicked() {
            *ask = Some(if state.playing {
                TransportAsk::Pause
            } else {
                TransportAsk::Stretch
            });
        }

        let lit = pen.lit("through", state.through);
        let key = ("through", info(&words.through, &state.through_key));
        let (r, ink, scale) = pen.key(through, key, &state.through_key, lit, false);
        icons::through(pen.painter, through.center(), ink, scale);
        if r.clicked() {
            *ask = Some(if state.through {
                TransportAsk::Pause
            } else {
                TransportAsk::Through
            });
        }

        let key = ("stop", info(&words.stop, &state.stop));
        let (r, ink, scale) = pen.key(stop, key, &state.stop, dark, false);
        icons::stop(pen.painter, stop.center(), ink, scale);
        if r.clicked() {
            *ask = Some(TransportAsk::Stop);
        }
    }

    /// The jumps to a start or an end: with Shift on any one track, with Ctrl to the very start.
    fn jump_keys(&self, pen: &Pen<'_>, plan: &Plan, moves: &Moves, ask: &mut Option<TransportAsk>) {
        let (state, words) = (self.state, &self.words);
        let [.., back, next, _] = plan.keys.map(|k| pen.place(k));
        let rest = pen.lit("rest", false);
        let held = pen.ui.input(|i| i.modifiers);
        let back_asks = (TransportAsk::Back, TransportAsk::BackFine);
        let next_asks = (TransportAsk::Next, TransportAsk::NextFine);
        for (rect, id, name, key, on, (coarse, fine)) in [
            (back, "back", &words.back, &state.back, false, back_asks),
            (next, "next", &words.next, &state.next, true, next_asks),
        ] {
            let text = key.text(pen.ui.ctx(), &words.click);
            let (r, ink, scale) = pen.key(rect, (id, info(name, &text)), &text, rest, false);
            let pull = if moves.next == on { moves.pull } else { 0.0 };
            icons::jump(pen.painter, rect.center(), (on, pull), ink, scale);
            let (click, does) = match &key.command {
                Some(command) if held.command => (command, TransportAsk::Rewind),
                _ if held.shift => (&key.shift, fine),
                _ => (&key.click, coarse),
            };
            if r.clicked() && click.off.is_none() {
                *ask = Some(does);
            }
        }
    }

    fn loop_key(&self, pen: &Pen<'_>, plan: &Plan, ask: &mut Option<TransportAsk>) {
        let (state, words) = (self.state, &self.words);
        let [.., looping] = plan.keys.map(|k| pen.place(k));
        let on = state.loop_key.off.is_none();
        let info = WidgetInfo::selected(Role::CheckBox, on, state.looping, &words.looping);
        let lit = Lit {
            is_turned: on,
            ..pen.lit("loop", state.looping)
        };
        let (r, ink, scale) = pen.key(looping, ("loop", info), &state.loop_key, lit, false);
        icons::looped(pen.painter, looping.center(), ink, scale);
        if r.clicked() {
            *ask = Some(TransportAsk::Loop);
        }
    }

    fn speed_key(&self, pen: &Pen<'_>, plan: &Plan, ask: &mut Option<TransportAsk>) {
        let rect = pen.place(plan.speed);
        let state = self.state;
        let text = speed_text(state.speed);
        let name = format!("{} {text}", self.words.speed);
        let id = pen.id.with("speed");
        let open = Popup::is_id_open(pen.ui.ctx(), id.with("popup"));
        let lit = pen.lit("speed", state.speed != 1 && state.speed_key.off.is_none());
        let key = ("speed", info(&name, &state.speed_key));
        let (r, ink, _) = pen.key(rect, key, &state.speed_key, lit, open);
        let font = pen.look.digit_font(FONT);
        let galley = pen.painter.layout_no_wrap(text, font, ink);
        let total = galley.size().x + 3.0 + 8.0;
        let left = rect.center().x - total * 0.5;
        let at = pos2(left, rect.center().y - galley.size().y * 0.5);
        let caret_x = left + galley.size().x + 3.0 + 4.0;
        pen.painter.galley(at, galley, ink);
        caret(
            pen.painter,
            pos2(caret_x, rect.center().y),
            ink.gamma_multiply(0.75),
        );
        let r = match (plan.display, state.playhead) {
            // No room for the display: its text stays readable here.
            (None, Some(p)) => {
                let (time, rest) = self.display_text(p.at_s);
                r.on_hover_text(format!("{} {time}{rest}", self.words.playhead))
            }
            _ => r,
        };
        let picked = Popup::menu(&r)
            .show(|ui| {
                let mut picked = None;
                let mut last = 1;
                for &s in &state.speeds {
                    if s.signum() != last {
                        ui.separator();
                    }
                    last = s.signum();
                    let entry = Button::selectable(s == state.speed, speed_text(s));
                    if ui.add(entry).clicked() {
                        picked = Some(s);
                    }
                }
                picked
            })
            .and_then(|r| r.inner);
        if let Some(s) = picked {
            *ask = Some(TransportAsk::Speed(s));
        }
    }

    /// The playhead's place in digits, over a line that shows it as a share of the whole.
    /// The display's text for a playhead at `at_s`: the time, then what goes first in a narrow bar.
    fn display_text(&self, at_s: f64) -> (String, String) {
        let words = &self.words;
        match self.state.playhead {
            None => (String::new(), words.empty.clone()),
            Some(p) if p.live => (player_clock(p.length_s), format!(" \u{b7} {}", words.live)),
            Some(p) => (
                player_clock(at_s),
                format!(" / {}", player_clock(p.length_s)),
            ),
        }
    }

    fn display(&self, pen: &Pen<'_>, Display { place, short }: Display, moves: &Moves) {
        let rect = pen.place(place);
        let look = pen.look;
        let words = &self.words;
        let playhead = self.state.playhead;
        let (strong, faint) = self.display_text(moves.at_s);
        let r = pen
            .ui
            .interact(rect, pen.id.with("display"), Sense::hover());
        let name = format!("{} {strong}{faint}", words.playhead);
        r.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
        let rest = if playhead.is_none() {
            look.ink_off
        } else {
            look.ink_rest
        };
        let format = |color| TextFormat::simple(look.digit_font(FONT), color);
        let mut job = LayoutJob::default();
        job.append(&strong, 0.0, format(look.ink));
        if !short || playhead.is_none() {
            job.append(&faint, 0.0, format(rest));
        }
        let galley = pen.painter.layout_job(job);
        let at = pos2(
            rect.right() - LINE - DISPLAY_PAD - galley.size().x,
            rect.center().y - galley.size().y * 0.5 - 1.0,
        );
        let at = at.round_to_pixels(pen.painter.pixels_per_point());
        pen.painter.galley(at, galley, look.ink);
        if let Some(p) = playhead.filter(|p| p.length_s > 0.0) {
            let foot = pos2(rect.left() + LINE, rect.bottom() - TRACK);
            let track = Rect::from_min_max(foot, pos2(rect.right() - LINE, rect.bottom()));
            #[expect(clippy::cast_possible_truncation, reason = "a share of a short line")]
            let share = |s: f64| (s / p.length_s) as f32;
            pen.painter.rect_filled(track, 0.0, look.edge);
            if let Some((a, b)) = p.loop_range_s {
                let span = icons::span(track, share(a), share(b));
                let blue = pen.colors.looped.gamma_multiply(LOOPED);
                pen.painter.rect_filled(span, 0.0, blue);
            }
            if !p.live {
                let played = icons::span(track, 0.0, share(moves.at_s));
                pen.painter.rect_filled(played, 0.0, pen.colors.play);
            }
            let recording = self.state.record.as_ref();
            if recording.is_some_and(|r| r.light == RecordLight::Recording) {
                let end = Rect::from_min_max(pos2(track.right() - TRACK, track.top()), track.max);
                pen.painter.rect_filled(end, 0.0, pen.colors.record);
            }
        }
        let tip = &self.state.display_tip;
        if short {
            r.on_hover_text(format!("{name}\n{tip}"));
        } else if !tip.is_empty() {
            r.on_hover_text(tip);
        }
    }
}

/// How a key reads to assistive technology.
fn info(name: &str, text: &KeyText) -> WidgetInfo {
    WidgetInfo::labeled(Role::Button, text.off.is_none(), name)
}

/// The short lines between the keys, the full ones after the record key, before the display and at the end.
fn lines(pen: &Pen<'_>, plan: &Plan) {
    let (top, bottom) = (pen.rect.top(), pen.rect.bottom());
    let short = (top + LINE_INSET, bottom - LINE_INSET);
    let line = |x: f32, span: (f32, f32)| {
        paint_line(pen.painter, pen.rect.left() + x, span, pen.look.line);
    };
    if let Some((_, end)) = plan.record {
        line(end - LINE, (top, bottom));
    }
    for (from, _) in &plan.keys[1..] {
        line(*from, short);
    }
    line(plan.speed.0, short);
    if let Some(display) = plan.display {
        line(display.place.0, (top, bottom));
    }
    line(plan.width - LINE, (top, bottom));
}
