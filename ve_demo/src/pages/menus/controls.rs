//! The sample lane's controls, the same rows in all three arrangements.

use egui::Ui;
use ve_theme::menu::{
    ColorMapRow, ColorRow, CountField, DigitsPicker, LevelBar, LinkButton, Picture, Row, SplitBar,
    StopSlider, Tile, Tiles,
};
use ve_theme::props::Segmented;

use super::lane::{Item, Kind, Lane, fft_size};
use super::pictures;

/// The height the icon row and the data row share, points, and what the icon row may take of it.
const LANE_HEIGHT: f32 = 149.0;
const ICON_ROW: std::ops::RangeInclusive<f32> = 16.0..=110.0;
/// The stops of the FFT size.
const FFT_STOPS: usize = 16;
/// Room for "8388608 · 174.8 s", points.
const FFT_VALUE_WIDTH: f32 = 112.0;
const ROWS_MAX: u32 = 99;
/// The palette's colours for faults start here.
const FAULTS: usize = 12;
/// Height of a tile beside the tabs, points.
const TALL_TILE: f32 = 52.0;

/// The row of `item`: off with the lane's reason, its label `width` points wide when set.
fn row(lane: &Lane, item: Item, width: Option<f32>) -> Row {
    labelled(item.name(), width).disabled_because(lane.off(item))
}

fn labelled(label: &str, width: Option<f32>) -> Row {
    let row = Row::new(label);
    match width {
        Some(width) => row.label_width(width),
        None => row,
    }
}

type Choice = (Option<fn() -> Picture>, &'static str, &'static str);

/// `pick` out of `choices`, each a picture, a label and a tooltip.
fn choose(ui: &mut Ui, pick: &mut usize, choices: &[Choice]) {
    let mut segmented = Segmented::new(pick).in_menu();
    for (i, (picture, label, tooltip)) in choices.iter().enumerate() {
        segmented = match picture {
            Some(picture) => segmented.picture_item(i, picture(), *label, *tooltip),
            None => segmented.item(i, *label, *tooltip),
        };
    }
    segmented.show(ui);
}

pub(super) fn look_rows(ui: &mut Ui, lane: &mut Lane, items: &[Item], width: Option<f32>) {
    for &item in items {
        let row = row(lane, item, width);
        match item {
            Item::Form => {
                let own: Choice = match lane.kind {
                    Kind::Can => (Some(pictures::marks), "Marks", "As its kind draws it."),
                    Kind::HeatMap => (Some(pictures::heat), "Cells", "As its kind draws it."),
                    Kind::Sound | Kind::Rail => {
                        (Some(pictures::line), "Line", "As its kind draws it.")
                    }
                };
                row.show(ui, |ui| {
                    let icons = "Small icons of the value at regular times.";
                    let both = "A row of icons over the data, on one time axis.";
                    let choices = [
                        own,
                        (Some(pictures::icons), "Icons", icons),
                        (Some(pictures::both), "Both", both),
                    ];
                    choose(ui, &mut lane.form, &choices);
                });
            }
            Item::Sizes => {
                row.show(ui, |ui| {
                    let icons = format!("{}", lane.icon_row);
                    let data = format!("data {} pt", LANE_HEIGHT - lane.icon_row);
                    ui.add(
                        SplitBar::new("Row sizes", &mut lane.icon_row, LANE_HEIGHT, ICON_ROW)
                            .text(icons, data)
                            .tooltip("Drag the line between the icon row and the data row."),
                    );
                });
            }
            Item::Channels => {
                row.show(ui, |ui| {
                    let auto = "Up to two overlaid, three or more a lane each.";
                    let stacked = "One lane per channel, each on the same scale.";
                    let choices: [Choice; 3] = [
                        (Some(pictures::auto), "Auto", auto),
                        (
                            Some(pictures::over),
                            "Overlaid",
                            "All channels on one scale.",
                        ),
                        (Some(pictures::stack), "Stacked", stacked),
                    ];
                    choose(ui, &mut lane.channels, &choices);
                });
            }
            Item::Rows => {
                row.tooltip("Rows past this many fold into the last one.")
                    .show(ui, |ui| fold_rows(ui, lane));
            }
            Item::Color => {
                row.show(ui, |ui| {
                    ColorRow::new(&mut lane.color, &lane.palette)
                        .divide_before(FAULTS)
                        .own("A colour of its own")
                        .show(ui);
                });
            }
            Item::Map => {
                row.show(ui, |ui| {
                    ColorMapRow::new(&mut lane.map, &lane.maps).show(ui)
                });
            }
            Item::Levels => {
                row.show(ui, |ui| {
                    let map = &lane.maps[lane.map].gradient;
                    ui.add(
                        LevelBar::new("Levels", &mut lane.level, &lane.levels, map)
                            .caption("dB below top")
                            .tooltip("How far below the loudest level the colours reach."),
                    );
                });
            }
            Item::Flip => {
                row.show(ui, |ui| {
                    Segmented::new(&mut lane.flip)
                        .in_menu()
                        .picture_item(false, pictures::up(), "Bottom", "As a spectrogram")
                        .picture_item(true, pictures::down(), "Top", "As a list")
                        .show(ui);
                });
            }
            Item::Digits | Item::From | Item::Width | Item::Cursor => {}
        }
    }
}

fn fold_rows(ui: &mut Ui, lane: &mut Lane) {
    let all = lane.all_rows.then_some("all");
    let count = CountField::new("Rows", &mut lane.rows, 1..=ROWS_MAX).text(all);
    if ui.add(count).changed() {
        lane.all_rows = false;
    }
    let show_all = LinkButton::new("Show all").on(lane.all_rows);
    if ui.add(show_all).clicked() {
        lane.all_rows = !lane.all_rows;
    }
}

