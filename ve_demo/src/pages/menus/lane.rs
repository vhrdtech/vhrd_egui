//! The sample lane: its kinds, its settings, what does not apply to it and why.

use egui::{Color32, Ui, vec2};
use ve_theme::menu::{
    ColorMap, ColorPick, Header, IconButton, Level, LinkButton, Picture, StateMark, Swatch, footer,
};
use ve_theme::paint::{self, Gradient};

use super::pictures;

/// The scale of levels ends this far under the loudest, dB.
const SCALE_DB: f32 = 120.0;
/// The spans a heat map offers, dB.
const SPANS_DB: [f32; 4] = [60.0, 80.0, 90.0, 120.0];
/// The sample sound's rate, samples per ms.
const RATE_PER_MS: f32 = 48.0;
/// How far the sample's analysis has come: it never ends, so that its pie stays to be seen.
const DONE: f32 = 0.38;

/// What a sample lane shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Sound,
    Rail,
    HeatMap,
    Can,
}

impl Kind {
    pub(super) const ALL: [Self; 4] = [Self::Sound, Self::Rail, Self::HeatMap, Self::Can];

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Sound => "Sound",
            Self::Rail => "Series",
            Self::HeatMap => "Heat map",
            Self::Can => "Events",
        }
    }

    pub(super) fn about(self) -> &'static str {
        match self {
            Self::Sound => "Two channels at a steady rate",
            Self::Rail => "One value per sample",
            Self::HeatMap => "A computed spectrogram",
            Self::Can => "CAN frames",
        }
    }

    pub(super) fn plural(self) -> &'static str {
        match self {
            Self::Sound | Self::Rail => "a series",
            Self::HeatMap => "a heat map",
            Self::Can => "an events lane",
        }
    }

    pub(super) fn is_series(self) -> bool {
        matches!(self, Self::Sound | Self::Rail)
    }

    fn name(self) -> (&'static str, &'static str) {
        match self {
            Self::Sound => ("Mic", "sound · i16 · 2 channels · 48 kHz"),
            Self::Rail => ("3V3 rail", "series · f32 · V"),
            Self::HeatMap => ("Mic spectrogram", "heat map · 2049 bins to 24 kHz"),
            Self::Can => ("can0 frames", "events · CAN frames · 500 kbit/s"),
        }
    }

    /// A value of the lane, for the digits.
    pub(super) fn value(self) -> &'static str {
        match self {
            Self::Sound => "0.68213",
            Self::Rail => "3.30127",
            Self::HeatMap => "-37.2184",
            Self::Can => "24.1875",
        }
    }
}

/// A setting of a lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Form,
    Sizes,
    Channels,
    Rows,
    Color,
    Map,
    Levels,
    Flip,
    Digits,
    From,
    Width,
    Cursor,
}

impl Item {
    pub(super) const LOOK: [Self; 8] = [
        Self::Form,
        Self::Sizes,
        Self::Channels,
        Self::Rows,
        Self::Color,
        Self::Map,
        Self::Levels,
        Self::Flip,
    ];
    pub(super) const NUMBERS: [Self; 4] = [Self::Digits, Self::From, Self::Width, Self::Cursor];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Form => "Draw as",
            Self::Sizes => "Row sizes",
            Self::Channels => "Channels",
            Self::Rows => "Rows",
            Self::Color => "Colour",
            Self::Map => "Colours",
            Self::Levels => "Levels",
            Self::Flip => "Low end",
            Self::Digits => "Digits",
            Self::From => "Count over",
            Self::Width => "Width",
            Self::Cursor => "At cursor",
        }
    }
}

/// The lane's settings: each index is the choice's place in its list.
pub(super) struct Lane {
    pub(super) kind: Kind,
    pub(super) form: usize,
    pub(super) icon_row: f32,
    pub(super) channels: usize,
    pub(super) rows: u32,
    pub(super) all_rows: bool,
    pub(super) palette: Vec<Swatch>,
    pub(super) color: ColorPick,
    pub(super) maps: Vec<ColorMap>,
    pub(super) map: usize,
    pub(super) levels: Vec<Level>,
    pub(super) level: usize,
    pub(super) flip: bool,
    pub(super) digits: usize,
    pub(super) from: usize,
    pub(super) width: usize,
    pub(super) cursor: usize,
    pub(super) fft: usize,
    pub(super) overlap: usize,
    pub(super) window: usize,
    pub(super) more: bool,
    pub(super) started: Option<&'static str>,
    pinned: bool,
}

impl Default for Lane {
    fn default() -> Self {
        Self::new(Kind::default())
    }
}

