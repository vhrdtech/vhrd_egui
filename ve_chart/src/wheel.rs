//! The wheel's keys, one setting for every view of an app: which key held does what, from a preset or bound by hand.
//!
//! Along an axis (a timeline, a chart) the wheel's keys scroll, hurry or zoom as [WheelKeys] says; over a strip along
//! it, a ruler or the numbers of an axis, the plain wheel may take a gesture too ([StripKeys]).

use std::fmt;

/// A key held while the wheel turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WheelKey {
    /// Ctrl, Cmd on a Mac.
    Command,
    /// Alt, Option on a Mac.
    Alt,
    /// Shift.
    Shift,
}

impl WheelKey {
    /// Every key, in the order a settings page lists them.
    pub const ALL: [Self; 3] = [Self::Command, Self::Alt, Self::Shift];

    /// Its name as [KeyChord::parse] reads a modifier: `Ctrl`, `Alt`, `Shift`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Command => "Ctrl",
            Self::Alt => "Alt",
            Self::Shift => "Shift",
        }
    }

    /// The key named `name`, `Cmd` for [Self::Command] too.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "Cmd" => Some(Self::Command),
            _ => Self::ALL.into_iter().find(|k| k.name() == name),
        }
    }
}

/// What a turn of the wheel with a key held does over time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WheelGesture {
    /// Zooms time about the pointer.
    Zoom,
    /// Scrolls time, whichever way the wheel turned.
    Along,
    /// Moves [FAST_WHEEL] times as far; over a picture, zooms as far.
    Fast,
}

impl WheelGesture {
    /// Every gesture, in the order a settings page lists them.
    pub const ALL: [Self; 3] = [Self::Zoom, Self::Along, Self::Fast];

    /// Its stable id, which a host saves a binding by.
    pub fn id(self) -> &'static str {
        match self {
            Self::Zoom => "wheel.zoom",
            Self::Along => "wheel.along",
            Self::Fast => "wheel.fast",
        }
    }

    /// The gesture with [Self::id] `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.id() == id)
    }

    /// Its stable id over time's strips, which a host saves a binding of [StripKeys] by.
    pub fn strip_id(self) -> &'static str {
        match self {
            Self::Zoom => "strip.zoom",
            Self::Along => "strip.along",
            Self::Fast => "strip.fast",
        }
    }

    /// The gesture with [Self::strip_id] `id`.
    pub fn from_strip_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.strip_id() == id)
    }

    /// What a settings page shows.
    pub fn title(self) -> &'static str {
        match self {
            Self::Zoom => "Zoom time",
            Self::Along => "Scroll time",
            Self::Fast => "Five times as far",
        }
    }
}

/// A key a wheel gesture is bound to: a [WheelKey] over the lanes; over time's strips an `Option<WheelKey>`, none
/// being the plain wheel ([StripKeys]).
pub trait GestureKey: Copy + Eq + fmt::Debug {
    /// As a settings page and an error write it: `Ctrl+Wheel`, `Wheel`.
    fn wheel_text(self) -> String;
}

impl GestureKey for WheelKey {
    fn wheel_text(self) -> String {
        format!("{}+Wheel", self.name())
    }
}

impl GestureKey for Option<WheelKey> {
    fn wheel_text(self) -> String {
        self.map_or_else(|| "Wheel".to_owned(), WheelKey::wheel_text)
    }
}

/// Which key does what to the wheel: three gestures, no key held for two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureKeys<K> {
    zoom: K,
    along: K,
    fast: K,
}

/// The wheel's keys over the lanes: each gesture takes a key held while the wheel turns.
pub type WheelKeys = GestureKeys<WheelKey>;

/// The wheel's keys over time's strips.
///
/// A strip is the ruler or a host's strip along time. A gesture may take the plain wheel, which zooms time under every
/// preset. The wheel turned sideways pans time there whatever is bound.
pub type StripKeys = GestureKeys<Option<WheelKey>>;

/// A key asked for a wheel gesture while another gesture holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GestureKeysError<K> {
    /// The key.
    pub key: K,
    /// The gesture that holds it.
    pub holder: WheelGesture,
    /// The gesture it was asked for.
    pub asked: WheelGesture,
}

/// A key asked over the lanes while another gesture holds it.
pub type WheelKeysError = GestureKeysError<WheelKey>;

/// A key asked over time's strips while another gesture holds it.
pub type StripKeysError = GestureKeysError<Option<WheelKey>>;

impl<K: GestureKey> fmt::Display for GestureKeysError<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} is held by {}",
            self.key.wheel_text(),
            self.holder.title()
        )
    }
}

impl<K: GestureKey> std::error::Error for GestureKeysError<K> {}

