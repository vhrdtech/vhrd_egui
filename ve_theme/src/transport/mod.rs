//! The transport: record, play to the end of a recording or pause, play all the way, stop, jumps between starts and ends,
//! loop, speed and the playhead's place, one piece of a bar.
//!
//! [`Transport`] draws a [`TransportState`] the host fills each frame and answers with a [`TransportAsk`]; it
//! never plays anything itself. Its motion is its own: play turns into pause, a jump and a stop let the shown
//! place run to the new one, the record light breathes while recording and sends out a ring when it starts. Under
//! reduced motion everything changes at once and the light glows steadily.
//!
//! Green is playback, red is only ever a recording. A key that cannot act stays, hatched, and says why.
//!
//! ```ignore
//! let out = Transport::new("transport", &state).height(bar_height).show(ui);
//! match out.ask {
//!     Some(TransportAsk::Pause) => player.pause(),
//!     ..
//! }
//! ```

pub mod gallery;
mod icons;
mod motion;
mod paint;

use std::hash::Hash;

use egui::{Color32, Id, Modifiers, Painter, Pos2, Response, Ui};

use crate::segments::SegmentLook;

/// What records now, as the record key's light shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecordLight {
    /// Nothing records: grey.
    #[default]
    Idle,
    /// This place records: red, with a glow that breathes.
    Recording,
    /// Another place of the app records: a hollow red ring.
    Elsewhere,
}

/// A key of the transport in words: what it does now, or why it cannot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyText {
    /// What a click does, shown on hover.
    pub tip: String,
    /// The key that does the same, as [`egui::Context::format_shortcut`] writes it; empty for none.
    pub key: String,
    /// Why it does nothing now and what would change that; none while it acts.
    pub off: Option<String>,
}

impl KeyText {
    /// A key that acts, its hover text `tip`.
    pub fn new(tip: impl Into<String>) -> Self {
        Self {
            tip: tip.into(),
            ..Self::default()
        }
    }

    /// With the key that does the same, as [`egui::Context::format_shortcut`] writes it.
    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// Off while `why` is `Some`.
    #[must_use]
    pub fn off_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.off = why.map(Into::into);
        self
    }
}

/// A jump key: what a click does, and what one with a modifier does. It is off only while none of them goes anywhere.
///
/// The hover text has a line for each, which names the click, such as "Shift+Click: ", and says what it does, or why it
/// goes nowhere now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JumpKey {
    /// A plain click: to the nearest place where recording starts or ends as a whole.
    pub click: KeyText,
    /// A click with Shift: to the nearest start or end on any one track.
    pub shift: KeyText,
    /// A click with Ctrl, Cmd on macOS: to the very start; none does as a plain click.
    pub command: Option<KeyText>,
}

impl JumpKey {
    /// A key whose plain click does `click` and whose click with Shift does `shift`.
    pub fn new(click: KeyText, shift: KeyText) -> Self {
        Self {
            click,
            shift,
            command: None,
        }
    }

    /// With what a click with Ctrl does, Cmd on macOS.
    #[must_use]
    pub fn command(mut self, command: KeyText) -> Self {
        self.command = Some(command);
        self
    }

    /// The whole key in words: a line for each click, and off only while none of them goes anywhere.
    /// `word` is a click's.
    fn text(&self, ctx: &egui::Context, word: &str) -> KeyText {
        let held = |modifiers| format!("{}+{word}", ctx.format_modifiers(modifiers));
        // the plain click's key stands beside the name
        let plain = (word.to_owned(), &self.click, "");
        let shift = (held(Modifiers::SHIFT), &self.shift, self.shift.key.as_str());
        let command = self.command.iter();
        let command = command.map(|c| (held(Modifiers::COMMAND), c, c.key.as_str()));
        let clicks: Vec<_> = [plain, shift].into_iter().chain(command).collect();
        let all_off = clicks.iter().all(|(_, text, _)| text.off.is_some());
        let line = |(name, text, key): &(String, &KeyText, &str)| match &text.off {
            Some(why) => format!("{name}: {why}"),
            None if key.is_empty() => format!("{name}: {}", text.tip),
            None => format!("{name}: {} ({key})", text.tip),
        };
        let lines: Vec<String> = clicks.iter().map(line).collect();
        KeyText::new(lines.join("\n"))
            .key(self.click.key.clone())
            .off_because(self.click.off.clone().filter(|_| all_off))
    }
}

/// The record key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordKey {
    /// What records.
    pub light: RecordLight,
    /// What the key opened is open: the key is drawn pressed.
    pub open: bool,
    /// The key in words.
    pub text: KeyText,
}

