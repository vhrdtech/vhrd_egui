//! A chart driven as a person would, on its demo page: hover for the card, pin it, zoom by wheel, box and keys, find a
//! layer or a moment from the list; and every chart as a snapshot in both themes.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _, by};
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_chart::{AxisSide, Hit, Mark, Place, Rule, Side, check, hit};
use ve_chart_kinds::science::{Circuit, Model, POWER_MAX};
use ve_demo::pages::chart::{Page, Shown};

const SIZE: Vec2 = vec2(1000.0, 600.0);
/// Longer than the pointer rests before a card, in steps of a sixtieth of a second.
const REST: usize = 20;

type Shows = Harness<'static, Page>;

fn page_on(theme: egui::Theme, shown: Shown) -> Shows {
    let mut h = Harness::builder()
        .with_size(SIZE)
        .with_step_dt(1.0 / 60.0)
        .with_theme(theme)
        .build_ui_state(
            |ui, page: &mut Page| {
                ve_theme::setup(ui.ctx());
                page.ui(ui);
            },
            Page::on(shown),
        );
    h.run_steps(5);
    h
}

fn page(shown: Shown) -> Shows {
    page_on(egui::Theme::Dark, shown)
}

/// The corner of the chart's marks and axes on screen.
fn corner(h: &Shows) -> Pos2 {
    h.get(by().role(Role::GraphicsDocument)).rect().min
}

/// What a reader who cannot see the chart is told of the mark that is read.
fn told(h: &Shows) -> Option<String> {
    h.get(by().role(Role::GraphicsDocument))
        .accesskit_node()
        .value()
}

/// Where a point of the first pane is on screen.
fn at(h: &Shows, values: [f64; 2]) -> Pos2 {
    let place = &h.state().view.scene().panes()[0].place;
    let px = place.px(Side::Left, values).expect("it has a place");
    corner(h) + vec2(px[0] as f32, px[1] as f32)
}

/// The values at the ends of the first pane's axis across.
fn across(h: &Shows) -> [f64; 2] {
    match &h.state().view.scene().panes()[0].place {
        Place::Xy { x, .. } => [x.span().lo(), x.span().hi()],
        _ => panic!("an axis across"),
    }
}

fn point(h: &mut Shows, at: Pos2) {
    h.hover_at(at);
    h.run_steps(REST);
}

fn wheel(h: &mut Shows, turn: Vec2, held: Modifiers) {
    h.event_modifiers(
        Event::MouseWheel {
            source: egui::MouseWheelSource::Wheel,
            unit: egui::MouseWheelUnit::Point,
            delta: turn,
            modifiers: held,
            phase: egui::TouchPhase::Move,
        },
        held,
    );
    h.run_steps(30);
}

fn click(h: &mut Shows, pos: Pos2) {
    h.hover_at(pos);
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.step();
}

fn drag(h: &mut Shows, from: Pos2, to: Pos2, button: PointerButton) {
    let press = |pos, pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.hover_at(from);
    h.step();
    h.event(press(from, true));
    h.step();
    h.hover_at(from.lerp(to, 0.5));
    h.step();
    h.hover_at(to);
    h.step();
    h.event(press(to, false));
    h.run_steps(3);
}

fn key(h: &mut Shows, key: Key) {
    h.key_press(key);
    h.run_steps(2);
}

#[test]
fn every_chart_in_both_themes() {
    let names = ["gain", "jitter", "antenna", "fit", "supply", "errors"];
    let mut results = SnapshotResults::new();
    for (theme, theme_name) in [(egui::Theme::Dark, "dark"), (egui::Theme::Light, "light")] {
        for (shown, name) in Shown::ALL.into_iter().zip(names) {
            let mut h = page_on(theme, shown);
            assert_eq!(
                check(h.state().chart(), h.state().view.scene()),
                [],
                "{name}"
            );
            h.snapshot_options(
                format!("chart_{name}_{theme_name}"),
                &SnapshotOptions::new().max_failed_pixels(40),
            );
            results.extend(h.take_snapshot_results());
        }
    }
}

#[test]
fn the_card_tells_the_mark_and_stays_when_pinned() {
    let mut h = page(Shown::Gain);
    let on = at(&h, [1e3, -0.1]);
    point(&mut h, on);
    let value = told(&h).expect("a mark is read");
    assert!(value.starts_with("before: "), "{value}");
    h.get_by_label_contains("1 kHz");
    h.snapshot_options("chart_card", &SnapshotOptions::new().max_failed_pixels(40));
    // the keyboard is with the chart that was clicked
    click(&mut h, on);
    h.run_steps(2);
    assert!(h.state().clicked.is_some());
    key(&mut h, Key::P);
    h.hover_at(corner(&h) - vec2(40.0, 0.0));
    h.run_steps(REST);
    assert_eq!(h.state().view.pins().len(), 1);
    h.get_by_label("Remove this card").click();
    h.run_steps(2);
    assert!(h.state().view.pins().is_empty());
}