pub(super) fn number_rows(ui: &mut Ui, lane: &mut Lane, items: &[Item], width: Option<f32>) {
    for &item in items {
        let row = row(lane, item, width);
        match item {
            Item::Digits => {
                row.show(ui, |ui| {
                    let tip = format!(
                        "{} significant digits on the lane, {} at the cursor. Click a digit to end there.",
                        lane.digits,
                        lane.digits + 1
                    );
                    ui.add(
                        DigitsPicker::new("Digits", &mut lane.digits, lane.kind.value())
                            .tooltip(tip),
                    );
                });
            }
            Item::From => {
                row.show(ui, |ui| {
                    Segmented::new(&mut lane.from)
                        .in_menu()
                        .digits()
                        .item(0, "span 1000.100", "Over the range's span")
                        .item(1, "bound 1000", "At the range's larger bound only")
                        .show(ui);
                });
            }
            Item::Width => {
                row.show(ui, |ui| {
                    Segmented::new(&mut lane.width)
                        .in_menu()
                        .digits()
                        .item(0, "7.5", "As wide as each value needs")
                        .item(1, "␣␣7.5", "Fixed, unused digits as spaces")
                        .item(2, "007.5", "Fixed, unused digits as zeros")
                        .show(ui);
                });
            }
            Item::Cursor => {
                row.show(ui, |ui| {
                    let choices: [Choice; 3] = [
                        (
                            Some(pictures::held),
                            "",
                            "Held: the last sample before the cursor",
                        ),
                        (
                            Some(pictures::interp),
                            "",
                            "Interpolated between the two samples",
                        ),
                        (Some(pictures::neigh), "", "Neighbours: both samples"),
                    ];
                    choose(ui, &mut lane.cursor, &choices);
                });
            }
            _ => {}
        }
    }
}

/// The settings of the analysis that computed the lane.
pub(super) fn result_rows(ui: &mut Ui, lane: &mut Lane, width: Option<f32>) {
    let text = lane.fft_text();
    labelled("FFT size", width).show(ui, |ui| {
        ui.add(
            StopSlider::new(
                "FFT size",
                &mut lane.fft,
                (0..FFT_STOPS).map(|i| fft_size(i).to_string()),
            )
            .value_text(text)
            .value_width(FFT_VALUE_WIDTH)
            .tooltip("Finer in frequency and coarser in time as it grows."),
        );
    });
    labelled("Overlap", width).show(ui, |ui| {
        let overlaps = ["None", "50 %", "75 %", "87.5 %"];
        choose(
            ui,
            &mut lane.overlap,
            &overlaps.map(|label| (None, label, "")),
        );
    });
    labelled("Window", width).show(ui, |ui| {
        let choices: [Choice; 3] = [
            (Some(pictures::rect), "", "Rectangular: the narrowest peaks"),
            (Some(pictures::hann), "", "Hann: the usual choice"),
            (
                Some(pictures::harris),
                "",
                "Blackman-Harris: the lowest sidelobes",
            ),
        ];
        choose(ui, &mut lane.window, &choices);
    });
}

/// An analysis: its picture and name, whether it takes a series, what it does.
type Analysis = (fn() -> Picture, &'static str, bool, &'static str);

const ANALYSES: [Analysis; 9] = [
    (
        pictures::spectrogram,
        "Spectrogram",
        true,
        "This sound's spectrogram, as a lane under it.",
    ),
    (
        pictures::spectrum,
        "Spectrum",
        true,
        "The sound's level against frequency.",
    ),
    (
        pictures::bursts,
        "Bursts",
        true,
        "Cracks, clicks and hits, as a lane under it.",
    ),
    (
        pictures::xy,
        "XY with",
        true,
        "This lane across, the one picked up.",
    ),
    (pictures::split, "Split", true, "A track of each channel."),
    (
        pictures::rate,
        "Rate",
        false,
        "Events per window, as a lane under it.",
    ),
    (
        pictures::table,
        "Table",
        false,
        "The lane's events as a table.",
    ),
    (
        pictures::histogram,
        "Histogram",
        false,
        "The distribution of a number.",
    ),
    (
        pictures::filter,
        "Filter",
        false,
        "The events whose field is in a range.",
    ),
];

fn analysis_off(lane: &Lane, (_, name, series, _): &Analysis) -> Option<&'static str> {
    if *series != lane.kind.is_series() {
        return Some(if *series {
            "Needs samples: a series or a sound lane."
        } else {
            "Needs events: this lane has none."
        });
    }
    match *name {
        "Spectrogram" | "Spectrum" if lane.kind == Kind::Rail => {
            Some("Needs a sound: a series at a steady rate, in full scale.")
        }
        "Split" if lane.kind == Kind::Rail => Some("This lane has one channel: nothing to split."),
        _ => None,
    }
}

/// The analyses as tiles: those for this kind of lane, the others, or all.
pub(super) fn analyse_tiles(ui: &mut Ui, lane: &mut Lane, columns: usize, own: Option<bool>) {
    let shown: Vec<_> = ANALYSES
        .iter()
        .filter(|a| own.is_none_or(|own| own == (a.2 == lane.kind.is_series())))
        .collect();
    let mut tiles = Tiles::new(columns);
    if columns < super::TILES {
        tiles = tiles.height(TALL_TILE);
    }
    for analysis in &shown {
        let (picture, name, _, about) = analysis;
        tiles = tiles.tile(
            Tile::new(picture(), *name)
                .tooltip(*about)
                .disabled_because(analysis_off(lane, analysis)),
        );
    }
    if let Some(i) = tiles.show(ui) {
        lane.started = Some(shown[i].1);
    }
}