/// Where the playhead is, in seconds from the start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playhead {
    /// The playhead's place.
    pub at_s: f64,
    /// How much there is to play.
    pub length_s: f64,
    /// It follows live data at the end: the display shows the length and says so.
    pub live: bool,
    /// The range a loop plays, while looping.
    pub loop_range_s: Option<(f64, f64)>,
}

/// The names of the keys and the display's words, English unless the host translates them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransportWords {
    /// The record key.
    pub record: String,
    /// The first play key while paused: it plays to the end of a recording.
    pub play: String,
    /// The first play key while anything plays.
    pub pause: String,
    /// The stop key.
    pub stop: String,
    /// The second play key: it plays all the way.
    pub through: String,
    /// The key that jumps back.
    pub back: String,
    /// The key that jumps on.
    pub next: String,
    /// A click, at the start of a jump key's lines on hover, after its modifier.
    pub click: String,
    /// The loop key.
    pub looping: String,
    /// The speed key, before its speed.
    pub speed: String,
    /// The display, before its text.
    pub playhead: String,
    /// The display's note while following live data.
    pub live: String,
    /// The display with nothing to play.
    pub empty: String,
}

impl Default for TransportWords {
    fn default() -> Self {
        Self {
            record: "Record".to_owned(),
            play: "Play".to_owned(),
            pause: "Pause".to_owned(),
            stop: "Stop".to_owned(),
            through: "Play to the end of the project".to_owned(),
            back: "Back to a recording's start or end".to_owned(),
            next: "Forward to a recording's start or end".to_owned(),
            click: "Click".to_owned(),
            looping: "Loop the selection".to_owned(),
            speed: "play speed".to_owned(),
            playhead: "playhead".to_owned(),
            live: "live".to_owned(),
            empty: "nothing recorded".to_owned(),
        }
    }
}

/// The transport of one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct TransportState {
    /// The record key; none in an app that does not record.
    pub record: Option<RecordKey>,
    /// It plays, to the end of a recording or all the way.
    pub playing: bool,
    /// The first play key in words: pause while it plays, else play to the end of a recording.
    pub play: KeyText,
    /// The stop key in words.
    pub stop: KeyText,
    /// It plays all the way, past the ends of recordings: lights the second play key.
    pub through: bool,
    /// The second play key in words.
    pub through_key: KeyText,
    /// The key that jumps back: [`TransportAsk::Back`], with Shift [`TransportAsk::BackFine`], with Ctrl
    /// [`TransportAsk::Rewind`].
    pub back: JumpKey,
    /// The key that jumps on: [`TransportAsk::Next`], with Shift [`TransportAsk::NextFine`].
    pub next: JumpKey,
    /// It loops the selection.
    pub looping: bool,
    /// The loop key in words.
    pub loop_key: KeyText,
    /// The speed in times real time, below 0 backward.
    pub speed: i8,
    /// The speeds the list offers, in its order.
    pub speeds: Vec<i8>,
    /// The speed key in words.
    pub speed_key: KeyText,
    /// The playhead's place; none with nothing to play.
    pub playhead: Option<Playhead>,
    /// The display's hover text.
    pub display_tip: String,
}

/// What a click asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportAsk {
    /// The record key.
    Record,
    /// Play to the end of the recording under the playhead, or of the next one: the first play key while paused.
    Stretch,
    /// Play all the way; while it plays to the end of a recording, go on past it: the second play key.
    Through,
    /// Pause: the first play key while anything plays, the second while it plays all the way.
    Pause,
    /// Stop and put the playhead back where play began.
    Stop,
    /// Put the playhead at the nearest start or end of a recording before it.
    Back,
    /// Put the playhead at the nearest start or end of a recording after it.
    Next,
    /// Put the playhead at the nearest start or end on any one track before it: the jump back clicked with Shift.
    BackFine,
    /// Put the playhead at the nearest start or end on any one track after it: the jump on clicked with Shift.
    NextFine,
    /// Put the playhead at the start: the jump back clicked with Ctrl, Cmd on macOS.
    Rewind,
    /// Loop the selection, or stop looping.
    Loop,
    /// Play at this speed, below 0 backward.
    Speed(i8),
}

/// The colours of a [`Transport`] beside those of its [`SegmentLook`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransportColors {
    /// Playback.
    pub play: Color32,
    /// Recording.
    pub record: Color32,
    /// The looped range.
    pub looped: Color32,
}

