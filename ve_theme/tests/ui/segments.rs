//! The segmented control (THM-58) driven through egui_kittest as a person would, and its gallery page in both themes.

use egui::accesskit::{Role, Toggled};
use egui::{Color32, Rect, Shape, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::segments::{Segment, SegmentValue, Segments, gallery::SegmentsGallery};

/// One control with every kind of section, and what it answered.
struct Board {
    mode: &'static str,
    grid: bool,
    room: f32,
    bins: f64,
    asked: Vec<&'static str>,
}

const PARKED: &str = "Needs a selection: drag over the time axis";

fn board(room: f32) -> Harness<'static, Board> {
    let state = Board {
        mode: "line",
        grid: false,
        room,
        bins: 40.0,
        asked: Vec::new(),
    };
    let h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(700.0, 300.0))
        .with_theme(Theme::Dark)
        .build_ui_state(
            |ui, b: &mut Board| {
                let out = Segments::new("board")
                    .choice(
                        &b.mode,
                        [
                            ("line", Segment::text("Line", "Draw a line")),
                            ("dots", Segment::text("Dots", "Draw dots")),
                            ("bars", Segment::text("Bars", "Draw bars")),
                        ],
                    )
                    .toggles([("grid", Segment::text("Grid", "Show the grid"), b.grid)])
                    .value(
                        "bins",
                        Segment::text("Bins", "How many bins"),
                        SegmentValue::whole(b.bins, 1.0..=400.0, " bins"),
                    )
                    .actions([
                        ("fit", Segment::text("Fit", "Show everything")),
                        (
                            "zoom",
                            Segment::text("Zoom", "Show it").off_because(Some(PARKED)),
                        ),
                    ])
                    .room(b.room)
                    .show(ui);
                if let Some(key) = out.picked {
                    match key {
                        "line" | "dots" | "bars" => b.mode = key,
                        "grid" => b.grid = !b.grid,
                        _ => b.asked.push(key),
                    }
                }
                if let Some((_, value)) = out.value {
                    b.bins = value;
                }
            },
            state,
        );
    let mut h = h;
    h.run();
    h
}

fn on(h: &Harness<'_, Board>, role: Role, label: &str) -> bool {
    h.get_by_role_and_label(role, label)
        .accesskit_node()
        .toggled()
        == Some(Toggled::True)
}

/// A click picks in a choice, flips a toggle and asks for an action; the roles say which is which.
#[test]
fn a_click_picks_flips_and_asks() {
    let mut h = board(f32::INFINITY);
    assert!(on(&h, Role::RadioButton, "Line"));
    h.get_by_role_and_label(Role::RadioButton, "Dots").click();
    h.run();
    assert_eq!(h.state().mode, "dots");
    assert!(on(&h, Role::RadioButton, "Dots"));
    assert!(!on(&h, Role::RadioButton, "Line"));

    h.get_by_role_and_label(Role::CheckBox, "Grid").click();
    h.run();
    assert!(h.state().grid);
    assert!(on(&h, Role::CheckBox, "Grid"));

    h.get_by_role_and_label(Role::Button, "Fit").click();
    h.run();
    assert_eq!(h.state().asked, ["fit"]);
}

/// How well `text` reads inside `place`: the contrast of its ink against all that is painted under it.
fn contrast_of<S>(h: &Harness<'_, S>, text: &str, place: Rect) -> f32 {
    let mut ground = Color32::BLACK;
    for clipped in &h.output().shapes {
        match &clipped.shape {
            Shape::Rect(r) if r.rect.contains(place.center()) => ground = ground.blend(r.fill),
            Shape::Text(t) if t.galley.text() == text && place.contains(t.pos) => {
                return ve_theme::contrast::contrast(t.fallback_color, ground);
            }
            _ => {}
        }
    }
    panic!("{text} is not painted in {place}");
}

/// What is picked or on reads as well under the pointer and while pressed as without it.
#[test]
fn what_is_on_reads_under_the_pointer() {
    let mut h = board(f32::INFINITY);
    h.get_by_role_and_label(Role::CheckBox, "Grid").click();
    h.run();
    for (role, label) in [(Role::RadioButton, "Line"), (Role::CheckBox, "Grid")] {
        let segment = h.get_by_role_and_label(role, label);
        let place = segment.rect();
        segment.hover();
        h.run();
        let hovered = contrast_of(&h, label, place);
        assert!(hovered >= 4.5, "{label} under the pointer: {hovered}");
        h.drag_at(place.center());
        h.run();
        let pressed = contrast_of(&h, label, place);
        assert!(pressed >= 4.5, "{label} pressed: {pressed}");
        h.remove_cursor();
        h.run();
    }
}