#[test]
fn the_wheel_zooms_with_its_key_or_over_the_numbers() {
    let mut h = page(Shown::Jitter);
    let all = across(&h);
    let on = at(&h, [0.0, 300.0]);
    point(&mut h, on);
    wheel(&mut h, vec2(0.0, 120.0), Modifiers::NONE);
    assert_eq!(across(&h), all, "the wheel alone is the page's");
    wheel(&mut h, vec2(0.0, 120.0), Modifiers::COMMAND);
    let part = across(&h);
    assert!(part[1] - part[0] < 0.8 * (all[1] - all[0]), "{part:?}");
    let still = at(&h, [0.0, 300.0]);
    assert!((still - on).length() < 1.0, "{still} was {on}");
    wheel(&mut h, vec2(0.0, 60.0), Modifiers::SHIFT);
    let moved = across(&h);
    assert!((moved[1] - moved[0] - part[1] + part[0]).abs() < 1e-12);
    assert_ne!(moved, part);
    h.get_by_label("Whole chart").click();
    h.run_steps(3);
    assert_eq!(across(&h), all);
    let rect = h.state().view.scene().panes()[0].rect;
    let below = corner(&h) + vec2(rect.middle()[0], rect.max[1] + 10.0);
    point(&mut h, below);
    wheel(&mut h, vec2(0.0, 120.0), Modifiers::NONE);
    assert!(across(&h)[1] < all[1], "over the numbers it zooms");
}

#[test]
fn a_box_zooms_and_the_middle_button_moves() {
    let mut h = page(Shown::Jitter);
    let all = across(&h);
    let (from, to) = (at(&h, [-10e-9, 800.0]), at(&h, [10e-9, 10.0]));
    drag(&mut h, from, to, PointerButton::Primary);
    let part = across(&h);
    let off = (part[0] + 10e-9).abs().max((part[1] - 10e-9).abs());
    assert!(off < 1e-9, "{part:?}");
    let middle = at(&h, [0.0, 100.0]);
    drag(
        &mut h,
        middle,
        middle + vec2(80.0, 0.0),
        PointerButton::Middle,
    );
    assert!(across(&h)[0] < part[0], "the marks go with the hand");
    let middle = at(&h, [across(&h)[0].midpoint(across(&h)[1]), 100.0]);
    h.hover_at(middle);
    h.step();
    click(&mut h, middle);
    click(&mut h, middle);
    h.run_steps(4);
    assert_eq!(across(&h), all, "a double click shows all");
}

#[test]
fn a_limit_is_dragged_before_anything_else() {
    let mut h = page(Shown::Gain);
    let from = at(&h, [1e3, -3.0]);
    let to = at(&h, [1e3, -10.0]);
    drag(&mut h, from, to, PointerButton::Primary);
    let moved = h.state().chart().panes[0].layers.last().map(|l| &l.mark);
    let Some(Mark::Rule(Rule::Y(value))) = moved else {
        panic!("the limit is the last layer: {moved:?}");
    };
    assert!((value + 10.0).abs() < 0.2, "{value}");
    assert!(h.state().view.view().is_whole(), "no box was drawn");
}

#[test]
fn the_keyboard_reads_pins_and_zooms() {
    let mut h = page(Shown::Jitter);
    h.get(by().role(Role::GraphicsDocument)).focus();
    h.run_steps(2);
    key(&mut h, Key::ArrowRight);
    let first = told(&h).expect("the first key starts to read");
    key(&mut h, Key::ArrowRight);
    let second = told(&h).expect("it goes on");
    assert_ne!(first, second);
    h.key_press_modifiers(Modifiers::SHIFT, Key::N);
    h.run_steps(2);
    let peak = told(&h).expect("the peak before");
    assert_ne!(second, peak);
    key(&mut h, Key::P);
    assert_eq!(h.state().view.pins().len(), 1);
    let all = across(&h);
    key(&mut h, Key::Plus);
    assert!(across(&h)[1] - across(&h)[0] < all[1] - all[0]);
    assert_eq!(told(&h), Some(peak), "the reading stays at its mark");
    key(&mut h, Key::Home);
    assert_eq!(across(&h), all);
    key(&mut h, Key::Escape);
    assert_eq!(told(&h), None);
}