impl TransportColors {
    /// Green, red and blue for a dark ground when `dark`.
    pub const fn new(dark: bool) -> Self {
        if dark {
            Self {
                play: Color32::from_rgb(0x75, 0xb4, 0x6c),
                record: Color32::from_rgb(0xf2, 0x4c, 0x44),
                looped: Color32::from_rgb(0x63, 0xb1, 0xfd),
            }
        } else {
            Self {
                play: Color32::from_rgb(0x2f, 0x7d, 0x47),
                record: Color32::from_rgb(0xc8, 0x14, 0x1c),
                looped: Color32::from_rgb(0x14, 0x2e, 0x9d),
            }
        }
    }
}

/// What a [`Transport`] answered.
pub struct TransportResponse {
    /// What a click asked for.
    pub ask: Option<TransportAsk>,
    /// The whole piece; it senses hover only.
    pub response: Response,
}

/// The transport as one piece of a bar: as high as the bar, no edge of its own, a line at its right end.
#[must_use = "a transport does nothing until shown"]
pub struct Transport<'a> {
    id_salt: Id,
    state: &'a TransportState,
    height: f32,
    room: f32,
    look: Option<SegmentLook>,
    colors: Option<TransportColors>,
    words: TransportWords,
}

impl<'a> Transport<'a> {
    /// The transport showing `state`, its motion kept under `id_salt`.
    pub fn new(id_salt: impl Hash + std::fmt::Debug, state: &'a TransportState) -> Self {
        Self {
            id_salt: Id::unique(id_salt),
            state,
            height: HEIGHT,
            room: f32::INFINITY,
            look: None,
            colors: None,
            words: TransportWords::default(),
        }
    }

    /// As high as its bar.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// At most this wide, points: the length goes from the display first, then the display; the tooltips keep them.
    pub fn room(mut self, room: f32) -> Self {
        self.room = room;
        self
    }

    /// These colours and fonts instead of the tokens'.
    pub fn look(mut self, look: SegmentLook, colors: TransportColors) -> Self {
        self.look = Some(look);
        self.colors = Some(colors);
        self
    }

    /// These names and words instead of the English ones.
    pub fn words(mut self, words: TransportWords) -> Self {
        self.words = words;
        self
    }

    /// The width it takes.
    pub fn width(&self, painter: &Painter) -> f32 {
        let look = self.look.clone().unwrap_or_else(|| {
            let theme = painter.ctx().theme();
            SegmentLook::of(
                &crate::Tokens::of(painter.ctx(), theme),
                theme == egui::Theme::Dark,
            )
        });
        paint::Plan::of(self, painter, &look).width
    }

    /// Show it at the next place of `ui`.
    pub fn show(self, ui: &mut Ui) -> TransportResponse {
        let look = self.look.clone().unwrap_or_else(|| SegmentLook::of_ui(ui));
        let painter = ui.painter().clone();
        let plan = paint::Plan::of(&self, &painter, &look);
        let (_, rect) = ui.allocate_space(egui::vec2(plan.width, self.height));
        self.show_planned(ui, &painter, rect.min, (&plan, &look))
    }

    /// Show it with its top left corner at `min`, painted with `painter`, taking no place in `ui`.
    pub fn show_at(self, ui: &Ui, painter: &Painter, min: Pos2) -> TransportResponse {
        let look = self.look.clone().unwrap_or_else(|| SegmentLook::of_ui(ui));
        let plan = paint::Plan::of(&self, painter, &look);
        self.show_planned(ui, painter, min, (&plan, &look))
    }
}

/// The height unless set: a bottom bar's.
const HEIGHT: f32 = 27.0;

/// `seconds` as a player writes them: "1:02.250", "1:01:02.250" from an hour on, a minus before.
pub fn player_clock(seconds: f64) -> String {
    let sign = if seconds < 0.0 { "\u{2212}" } else { "" };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "not negative, and a cast to an integer saturates"
    )]
    let ms = (seconds.abs() * 1000.0).round() as u64;
    let (s, frac) = (ms / 1000, ms % 1000);
    if s >= 3600 {
        format!(
            "{sign}{}:{:02}:{:02}.{frac:03}",
            s / 3600,
            s / 60 % 60,
            s % 60
        )
    } else {
        format!("{sign}{}:{:02}.{frac:03}", s / 60, s % 60)
    }
}

/// `speed` as the speed key writes it: "2×", "−1×".
pub fn speed_text(speed: i8) -> String {
    let sign = if speed < 0 { "\u{2212}" } else { "" };
    format!("{sign}{}\u{d7}", speed.unsigned_abs())
}