/// What is picked or on and cannot be changed now still shows what it is.
#[test]
fn what_is_on_and_off_reads() {
    for theme in [Theme::Dark, Theme::Light] {
        let h = Harness::builder()
            .with_context_setup(ve_theme::setup)
            .with_size(vec2(300.0, 100.0))
            .with_theme(theme)
            .build_ui(|ui| {
                let segment = |label| Segment::text(label, "Shown").off_because(Some(PARKED));
                let _ = Segments::new("off")
                    .choice(&0, [(0, segment("Line")), (1, segment("Dots"))])
                    .toggles([(2, segment("Grid"), true)])
                    .show(ui);
            });
        for (role, label) in [(Role::RadioButton, "Line"), (Role::CheckBox, "Grid")] {
            let place = h.get_by_role_and_label(role, label).rect();
            let reads = contrast_of(&h, label, place);
            assert!(reads >= 3.0, "{label}, {theme:?}: {reads}");
        }
    }
}

/// A segment that is off keeps its place, takes no click and says why.
#[test]
fn an_off_segment_says_why() {
    let mut h = board(f32::INFINITY);
    let zoom = h.get_by_role_and_label(Role::Button, "Zoom");
    assert!(zoom.accesskit_node().is_disabled());
    zoom.click();
    h.run();
    assert!(h.state().asked.is_empty());
    h.get_by_label("Zoom").hover();
    h.run();
    h.get_by_label_contains(PARKED);
}

/// Out of room the choice becomes a menu showing its pick, and a click in the menu still picks.
#[test]
fn a_choice_out_of_room_becomes_a_menu() {
    let mut h = board(200.0);
    assert!(
        h.query_by_role_and_label(Role::RadioButton, "Dots")
            .is_none(),
        "the choice is still spread out"
    );
    h.get_by_label_contains("Line").click();
    h.run();
    h.get_by_label("Dots").click();
    h.run();
    assert_eq!(h.state().mode, "dots");
}

fn page(theme: Theme, name: &str) {
    let mut gallery = SegmentsGallery::default();
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(620.0, 432.0))
        .with_theme(theme)
        .build_ui(move |ui| {
            let bg = ve_theme::Tokens::of(ui.ctx(), theme).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            gallery.ui(ui);
        });
    h.run();
    h.snapshot(name);
}

#[test]
fn segments_page_dark_snapshot() {
    page(Theme::Dark, "segments_page_dark");
}

#[test]
fn segments_page_light_snapshot() {
    page(Theme::Light, "segments_page_light");
}

/// Controls that fill one width have segments of one width, whatever their words, so two under each other line up.
#[test]
fn segments_that_fill_a_width_are_equally_wide() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(400.0, 200.0))
        .build_ui(|ui| {
            for (id, words) in [
                ("start", ["Below top", "Quietest area"]),
                ("low", ["Bottom", "Top"]),
            ] {
                let items = words.map(|w| (w, Segment::text(w, w)));
                Segments::new(id)
                    .choice(&words[0], items)
                    .fill_width()
                    .show(ui);
            }
        });
    h.run();
    let of = |name| h.get_by_role_and_label(Role::RadioButton, name).rect();
    let widths = ["Below top", "Quietest area", "Bottom", "Top"].map(|name| of(name).width());
    for width in widths {
        assert!((width - widths[0]).abs() <= 1.0, "{widths:?}");
    }
    assert!((of("Quietest area").left() - of("Top").left()).abs() <= 1.0);
}

/// A segment with more words than its share keeps them whole; the others share what is left.
#[test]
fn a_long_segment_keeps_its_words_in_a_filled_width() {
    let long = "A name of many words here";
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(320.0, 100.0))
        .build_ui(move |ui| {
            let items = [long, "One", "Two"].map(|w| (w, Segment::text(w, w)));
            Segments::new("long")
                .choice(&"One", items)
                .fill_width()
                .show(ui);
        });
    h.run();
    let of = |name| h.get_by_role_and_label(Role::RadioButton, name).rect();
    assert!((of("One").width() - of("Two").width()).abs() <= 1.0);
    assert!(of(long).width() > of("One").width());
    assert!(of(long).right() <= of("One").left() + 1.0);
}