#[test]
fn the_list_lights_a_layer_and_marks_a_moment() {
    let mut h = page(Shown::Gain);
    h.get_by_label("after").hover();
    h.run_steps(3);
    h.snapshot_options("chart_lit", &SnapshotOptions::new().max_failed_pixels(40));
    let mut results = h.take_snapshot_results();
    let mut h = page(Shown::Supply);
    h.get_by_label("Motor starts").hover();
    h.run_steps(3);
    h.snapshot_options(
        "chart_moment",
        &SnapshotOptions::new().max_failed_pixels(40),
    );
    results.extend(h.take_snapshot_results());
}

#[test]
fn the_grid_button_takes_the_fine_lines_away() {
    let mut h = page(Shown::Gain);
    let lines = |h: &Shows| h.state().view.scene().shapes().len();
    let before = lines(&h);
    h.get_by_label("Fine grid lines").click();
    h.run_steps(3);
    assert!(lines(&h) < before);
    assert_eq!(h.state().view.view().fine_lines, Some(false));
    h.get_by_label("Fine grid lines").click();
    h.run_steps(3);
    assert_eq!(lines(&h), before);
}

#[test]
fn the_svg_is_the_chart_on_screen() {
    let mut h = page(Shown::Fit);
    h.get_by_label("Copy as SVG").click();
    h.step();
    let copied = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        });
    let svg = copied.expect("the button copies");
    assert!(svg.starts_with("<svg"));
    let scene = h.state().view.scene();
    for (_, text) in scene.texts() {
        assert!(
            svg.contains(scene.text(text.run)),
            "{}",
            scene.text(text.run)
        );
    }
}

#[test]
fn every_sample_of_a_million_is_within_reach() {
    let h = page(Shown::Supply);
    let (chart, scene) = (h.state().chart(), h.state().view.scene());
    let on = at(&h, [5_000.0, 3.3]) - corner(&h);
    let found: Option<Hit> = hit(chart, scene, on.into(), 20.0);
    assert!(found.is_some_and(|h| h.row.is_some()));
    assert!(chart.axis(1, AxisSide::Up).is_some(), "both panes share it");
}

#[test]
fn a_power_of_ten_has_its_raised_minus() {
    let h = page(Shown::Gain);
    let size = egui::FontId::proportional(12.0);
    for letter in "10⁻⁶".chars() {
        let has = h.ctx.fonts_mut(|fonts| fonts.has_glyph(&size, letter));
        assert!(has, "a glyph for {letter}");
    }
    let has_all = h
        .ctx
        .fonts_mut(|fonts| fonts.has_glyph(&size, '\u{10fffd}'));
    assert!(!has_all, "a letter that no font has is not found");
}

#[test]
fn every_equation_and_circuit_has_its_letters() {
    let bent = [false, true].into_iter().flat_map(|base| {
        [
            Model::Decay { base },
            Model::Gaussian { base },
            Model::Lorentzian { base },
        ]
    });
    let models = [
        Model::Line,
        Model::Polynomial(POWER_MAX),
        Model::Saturation,
        Model::Power,
    ];
    let circuits = [
        Circuit::Arc,
        Circuit::FlatArc,
        Circuit::Diffusion,
        Circuit::FlatDiffusion,
        Circuit::TwoArcs,
        Circuit::TwoFlatArcs,
    ];
    let texts = models.into_iter().chain(bent).map(Model::equation);
    let texts = texts.chain(circuits.iter().map(ToString::to_string));
    let h = page(Shown::Fit);
    let size = egui::FontId::proportional(12.0);
    let missing: String = texts
        .collect::<String>()
        .chars()
        .filter(|letter| !h.ctx.fonts_mut(|fonts| fonts.has_glyph(&size, *letter)))
        .collect();
    assert_eq!(missing, "", "no font has these");
}

/// An app without `ve_theme::setup` gets the raised minus from the chart, and the pass without it is drawn again.
#[test]
fn a_chart_brings_the_raised_minus_where_the_theme_did_not() {
    let ctx = egui::Context::default();
    let font = egui::FontId::proportional(12.0);
    let mut page = Page::on(Shown::Gain);
    let mut had = Vec::new();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        had.push(ui.ctx().fonts_mut(|fonts| fonts.has_glyph(&font, '⁻')));
        page.ui(ui);
    });
    // nothing is painted here
    out.textures_delta.clear();
    assert_eq!(had, [false, true]);
}