impl Lane {
    pub(super) fn new(kind: Kind) -> Self {
        let color = match kind {
            Kind::Sound => 9,
            Kind::Rail => 5,
            Kind::HeatMap => 0,
            Kind::Can => 8,
        };
        Self {
            kind,
            form: 0,
            icon_row: 32.0,
            channels: 0,
            rows: 8,
            all_rows: false,
            palette: palette(color),
            color: ColorPick::Listed(color),
            maps: maps(),
            map: 0,
            levels: SPANS_DB
                .iter()
                .map(|db| Level::new(format!("{db}"), 1.0 - db / SCALE_DB))
                .collect(),
            level: 2,
            flip: false,
            digits: 3,
            from: 0,
            width: 0,
            cursor: 0,
            fft: 4,
            overlap: 2,
            window: 1,
            more: false,
            started: None,
            pinned: false,
        }
    }

    /// Why `item` never applies to a lane of this kind.
    pub(super) fn never(&self, item: Item) -> Option<&'static str> {
        let (series, heat) = (self.kind.is_series(), self.kind == Kind::HeatMap);
        match item {
            Item::Form if heat => Some(
                "A heat map draws its levels as cells: only a series or an events lane draws as icons.",
            ),
            Item::Sizes if heat => Some("Only a lane that draws as icons has an icon row."),
            Item::Channels if heat => Some("A heat map draws its channels as cells."),
            Item::Channels if !series => Some("An events lane has no channels."),
            Item::Channels if self.kind == Kind::Rail => {
                Some("One value per sample: nothing to overlay or split.")
            }
            Item::Rows if self.kind != Kind::Can => Some("Only items that overlap take rows."),
            Item::Color if heat => {
                Some("A heat map draws its levels in its colour map, not in a lane colour.")
            }
            Item::Map | Item::Flip if !heat => {
                Some("Only a heat map draws levels in a colour map.")
            }
            Item::Levels if !heat => Some("Only a heat map in decibels has a span of levels."),
            Item::Digits | Item::From | Item::Width if heat => {
                Some("A heat map writes its levels to three digits.")
            }
            Item::From if !series => {
                Some("An events lane counts a decoded float's digits at the float itself.")
            }
            Item::Width if !series => Some("An events lane's decoder writes its own labels."),
            Item::Cursor if heat => {
                Some("A heat map reads the level under the pointer, not at the cursor.")
            }
            Item::Cursor if !series => Some("An events lane has no value between its items."),
            _ => None,
        }
    }

    /// Why `item` does nothing now: its kind, or how the lane is set.
    pub(super) fn off(&self, item: Item) -> Option<&'static str> {
        self.never(item).or_else(|| {
            (item == Item::Sizes && self.form != 2)
                .then_some("Only a lane drawn as icons and data has two rows: choose Both above.")
        })
    }

    pub(super) fn state(&self) -> StateMark {
        if self.kind == Kind::HeatMap {
            StateMark::at(DONE)
        } else {
            StateMark::Done
        }
    }

    pub(super) fn state_text(&self) -> String {
        if self.kind == Kind::HeatMap {
            format!("computing: {:.0} %", 100.0 * DONE)
        } else {
            "done".to_owned()
        }
    }

    pub(super) fn header(&mut self, ui: &mut Ui) {
        let (name, sub) = self.kind.name();
        let mut header = Header::new(name).subtitle(sub);
        header = if self.kind == Kind::HeatMap {
            header
                .color_map(self.map_gradient().clone())
                .state(self.state(), self.state_text())
        } else {
            header.color(self.color())
        };
        header.show(ui, |ui| {
            ui.add(
                IconButton::new(pictures::eye(), "Hide lane")
                    .tooltip("Hide lane: left out until it is shown again."),
            );
            let pin = IconButton::new(pictures::pin(), "Pin")
                .on(self.pinned)
                .tooltip("Pin: the lane stays while the others scroll.");
            if ui.add(pin).clicked() {
                self.pinned = !self.pinned;
            }
        });
    }

    pub(super) fn footer(&mut self, ui: &mut Ui) {
        footer(
            ui,
            |ui| {
                ui.add(
                    LinkButton::new("Hidden: 2")
                        .picture(pictures::open())
                        .tooltip("The lanes left out."),
                );
                ui.add(
                    LinkButton::new("Reset size")
                        .picture(pictures::size())
                        .tooltip("The lane's size back to its default.")
                        .disabled_because(Some(
                            "The lane has its default size: a drag on its lower edge sets it.",
                        )),
                );
            },
            |ui| {
                ui.add(
                    LinkButton::new("Sync lock")
                        .picture(pictures::lock())
                        .disabled_because(Some(
                            "Only an edit track holds clips a ripple can move.",
                        )),
                );
            },
        );
    }

    pub(super) fn color(&self) -> Color32 {
        self.color.color(&self.palette).unwrap_or(Color32::GRAY)
    }

    pub(super) fn color_picture(&self) -> Picture {
        let color = self.color();
        Picture::painted(vec2(13.0, 13.0), move |painter, rect, _ink| {
            painter.rect_filled(rect, 3.0, color);
        })
    }

    pub(super) fn map_gradient(&self) -> &Gradient {
        &self.maps[self.map].gradient
    }

    pub(super) fn map_picture(&self) -> Picture {
        let map = self.map_gradient().clone();
        Picture::painted(vec2(44.0, 9.0), move |painter, rect, _ink| {
            let ramp = paint::linear(map.clone(), rect.left_center(), rect.right_center());
            paint::fill(painter, rect, 2.0, ramp);
        })
    }

    pub(super) fn form_text(&self) -> &'static str {
        ["as its kind", "icons", "icons and data"][self.form]
    }

    pub(super) fn channels_text(&self) -> &'static str {
        ["auto", "overlaid", "stacked"][self.channels]
    }

    pub(super) fn cursor_text(&self) -> &'static str {
        ["held", "interpolated", "neighbours"][self.cursor]
    }

    pub(super) fn rows_text(&self) -> String {
        if self.all_rows {
            "all".to_owned()
        } else {
            format!("fold after {}", self.rows)
        }
    }

    /// The FFT size and the time it spans.
    pub(super) fn fft_text(&self) -> String {
        let size = fft_size(self.fft);
        let ms = size as f32 / RATE_PER_MS;
        if ms < 1000.0 {
            format!("{size} · {ms:.1} ms")
        } else {
            format!("{size} · {:.1} s", ms / 1000.0)
        }
    }
}