impl<K: GestureKey> GestureKeys<K> {
    /// `zoom` zooms, `along` scrolls time, `fast` hurries.
    ///
    /// # Errors
    ///
    /// [GestureKeysError] when one key is given for two gestures.
    pub fn new(zoom: K, along: K, fast: K) -> Result<Self, GestureKeysError<K>> {
        let pairs = [
            (zoom, WheelGesture::Zoom, along, WheelGesture::Along),
            (zoom, WheelGesture::Zoom, fast, WheelGesture::Fast),
            (along, WheelGesture::Along, fast, WheelGesture::Fast),
        ];
        match pairs.into_iter().find(|(a, _, b, _)| a == b) {
            Some((key, holder, _, asked)) => Err(GestureKeysError { key, holder, asked }),
            None => Ok(Self { zoom, along, fast }),
        }
    }

    /// The key that zooms time.
    pub fn zoom(self) -> K {
        self.zoom
    }

    /// The key that scrolls time.
    pub fn along(self) -> K {
        self.along
    }

    /// The key that moves [FAST_WHEEL] times as far.
    pub fn fast(self) -> K {
        self.fast
    }

    /// The key of `gesture`.
    pub fn key(self, gesture: WheelGesture) -> K {
        match gesture {
            WheelGesture::Zoom => self.zoom,
            WheelGesture::Along => self.along,
            WheelGesture::Fast => self.fast,
        }
    }

    /// The gesture `key` does, if any.
    pub fn gesture(self, key: K) -> Option<WheelGesture> {
        WheelGesture::ALL.into_iter().find(|g| self.key(*g) == key)
    }

    /// These keys with `key` for `gesture`, bound by hand.
    ///
    /// # Errors
    ///
    /// [GestureKeysError] naming the gesture that holds `key` already: bind that one to another key first.
    pub fn with(self, gesture: WheelGesture, key: K) -> Result<Self, GestureKeysError<K>> {
        if let Some(holder) = self.gesture(key).filter(|h| *h != gesture) {
            return Err(GestureKeysError {
                key,
                holder,
                asked: gesture,
            });
        }
        Ok(self.set(gesture, key))
    }

    /// These keys with `key` for `gesture`, and the gesture that held `key` given `gesture`'s key before, so a
    /// settings page changes one by swapping two. The gesture that changed with it, if any.
    pub fn swapped(self, gesture: WheelGesture, key: K) -> (Self, Option<WheelGesture>) {
        let old = self.key(gesture);
        let holder = self.gesture(key).filter(|h| *h != gesture);
        let keys = self.set(gesture, key);
        (holder.map_or(keys, |h| keys.set(h, old)), holder)
    }

    fn set(mut self, gesture: WheelGesture, key: K) -> Self {
        match gesture {
            WheelGesture::Zoom => self.zoom = key,
            WheelGesture::Along => self.along = key,
            WheelGesture::Fast => self.fast = key,
        }
        self
    }
}

impl WheelKeys {
    /// The preset these keys are, if they are one.
    pub fn preset(self) -> Option<WheelPreset> {
        WheelPreset::ALL.into_iter().find(|p| p.keys() == self)
    }
}

impl StripKeys {
    /// The preset these keys are, if they are one.
    pub fn preset(self) -> Option<WheelPreset> {
        WheelPreset::ALL
            .into_iter()
            .find(|p| p.strip_keys() == self)
    }
}

impl Default for WheelKeys {
    fn default() -> Self {
        WheelPreset::default().keys()
    }
}

impl Default for StripKeys {
    fn default() -> Self {
        WheelPreset::default().strip_keys()
    }
}

/// A named set of [WheelKeys] and [StripKeys].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WheelPreset {
    /// eventfull's: Ctrl zooms, Shift scrolls time, Alt goes faster.
    #[default]
    Eventfull,
    /// DaVinci Resolve's: Ctrl scrolls time, Alt zooms, Shift goes faster.
    Resolve,
}

impl WheelPreset {
    /// Every preset, in the order a settings page lists them.
    pub const ALL: [Self; 2] = [Self::Eventfull, Self::Resolve];

    /// Its stable id, which a host saves its pick by.
    pub fn id(self) -> &'static str {
        match self {
            Self::Eventfull => "eventfull",
            Self::Resolve => "resolve",
        }
    }

    /// The preset with [Self::id] `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    /// What a settings page shows.
    pub fn title(self) -> &'static str {
        match self {
            Self::Eventfull => "eventfull",
            Self::Resolve => "DaVinci Resolve",
        }
    }

    /// Its keys.
    pub fn keys(self) -> WheelKeys {
        match self {
            Self::Eventfull => EVENTFULL_WHEEL,
            Self::Resolve => RESOLVE_WHEEL,
        }
    }

    /// Its keys over time's strips: the plain wheel zooms, the preset's along and fast keys scroll and hurry.
    pub fn strip_keys(self) -> StripKeys {
        match self {
            Self::Eventfull => EVENTFULL_STRIPS,
            Self::Resolve => RESOLVE_STRIPS,
        }
    }
}

