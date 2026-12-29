//! The command palette (CHR-19) driven through egui_kittest as a person would: opened from the top bar's
//! field or Ctrl K, a query typed, keys and clicks. Snapshots `palette_*` show it open in place of the field
//! with "spec" typed, dark and light, at 1x and 2x; after an intended visual change:
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test ui palette`. The pictures compare pixel for pixel, as the
//! top bar's do (see `topbar.rs` for the renderers they were checked on).

use std::cell::RefCell;
use std::rc::Rc;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Theme, UiBuilder, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_basics::BuildInfo;
use ve_basics::actions::{Action, Actions, Fired, Refused, Source};
use ve_theme::Tokens;
use ve_theme::command_palette::{
    Anchor, CommandPalette, Group, INPUT_LABEL, Item, PaletteState, Picked, ROWS_SHOWN_MAX,
};
use ve_theme::topbar::{
    Brand, Desktop, FIELD_LABEL, PALETTE_ACTION, TopBar, TopBarSettings, palette_action,
};

const INFO: BuildInfo = BuildInfo {
    name: "eventfull",
    version: "0.12.11",
    git_sha: "dfd23ca",
    build_time: "18 Nov 2026 10:00",
    debug: false,
    commit_unix: None,
};
/// Seconds per harness frame.
const STEP_DT: f32 = 0.05;
/// Frames to step after a hover, for a tooltip to show.
const TOOLTIP_STEPS: usize = 16;
/// Why Redo is disabled.
const NOTHING_TO_REDO: &str = "Nothing to redo: the last step was undone already";

/// The F1 frame's commands (app-chrome.md), Save and a disabled Redo, and the palette's own action.
fn actions() -> Actions {
    let mut a = Actions::from_list([
        Action::new("track.spectrogram", "Show spectrogram")
            .group("Track")
            .icon("waveform")
            .keys(&["Ctrl+Alt+S"]),
        Action::new("run.levels", "Rebuild spectrogram levels")
            .group("Run")
            .icon("arrows-clockwise"),
        Action::new("app.spectrum_settings", "Spectrogram settings…")
            .group("Settings")
            .icon("gear-six"),
        Action::new("file.save", "Save")
            .group("File")
            .keys(&["Ctrl+S"]),
        Action::new("edit.redo", "Redo")
            .group("Edit")
            .keys(&["Ctrl+Shift+Z"]),
        palette_action(),
    ]);
    // spirit-level: allow(ui-disabled-without-reason) the Err is the reason the palette shows
    a.set_enabled("edit.redo", Err(NOTHING_TO_REDO.into()));
    a
}

/// The F1 frame's tracks and pages.
fn groups() -> [Group<'static>; 2] {
    [
        Group::new("Tracks", '#')
            .item(Item::new("phase-current", "phase current").detail("dev0 · motor"))
            .item(Item::new("rf-spectrum", "rf · spectrum").detail("sdr0")),
        Group::new("Pages", '@')
            .item(Item::new("waterfall", "Waterfall").detail("rf · spectrum"))
            .item(Item::new("overview", "Spectra overview").detail("all tracks")),
    ]
}

/// What the app saw.
#[derive(Default)]
struct Seen {
    fired: Vec<Fired>,
    picked: Vec<Picked>,
    refused: Vec<Refused>,
    closed: usize,
    open: bool,
    query: String,
}

/// An app with the top bar and the palette: Ctrl K and the field toggle it, as an app wires them.
fn harness(theme: Theme, ppp: f32) -> (Harness<'static>, Rc<RefCell<Seen>>) {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let out = seen.clone();
    let mut acts = actions();
    let mut palette = PaletteState::default();
    let settings = TopBarSettings::default();
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(1100.0, 560.0))
        .with_pixels_per_point(ppp)
        .with_step_dt(STEP_DT)
        .with_theme(theme)
        .build_ui(move |ui| {
            let mut s = out.borrow_mut();
            s.refused.extend(acts.handle_input(ui.ctx()));
            let full = ui.ctx().viewport_rect();
            let t = Tokens::of_ui(ui);
            ui.painter().rect_filled(full, 0.0, t.colors.bg);
            let brand = Brand::new("eventfull", &INFO);
            let top = ui
                .scope_builder(UiBuilder::new().max_rect(full), |ui| {
                    ui.allocate_ui(vec2(full.width(), t.chrome.top_bar), |ui| {
                        // pinned: Auto reads the host's desktop and would move the bar per PC
                        TopBar::new(&brand, &settings)
                            .menus(&mut acts)
                            .desktop(Desktop::Stacking)
                            .show(ui)
                    })
                    .inner
                })
                .inner;
            for f in acts.take_fired() {
                if f.id == PALETTE_ACTION {
                    palette.toggle(top.palette_anchor());
                }
                s.fired.push(f);
            }
            let o = CommandPalette::new()
                .actions(&mut acts)
                .groups(groups())
                .show(ui.ctx(), &mut palette);
            s.fired.extend(acts.take_fired());
            s.picked.extend(o.picked);
            s.refused.extend(o.refused);
            s.closed += usize::from(o.closed);
            s.open = palette.is_open();
            s.query = palette.query().to_owned();
        });
    h.run();
    (h, seen)
}

/// A press and release at `p`, as a person clicks.
fn pclick(h: &mut Harness<'_>, p: Pos2) {
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.event(Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run();
}

/// The top bar's field, under the palette when it is open.
fn field(h: &Harness<'_>) -> Pos2 {
    h.query_all_by_label(FIELD_LABEL)
        .next()
        .expect("the field")
        .rect()
        .center()
}

/// Opens the palette with a click on the top bar's field.
fn open(h: &mut Harness<'_>, seen: &Rc<RefCell<Seen>>) {
    let p = field(h);
    pclick(h, p);
    assert!(seen.borrow().open, "a click on the field opens it");
}

fn type_text(h: &mut Harness<'_>, text: &str) {
    h.event(Event::Text(text.to_owned()));
    h.run();
}

fn press(h: &mut Harness<'_>, key: Key) {
    h.key_press(key);
    h.run();
}

fn focused(h: &Harness<'_>, label: &str) -> bool {
    h.query_all_by_label(label)
        .any(|n| n.accesskit_node().is_focused())
}

/// The headings and rows below the bar, top to bottom, among `labels`.
fn order<'l>(h: &Harness<'_>, labels: &[&'l str]) -> Vec<&'l str> {
    let bar = Tokens::dark().chrome.top_bar;
    let mut at: Vec<(f32, &str)> = labels
        .iter()
        .filter_map(|&l| {
            h.query_all_by_label(l)
                .map(|n| n.rect().top())
                .find(|&y| y > bar)
                .map(|y| (y, l))
        })
        .collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    at.into_iter().map(|(_, l)| l).collect()
}

/// The row selected now.
fn selected(h: &Harness<'_>) -> Option<String> {
    h.query_all_by(|n| n.toggled() == Some(egui::accesskit::Toggled::True))
        .find_map(|n| n.accesskit_node().label())
}

/// Every heading and row "spec" finds, in the F1 order: Commands, Tracks, Pages, best first in each.
const SPEC_ORDER: [&str; 8] = [
    "Commands",
    "Spectrogram settings…",
    "Rebuild spectrogram levels",
    "Show spectrogram",
    "Tracks",
    "rf · spectrum",
    "Pages",
    "Spectra overview",
];

/// The task's check: type "spec", see the F1 order, Enter runs, Escape closes and the field has the focus.
#[test]
fn spec_lists_in_the_f1_order_runs_with_enter_and_escape_gives_the_field_back() {
    let (mut h, seen) = harness(Theme::Dark, 1.0);
    open(&mut h, &seen);
    assert!(focused(&h, INPUT_LABEL), "the input takes the keys");
    type_text(&mut h, "spec");
    assert_eq!(seen.borrow().query, "spec");
    assert_eq!(order(&h, &SPEC_ORDER), SPEC_ORDER);
    assert!(
        h.query_by_label("Waterfall").is_none(),
        "no match, not listed"
    );
    assert_eq!(selected(&h).as_deref(), Some("Spectrogram settings…"));

    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::ArrowDown);
    assert_eq!(selected(&h).as_deref(), Some("Show spectrogram"));
    press(&mut h, Key::Enter);
    {
        let s = seen.borrow();
        assert_eq!(s.picked, [Picked::Action("track.spectrogram")]);
        assert!(
            s.fired
                .contains(&Fired::new("track.spectrogram", Source::Palette)),
            "Enter fires the action: {:?}",
            s.fired
        );
        assert!(!s.open, "it closes after a run");
    }
    assert!(focused(&h, FIELD_LABEL), "the field has the focus back");

    open(&mut h, &seen);
    type_text(&mut h, "spec");
    press(&mut h, Key::Escape);
    assert!(!seen.borrow().open, "Escape closes it");
    assert!(focused(&h, FIELD_LABEL), "Escape gives the field the focus");
    assert!(h.query_by_label("Show spectrogram").is_none());
}

/// Ctrl K opens it with the focus in the input, and closes it again.
#[test]
fn ctrl_k_toggles_it() {
    let (mut h, seen) = harness(Theme::Light, 1.0);
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run();
    assert!(seen.borrow().open, "Ctrl K opens it");
    assert!(focused(&h, INPUT_LABEL));
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run();
    assert!(!seen.borrow().open, "Ctrl K closes it");
}

/// Frames an open palette is stepped through while an input method answers it.
const IME_FRAMES: usize = 20;

/// CHR-26: an open palette interrupts the input method only as it takes the focus, not on every frame. A
/// Wayland input method answers each interrupt (egui-winit turns IME off and on) with empty preedits, which
/// are input and paint a frame: a palette that took the focus again each frame repainted without end and
/// starved the event loop until Hyprland called the app unresponsive.
#[test]
fn an_open_palette_does_not_interrupt_the_input_method_every_frame() {
    let (mut h, seen) = harness(Theme::Dark, 1.0);
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.step();
    assert!(seen.borrow().open, "Ctrl K opens it");
    let mut interrupts = 0;
    for _ in 0..IME_FRAMES {
        let ime = h.output().platform_output.ime;
        assert!(ime.is_some(), "the input has the focus and the IME is on");
        if ime.is_some_and(|i| i.should_interrupt_composition) {
            interrupts += 1;
            // The input method's answer, as winit hands it over on Wayland.
            for _ in 0..2 {
                h.event(Event::Ime(egui::ImeEvent::Preedit {
                    text: String::new(),
                    active_range_chars: None,
                }));
            }
        }
        h.step();
    }
    assert!(
        interrupts <= 1,
        "{interrupts} of {IME_FRAMES} frames interrupted the IME"
    );
    assert!(focused(&h, INPUT_LABEL), "the input keeps the focus");
    type_text(&mut h, "spec");
    assert_eq!(
        seen.borrow().query,
        "spec",
        "typing still reaches the input"
    );
}

/// A disabled command stays listed, says why in its row and the footer, and Enter on it is refused.
#[test]
fn a_disabled_command_says_why_and_is_refused() {
    let (mut h, seen) = harness(Theme::Dark, 1.0);
    open(&mut h, &seen);
    type_text(&mut h, "redo");
    assert_eq!(selected(&h).as_deref(), Some("Redo"));
    let why = format!("Cannot run: {NOTHING_TO_REDO}");
    assert!(h.query_by_label(&why).is_some(), "the footer says why");
    press(&mut h, Key::Enter);
    let s = seen.borrow();
    assert!(s.open, "a refused run keeps it open");
    assert!(s.picked.is_empty());
    assert!(
        matches!(
            s.refused.as_slice(),
            [Refused::Disabled {
                id: "edit.redo",
                ..
            }]
        ),
        "{:?}",
        s.refused
    );
}

/// Hovering a disabled row shows why in its tooltip.
#[test]
fn a_disabled_row_explains_itself_on_hover() {
    let (mut h, seen) = harness(Theme::Dark, 1.0);
    open(&mut h, &seen);
    type_text(&mut h, "redo");
    let row = h.get_by_label("Redo").rect().center();
    h.hover_at(row);
    for _ in 0..TOOLTIP_STEPS {
        h.step();
    }
    assert!(
        h.query_all_by_label_contains(NOTHING_TO_REDO)
            .next()
            .is_some(),
        "the tooltip says why"
    );
}

/// A prefix narrows to its group; Tab fills the selected title in after the prefix.
#[test]
fn a_prefix_narrows_and_tab_fills_in() {
    let (mut h, seen) = harness(Theme::Dark, 1.0);
    open(&mut h, &seen);
    type_text(&mut h, "#");
    assert_eq!(
        order(
            &h,
            &[
                "Commands",
                "Tracks",
                "phase current",
                "rf · spectrum",
                "Pages"
            ]
        ),
        ["Tracks", "phase current", "rf · spectrum"]
    );
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Tab);
    assert_eq!(seen.borrow().query, "# rf · spectrum");
    assert!(focused(&h, INPUT_LABEL), "Tab keeps the focus in the input");
    press(&mut h, Key::Enter);
    assert_eq!(
        seen.borrow().picked,
        [Picked::Item {
            group: "Tracks".to_owned(),
            id: "rf-spectrum".to_owned()
        }]
    );
}

/// A click on a row runs it; a click outside the sheet closes it.
#[test]
fn a_click_runs_a_row_and_a_click_outside_closes() {
    let (mut h, seen) = harness(Theme::Dark, 1.0);
    open(&mut h, &seen);
    type_text(&mut h, "@");
    let row = h.get_by_label("Waterfall").rect().center();
    pclick(&mut h, row);
    assert_eq!(
        seen.borrow().picked,
        [Picked::Item {
            group: "Pages".to_owned(),
            id: "waterfall".to_owned()
        }]
    );
    assert!(!seen.borrow().open);

    open(&mut h, &seen);
    pclick(&mut h, Pos2::new(20.0, 500.0));
    assert!(!seen.borrow().open, "a click on the scrim closes it");
    assert!(seen.borrow().picked.len() == 1, "and runs nothing");
}

/// The list shows at most [`ROWS_SHOWN_MAX`] rows; the rest scroll, and the selection scrolls into view.
#[test]
fn the_list_scrolls_past_twelve_rows() {
    let names: Vec<String> = (0..30).map(|i| format!("track {i:02}")).collect();
    let mut group = Group::new("Tracks", '#');
    for n in &names {
        group = group.item(Item::new(n, n));
    }
    let mut state = PaletteState::default();
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(800.0, 1200.0))
        .with_step_dt(STEP_DT)
        .build_ui(|ui| {
            if !state.is_open() {
                state.open(Anchor::window(ui.ctx()));
            }
            CommandPalette::new()
                .group(group.clone())
                .show(ui.ctx(), &mut state);
        });
    h.run();
    let row = Tokens::dark().chrome.row;
    let top = |h: &Harness<'_>, n: &str| h.get_by_label(n).rect().top();
    let first = top(&h, "track 00");
    let window_end = first + ROWS_SHOWN_MAX as f32 * row;
    for _ in 0..3 {
        press(&mut h, Key::PageDown);
    }
    assert_eq!(selected(&h).as_deref(), Some("track 29"));
    let last = h.get_by_label("track 29").rect();
    assert!(
        last.bottom() <= window_end + 1.0,
        "the last row scrolled into the {ROWS_SHOWN_MAX}-row window: {} > {window_end}",
        last.bottom()
    );
    assert!(top(&h, "track 00") < first, "the first rows scrolled out");
}

/// The palette open in place of the top bar's field with "spec" typed.
fn palette_snapshot(theme: Theme, tn: &str, ppp: f32) -> SnapshotResults {
    let (mut h, seen) = harness(theme, ppp);
    open(&mut h, &seen);
    type_text(&mut h, "spec");
    let scale = if ppp > 1.0 { "_2x" } else { "" };
    h.snapshot_options(
        format!("palette_{tn}{scale}"),
        &SnapshotOptions::new().threshold(0.0).max_failed_pixels(0),
    );
    h.take_snapshot_results()
}

#[test]
fn palette_snapshots() {
    let mut results = SnapshotResults::new();
    for (theme, tn) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        for ppp in [1.0, 2.0] {
            results.extend(palette_snapshot(theme, tn, ppp));
        }
    }
}

/// How far the sheet has come in, 0 to 1, on each frame after a click on the field until it rests: it drops
/// into place by the medium space as it fades in.
/// At 4 pixels per point, so the rows' places resolve the drop in quarter points.
fn coming_in(slow: bool) -> Vec<f32> {
    let (mut h, _) = harness(Theme::Dark, 4.0);
    h.ctx.all_styles_mut(|s| s.animation_time = 0.1);
    if slow {
        ve_theme::motion::set_slow(&h.ctx, ve_theme::motion::SLOW_FACTOR);
    }
    let p = field(&h);
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.event(Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    let bar = Tokens::dark().chrome.top_bar;
    let row_top = |h: &Harness<'_>| {
        h.query_all_by_label("Show spectrogram")
            .map(|n| n.rect().top())
            .find(|top| *top > bar)
    };
    let mut tops = Vec::new();
    for _ in 0..40 {
        h.step();
        tops.extend(row_top(&h));
    }
    let rest = *tops.last().expect("the palette opened");
    let drop = Tokens::dark().space.m;
    tops.iter()
        .map(|top| 1.0 - (rest - top) / drop)
        .filter(|f| *f < 1.0)
        .collect()
}

/// The sheet comes in over the panel time with the brand easing, four times as long in slow motion
/// (THM-39).
#[test]
fn the_sheet_comes_in_eased_and_slows_in_slow_motion() {
    let normal = coming_in(false);
    let slowed = coming_in(true);
    let secs = Tokens::dark().motion.panel_secs;
    let frames = (secs / STEP_DT).ceil() as usize;
    assert!(
        normal.len() <= frames,
        "{} frames on the way, {frames} at most: {normal:?}",
        normal.len()
    );
    // the last frames of out-cubic come within a quarter point of the place
    assert!(
        slowed.len() >= 2 * frames,
        "x4: {} frames on the way: {slowed:?}",
        slowed.len()
    );
    let half = slowed[slowed.len() / 2];
    assert!(
        half > 0.7,
        "out-cubic runs ahead, linear would be near 1/2: {half} in {slowed:?}"
    );
}

/// The selection plate glides to the next row (CHR-20): a key repaints for the glide time, none under reduced
/// motion.
#[test]
fn the_selection_plate_glides_between_rows() {
    let (mut h, seen) = harness(Theme::Dark, 1.0);
    open(&mut h, &seen);
    type_text(&mut h, "spec");
    h.ctx.all_styles_mut(|s| s.animation_time = 0.0);
    h.key_press(Key::ArrowDown);
    let still = h.run();
    h.ctx.all_styles_mut(|s| s.animation_time = 0.1);
    h.key_press(Key::ArrowDown);
    let gliding = h.run();
    // 0.12 s in frames of 0.05 s, each moving the glide at most 1/30 s, outlasts a key alone.
    assert!(gliding > still, "glide {gliding} frames, still {still}");
}

/// The plate under the palette's rows: the rectangle in the selection colour that spans `row` across.
fn plate_under(h: &Harness<'_>, row: egui::Rect) -> Option<egui::Rect> {
    fn walk(s: &egui::Shape, fill: egui::Color32, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, fill, out)),
            egui::Shape::Rect(r) if r.fill == fill => out.push(r.rect),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, Tokens::dark().colors.selection, &mut out);
    }
    out.into_iter()
        .find(|r| r.x_range().contains(row.center().x) && r.height() > row.height() * 0.5)
}

/// A row under a moving pointer is selected on the same frame, and the plate is under it at once: hover never
/// glides behind the pointer (keys still glide).
#[test]
fn the_hovered_row_is_selected_with_its_plate_on_the_same_frame() {
    let (mut h, seen) = harness(Theme::Dark, 1.0);
    open(&mut h, &seen);
    type_text(&mut h, "spec");
    h.ctx.all_styles_mut(|s| s.animation_time = 0.1);
    let row = h
        .query_all_by_label("Show spectrogram")
        .find(|n| n.rect().top() > Tokens::dark().chrome.top_bar)
        .expect("the row")
        .rect();
    assert_ne!(selected(&h).as_deref(), Some("Show spectrogram"));
    h.hover_at(row.center());
    h.step();
    assert_eq!(
        selected(&h).as_deref(),
        Some("Show spectrogram"),
        "the hovered row is the selected one on this frame"
    );
    let marked = h
        .query_all_by(|n| n.toggled() == Some(egui::accesskit::Toggled::True))
        .count();
    assert_eq!(marked, 1, "no other row still shows the selection");
    let plate = plate_under(&h, row).expect("the plate");
    assert!(
        (plate.top() - row.top()).abs() <= 1.0,
        "the plate is under the hovered row at once: {plate:?}, row {row:?}"
    );
}

/// The colour of the rendered pixel at `p` (points; the harness renders at one pixel per point).
fn pixel(h: &mut Harness<'_>, p: Pos2) -> egui::Color32 {
    let image = h.render().expect("the wgpu renderer");
    let px = image.get_pixel(p.x as u32, p.y as u32).0;
    egui::Color32::from_rgba_unmultiplied(px[0], px[1], px[2], px[3])
}

/// The frame a click outside closes the palette shows the window as it is underneath: no scrim without its
/// sheet, which flashed over the whole window; the field does not take the focus (its ring) after a click.
#[test]
fn a_click_outside_closes_without_a_flash() {
    let (mut h, seen) = harness(Theme::Dark, 1.0);
    let bg = Tokens::dark().colors.bg;
    let far = Pos2::new(1050.0, 400.0);
    assert_eq!(pixel(&mut h, far), bg, "closed: the window's ground");
    open(&mut h, &seen);
    assert_ne!(pixel(&mut h, far), bg, "open: the scrim");
    let p = Pos2::new(900.0, 500.0);
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.event(Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
    assert!(!seen.borrow().open, "the click closed it");
    // The frame of the release, where the scrim used to show alone.
    h.snapshot("palette_click_away_dark");
    assert_eq!(pixel(&mut h, far), bg, "no scrim in the frame it closes");
    h.run();
    assert!(
        !focused(&h, FIELD_LABEL),
        "no focus ring on the field after a click"
    );
}