/// The FFT size at a stop of its slider, from 256 on.
pub(super) fn fft_size(stop: usize) -> usize {
    256 << stop
}

/// eventfull's lane colours; the last three mark faults.
fn palette(default: usize) -> Vec<Swatch> {
    let colors = [
        ("blue", 0x63b1fd),
        ("orange", 0xfdb12c),
        ("green", 0x75b46c),
        ("purple", 0xb94dfb),
        ("olive", 0xd5ec6e),
        ("sky", 0x3499ba),
        ("vermilion", 0xfe701b),
        ("teal", 0x78f1f8),
        ("magenta", 0xd266a1),
        ("violet", 0x9983e9),
        ("brown", 0xa3876e),
        ("grey", 0xb0bbc9),
        ("fault red", 0xff2041),
        ("fault pink", 0xff8b9a),
        ("fault rose", 0xfec4b5),
    ];
    colors
        .into_iter()
        .enumerate()
        .map(|(i, (name, hex))| {
            let mut swatch = Swatch::new(name, rgb(hex));
            if i == default {
                swatch.tooltip = format!("{name}, picked by the lane's name");
            }
            swatch
        })
        .collect()
}

fn maps() -> Vec<ColorMap> {
    let maps: [(&str, &[u32]); 7] = [
        (
            "magma",
            &[
                0x000004, 0x1c1044, 0x4f127b, 0x812581, 0xb5367a, 0xe55064, 0xfb8761, 0xfec287,
                0xfcfdbf,
            ],
        ),
        (
            "red-purple",
            &[0xfff7f3, 0xfcc5c0, 0xf768a1, 0xae017e, 0x49006a],
        ),
        (
            "viridis",
            &[0x440154, 0x3e4a89, 0x26828e, 0x35b779, 0xb4de2c, 0xfde725],
        ),
        (
            "inferno",
            &[0x000004, 0x4b0c6b, 0xa52c60, 0xed6925, 0xf7d03c, 0xfcffa4],
        ),
        (
            "plasma",
            &[0x0d0887, 0x7301a8, 0xbd3786, 0xed7953, 0xfdc926, 0xf0f921],
        ),
        (
            "cividis",
            &[0x00204d, 0x575c6d, 0x8a8779, 0xc4b56c, 0xffea46],
        ),
        ("grey", &[0x000000, 0xffffff]),
    ];
    maps.into_iter()
        .map(|(name, colors)| {
            let colors: Vec<_> = colors.iter().copied().map(rgb).collect();
            ColorMap::new(name, Gradient::even(&colors))
        })
        .collect()
}

fn rgb(hex: u32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgb(r, g, b)
}