const EVENTFULL_WHEEL: WheelKeys = GestureKeys {
    zoom: WheelKey::Command,
    along: WheelKey::Shift,
    fast: WheelKey::Alt,
};
const RESOLVE_WHEEL: WheelKeys = GestureKeys {
    zoom: WheelKey::Alt,
    along: WheelKey::Command,
    fast: WheelKey::Shift,
};
const EVENTFULL_STRIPS: StripKeys = GestureKeys {
    zoom: None,
    along: Some(WheelKey::Shift),
    fast: Some(WheelKey::Alt),
};
const RESOLVE_STRIPS: StripKeys = GestureKeys {
    zoom: None,
    along: Some(WheelKey::Command),
    fast: Some(WheelKey::Shift),
};

/// A strip key as a number, the plain wheel past the three keys.
const fn code(key: Option<WheelKey>) -> u8 {
    match key {
        Some(k) => k as u8,
        None => WheelKey::ALL.len() as u8,
    }
}

/// Whether `keys` holds three keys apart.
const fn apart(keys: [Option<WheelKey>; 3]) -> bool {
    let [a, b, c] = [code(keys[0]), code(keys[1]), code(keys[2])];
    a != b && a != c && b != c
}

const _: () = assert!(
    apart([
        Some(EVENTFULL_WHEEL.zoom),
        Some(EVENTFULL_WHEEL.along),
        Some(EVENTFULL_WHEEL.fast)
    ]),
    "eventfull's wheel keys differ"
);
const _: () = assert!(
    apart([
        Some(RESOLVE_WHEEL.zoom),
        Some(RESOLVE_WHEEL.along),
        Some(RESOLVE_WHEEL.fast)
    ]),
    "Resolve's wheel keys differ"
);
const _: () = assert!(
    apart([
        EVENTFULL_STRIPS.zoom,
        EVENTFULL_STRIPS.along,
        EVENTFULL_STRIPS.fast
    ]),
    "eventfull's strip keys differ"
);
const _: () = assert!(
    apart([
        RESOLVE_STRIPS.zoom,
        RESOLVE_STRIPS.along,
        RESOLVE_STRIPS.fast
    ]),
    "Resolve's strip keys differ"
);

/// One wheel event over one of time's strips.
///
/// A strip is the ruler or a host's strip along time. The deltas are in points as the platform reports them; the flags
/// say which of the host's [StripKeys] gestures its keys ask for.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StripWheel {
    /// Delta across the screen, positive to the right.
    pub dx: f32,
    /// Delta down the screen, positive down.
    pub dy: f32,
    /// The zoom gesture's key held, or none held for the plain wheel's zoom.
    pub zoom: bool,
    /// The along gesture's key held: either delta scrolls time.
    pub along: bool,
    /// The fast gesture's key held: the wheel goes [FAST_WHEEL] times as far.
    pub fast: bool,
}

/// What a wheel event does over one of time's strips: time scrolled and zoomed about the pointer at once.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StripAction {
    /// Points to scroll time along it: positive is later.
    pub time: f32,
    /// Points of wheel turned towards zooming in: positive zooms in.
    pub zoom: f32,
}

/// What the wheel event `w` does over one of time's strips.
///
/// The wheel turned sideways scrolls time, right being later, whatever key is held. Up and down zoom with the zoom
/// gesture asked, up zooming in; with the along gesture either way scrolls time, down and right being later, the larger
/// way only. With neither, up and down do nothing, as over a strip there are no lanes to scroll across. The fast key
/// moves [FAST_WHEEL] times as far.
pub fn strip_wheel(w: StripWheel) -> StripAction {
    let fast = if w.fast { FAST_WHEEL } else { 1.0 };
    // egui reports the content's motion: a wheel turned down moves content up, a negative dy
    let (dx, dy) = (-w.dx * fast, -w.dy * fast);
    if w.along {
        let time = if dx.abs() > dy.abs() { dx } else { dy };
        return StripAction { time, zoom: 0.0 };
    }
    StripAction {
        time: dx,
        zoom: if w.zoom { -dy } else { 0.0 },
    }
}

/// How many times as far the wheel moves with the fast key held.
pub const FAST_WHEEL: f32 = 5.0;
