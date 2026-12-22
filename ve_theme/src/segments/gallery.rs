//! The segmented control's gallery page: every kind of section, the sizes, a bar, a control running out of room.

use std::collections::{BTreeMap, BTreeSet};

use egui::{Button, Popup, Rect, Sense, Ui, pos2, vec2};

use super::picture::{self, Picture};
use super::{Segment, SegmentSize, SegmentValue, Segments, SegmentsResponse};
use crate::{Tokens, UiExt};

/// A segment's name on this page.
type Key = &'static str;
/// A segment's name, picture and hover text.
type Pictured = (Key, Picture, &'static str);

const DIRECTIONS: [Pictured; 2] = [
    ("across", picture::ACROSS, "Time runs across"),
    ("down", picture::DOWN, "Time runs down"),
];
const RULERS: [Pictured; 3] = [
    ("instrument", picture::RULER_INSTRUMENT, "Instrument scale"),
    (
        "vernier",
        picture::RULER_VERNIER,
        "Two scales facing each other",
    ),
    ("compact", picture::RULER_COMPACT, "One compact scale"),
];
const TOOLS: [Pictured; 4] = [
    ("range", picture::RANGE, "Select a time range"),
    ("rectangle", picture::RECT, "Select a rectangle"),
    ("lasso", picture::LASSO, "Select with a lasso"),
    ("stroke", picture::WAVE, "Select with a stroke"),
];
/// The height of the page's bar.
const BAR: f32 = 27.0;
/// The bins a histogram offers.
const BINS_MAX: f64 = 400.0;

/// The page's state: what is picked and on.
#[derive(Clone, Debug)]
pub struct SegmentsGallery {
    /// The pick of each choice, by the choice's name.
    picks: BTreeMap<Key, Key>,
    /// The toggles that are on.
    on: BTreeSet<Key>,
    bins: f64,
    index: f64,
    room: f32,
}

impl Default for SegmentsGallery {
    fn default() -> Self {
        Self {
            picks: BTreeMap::new(),
            on: ["follow", "log x", "log y", "1", "2", "4", "panel"].into(),
            bins: 40.0,
            index: 0.0,
            room: 220.0,
        }
    }
}

impl SegmentsGallery {
    /// The page.
    pub fn ui(&mut self, ui: &mut Ui) {
        ui.muted_label(
            "One piece per subject; a full-height line parts what does different things.",
        );
        ui.section_header("Kinds of sections", "What a click does, by section");
        row(ui, "Choice and menu", |ui| self.head(ui));
        row(ui, "Choice, 16 points", |ui| self.ruler(ui));
        row(ui, "Toggles and a value", |ui| self.axes(ui));
        row(ui, "Actions", |ui| self.actions(ui));
        row(ui, "A stepper", |ui| self.stepper(ui));
        row(ui, "Label and action", |ui| {
            Segments::new("chip")
                .label("name", Segment::text("Range", "What is selected"))
                .actions([(
                    "clear",
                    Segment::picture(picture::CROSS, "clear", "Clear the selection"),
                )])
                .show(ui);
        });
        row(ui, "Toggles side by side", |ui| self.channels(ui));
        row(ui, "24 points", |ui| self.chrome(ui));
        ui.section_header("In a bar", "No outer edge: a piece of the bar");
        self.bar(ui);
        ui.section_header(
            "Too little room",
            "Texts go first, then a choice becomes a menu",
        );
        ui.add(egui::Slider::new(&mut self.room, 60.0..=420.0).text("room"))
            .on_hover_text("The width the control below may take");
        self.narrow(ui);
    }

    fn pick(&self, group: Key, first: Key) -> Key {
        self.picks.get(group).copied().unwrap_or(first)
    }

    fn toggle(&mut self, key: Key) {
        if !self.on.remove(key) {
            self.on.insert(key);
        }
    }

    /// Take the pick of the choice `group` made of `items`, or flip a toggle.
    fn take(&mut self, group: Key, items: &[Pictured], out: &SegmentsResponse<Key>) {
        let Some(key) = out.picked else { return };
        if items.iter().any(|i| i.0 == key) {
            self.picks.insert(group, key);
        } else {
            self.toggle(key);
        }
    }

    fn head(&mut self, ui: &mut Ui) {
        let out = Segments::new("head")
            .choice(&self.pick("head", "across"), pictured(&DIRECTIONS))
            .menus([(
                "settings",
                Segment::picture(picture::GEAR, "settings", "View settings"),
            )])
            .show(ui);
        if out.picked != Some("settings") {
            self.take("head", &DIRECTIONS, &out);
        }
        list(&out, "settings", &["Labels", "Grid", "Fold idle time"]);
    }

    fn ruler(&mut self, ui: &mut Ui) {
        let tip = if self.on.contains("follow") {
            "Following: the cursor stays at its place. Click to stop"
        } else {
            "Follow: the cursor stays at its place"
        };
        let out = Segments::new("ruler")
            .size(SegmentSize::Small)
            .choice(&self.pick("ruler", "instrument"), pictured(&RULERS))
            .toggles([(
                "follow",
                Segment::picture(picture::FOLLOW, "follow", tip),
                self.on.contains("follow"),
            )])
            .show(ui);
        self.take("ruler", &RULERS, &out);
    }

    fn axes(&mut self, ui: &mut Ui) {
        let bins = SegmentValue::whole(self.bins, 1.0..=BINS_MAX, " bins");
        let out = Segments::new("axes")
            .toggles([
                self.text("log x", "Bins of equal ratio"),
                self.text("log y", "A log height axis"),
            ])
            .value(
                "bins",
                Segment::text("bins", "Number of bins: drag or type"),
                bins,
            )
            .show(ui);
        if let Some((_, bins)) = out.value {
            self.bins = bins;
        }
        self.take("axes", &[], &out);
    }

    /// The toggle `key`, its text its name.
    fn text(&self, key: Key, tip: &str) -> (Key, Segment, bool) {
        (key, Segment::text(key, tip), self.on.contains(key))
    }

    fn actions(&mut self, ui: &mut Ui) {
        Segments::new("fit")
            .actions([
                (
                    "fit",
                    Segment::text("Fit selection", "Fit a power law over the selected bins"),
                ),
                (
                    "no fit",
                    Segment::text("No fit", "Take the fit away")
                        .off_because(Some("No law is fitted")),
                ),
                ("clear", Segment::text("Clear", "End the selection")),
            ])
            .show(ui);
    }

    fn stepper(&mut self, ui: &mut Ui) {
        const LAST: f64 = 31.0;
        let first = (self.index <= 0.0).then_some("This is the first element");
        let last = (self.index >= LAST).then_some("This is the last element");
        let out = Segments::new("stepper")
            .actions([(
                "previous",
                Segment::picture(picture::PREVIOUS, "previous", "Previous element")
                    .off_because(first),
            )])
            .value(
                "index",
                Segment::text("index", "Index: drag or type"),
                SegmentValue::whole(self.index, 0.0..=LAST, ""),
            )
            .actions([(
                "next",
                Segment::picture(picture::NEXT, "next", "Next element").off_because(last),
            )])
            .show(ui);
        match out.picked {
            Some("previous") => self.index -= 1.0,
            Some(_) => self.index += 1.0,
            None => {}
        }
        if let Some((_, index)) = out.value {
            self.index = index;
        }
    }

    fn channels(&mut self, ui: &mut Ui) {
        let out = Segments::new("channels")
            .toggles(["1", "2", "3", "4"].map(|c| self.text(c, "Record this channel")))
            .show(ui);
        self.take("channels", &[], &out);
    }

    fn chrome(&mut self, ui: &mut Ui) {
        let out = Segments::new("chrome")
            .size(SegmentSize::Large)
            .actions([(
                "theme",
                Segment::picture(picture::THEME, "theme", "Dark, light or system"),
            )])
            .menus([(
                "settings",
                Segment::picture(picture::GEAR, "settings", "Settings"),
            )])
            .toggles([(
                "panel",
                Segment::picture(
                    picture::PANEL,
                    "right panel",
                    "Show or hide the right panel",
                ),
                self.on.contains("panel"),
            )])
            .show(ui);
        if out.picked == Some("panel") {
            self.toggle("panel");
        }
        list(&out, "settings", &["Dark", "Light"]);
    }

    /// A bar with its controls flush: no outer edges, the bar's own lines between them.
    fn bar(&mut self, ui: &mut Ui) {
        let tokens = Tokens::of_ui(ui);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR), Sense::hover());
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, tokens.colors.surface);
        let top = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 1.0));
        painter.rect_filled(top, 0.0, tokens.colors.line);
        let tools = Segments::new("bar tools")
            .in_bar(BAR)
            .choice(&self.pick("tools", "range"), pictured(&TOOLS))
            .show_at(ui, &painter, rect.min);
        self.take("tools", &TOOLS, &tools);
        let width = Segments::new("bar width")
            .in_bar(BAR)
            .menus([(
                "width",
                Segment::text("10 s", "Width of the window in time"),
            )])
            .show_at(ui, &painter, tools.rect().right_top());
        list(&width, "width", &["1 s", "10 s", "1 min"]);
        let at = width.rect().right_top() + vec2(80.0, 0.0);
        let axes = Segments::new("bar axes")
            .in_bar(BAR)
            .left_line()
            .toggles([
                self.text("log x", "Bins of equal ratio"),
                self.text("log y", "A log height axis"),
            ])
            .show_at(ui, &painter, at);
        self.take("axes", &[], &axes);
    }

    /// The tools with texts in the room set: the texts go first, then the choice becomes a menu.
    fn narrow(&mut self, ui: &mut Ui) {
        let items = TOOLS.map(|(key, p, tip)| (key, Segment::text(key, tip).with_picture(p)));
        let out = Segments::new("narrow")
            .room(self.room)
            .choice(&self.pick("tools", "range"), items)
            .show(ui);
        self.take("tools", &TOOLS, &out);
    }
}

fn pictured(items: &[Pictured]) -> impl Iterator<Item = (Key, Segment)> {
    items
        .iter()
        .map(|&(key, p, tip)| (key, Segment::picture(p, key, tip)))
}

/// A row of the page: what it shows, then the control.
fn row(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    const NAME: f32 = 150.0;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(NAME, 24.0), Sense::hover());
        let ink = Tokens::of_ui(ui).colors.text_muted;
        let font = egui::TextStyle::Body.resolve(ui.style());
        ui.painter().text(
            rect.left_center(),
            egui::Align2::LEFT_CENTER,
            name,
            font,
            ink,
        );
        add(ui);
    });
}

/// The list the menu `key` opens, its entries doing nothing.
fn list(out: &SegmentsResponse<Key>, key: Key, entries: &[&str]) {
    if let Some(menu) = out.segment(&key) {
        Popup::menu(menu).show(|ui| {
            for e in entries {
                ui.add(Button::new(*e));
            }
        });
    }
}
