//! Headless UI tests for ve_theme through egui_kittest (THM-5).
//!
//! The gallery renders through wgpu and is pixel-compared against `tests/snapshots/gallery_dark.png` and
//! `gallery_light.png`; AccessKit queries check that the helpers are labelled and carry their tooltips.
//! After an intended visual change: `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test ui` and commit the PNGs.

#[path = "ui/action_button.rs"]
mod action_button;
#[cfg(feature = "icons")]
#[path = "ui/badge_extra.rs"]
mod badge_extra;
#[path = "ui/checklist.rs"]
mod checklist;
#[path = "ui/color_row.rs"]
mod color_row;
#[cfg(feature = "icons")]
#[path = "ui/command_palette.rs"]
mod command_palette;
#[path = "ui/confirm_button.rs"]
mod confirm_button;
#[path = "ui/dialog.rs"]
mod dialog;
#[cfg(feature = "icons")]
#[path = "ui/doc_tabs.rs"]
mod doc_tabs;
#[cfg(feature = "icons")]
#[path = "ui/dynamic_menu.rs"]
mod dynamic_menu;
#[path = "ui/focus.rs"]
mod focus;
#[path = "ui/gradient_button.rs"]
mod gradient_button;
#[cfg(feature = "phosphor")]
#[path = "ui/icon_expand.rs"]
mod icon_expand;
#[path = "ui/loading.rs"]
mod loading;
#[path = "ui/motion.rs"]
mod motion;
#[path = "ui/paint.rs"]
mod paint;
#[path = "ui/red_marks.rs"]
mod red_marks;
#[path = "ui/segments.rs"]
mod segments;
#[path = "ui/tip.rs"]
mod tip;
#[cfg(feature = "icons")]
#[path = "ui/topbar.rs"]
mod topbar;
#[path = "ui/transport.rs"]
mod transport;

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::gallery::Gallery;
use ve_theme::{Tone, UiExt};

fn gallery_snapshot(theme: Theme, name: &str) {
    let mut gallery = Gallery::default();
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(520.0, 900.0))
        .with_theme(theme)
        .build_ui(move |ui| {
            // Cover the whole backbuffer so the snapshot shows the theme's real background.
            let bg = ve_theme::Tokens::of(ui.ctx(), theme).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            gallery.themed(ui, theme);
        });
    h.fit_contents();
    h.run();
    h.snapshot(name);
}

#[test]
fn gallery_dark_snapshot() {
    gallery_snapshot(Theme::Dark, "gallery_dark");
}

#[test]
fn gallery_light_snapshot() {
    gallery_snapshot(Theme::Light, "gallery_light");
}

/// `setup` installs styles egui switches between with the system theme.
#[test]
fn setup_follows_theme() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_theme(Theme::Light)
        .build_ui(|ui| {
            ui.label("x");
        });
    h.run();
    let light = ve_theme::Tokens::light();
    assert_eq!(h.ctx.global_style().visuals.panel_fill, light.colors.bg);
    h.ctx.set_theme(Theme::Dark);
    h.run();
    assert_eq!(
        h.ctx.global_style().visuals.panel_fill,
        ve_theme::Tokens::dark().colors.bg
    );
}

fn hover_tooltip(h: &mut Harness<'_>, label: &str, tooltip: &str) {
    h.get_by_label(label).hover();
    for _ in 0..8 {
        h.step(); // tooltips show after a short delay
    }
    assert!(
        h.query_by_label(tooltip).is_some(),
        "hovering {label:?} must show {tooltip:?}"
    );
}

#[test]
fn helpers_are_accessible_and_have_tooltips() {
    let cases = [
        ("Save", "the main action"),
        ("Delete", "deletes the node"),
        ("online", "node answers pings"),
        ("Signals", "signal list"),
    ];
    for (label, tooltip) in cases {
        let mut h = Harness::builder()
            .with_context_setup(ve_theme::setup)
            .with_size(vec2(400.0, 200.0))
            .build_ui(|ui| {
                ui.primary_button("Save", "the main action");
                ui.danger_button("Delete", "deletes the node");
                ui.badge("online", Tone::Good, "node answers pings");
                ui.section_header("Signals", "signal list");
            });
        h.run();
        hover_tooltip(&mut h, label, tooltip);
    }
}

#[test]
fn buttons_are_buttons_and_click() {
    let clicked = std::rc::Rc::new(std::cell::Cell::new(false));
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .build_ui({
            let clicked = clicked.clone();
            move |ui| {
                if ui.primary_button("Save", "the main action").clicked() {
                    clicked.set(true);
                }
            }
        });
    h.run();
    let node = h.get_by_label("Save");
    assert_eq!(node.accesskit_node().role(), egui::accesskit::Role::Button);
    node.click();
    h.run();
    assert!(clicked.get());
}

#[test]
fn panel_title_bar_returns_right_side_and_title() {
    // egui's `Sides` lays out invisibly on its first frame, so the title's rect is checked once settled.
    let width = std::rc::Rc::new(std::cell::Cell::new(0.0_f32));
    let seen = width.clone();
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .build_ui(move |ui| {
            let r = ui.panel_title_bar("Nodes", "all mesh nodes", |ui| {
                ui.button("Add").on_hover_text("add a node")
            });
            seen.set(r.response.rect.width());
        });
    h.run();
    assert!(width.get() > 0.0, "the title's response has a size");
    h.get_by_label("Nodes");
    h.get_by_label("Add");
}

/// The number font has tabular digits: every digit is as wide as every other.
#[cfg(feature = "fonts")]
#[test]
fn number_font_digits_are_tabular() {
    let widths = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let out = widths.clone();
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .build_ui(move |ui| {
            let mut w = out.borrow_mut();
            w.clear();
            for text in ["1111", "8080", "0123"] {
                let font = ve_theme::number_font(ui.ctx(), 13.0);
                w.push(
                    ui.painter()
                        .layout_no_wrap(text.into(), font, egui::Color32::WHITE)
                        .size()
                        .x,
                );
            }
        });
    h.run();
    h.run();
    let w = widths.borrow();
    assert!(w[0] > 0.0);
    assert!(
        (w[0] - w[1]).abs() < 0.01 && (w[0] - w[2]).abs() < 0.01,
        "{w:?}"
    );
}

/// Every emoji our internal tracker shows for a task or project status, a board or a log kind draws the Noto
/// Emoji glyph, not a box or egui's tag-like pictogram (THM-14).
#[test]
fn status_vocab_emoji_snapshot() {
    let emoji = [
        "✅", "🚧", "🧪", "🐛", "⬜", "📋", "💡", "⛔", "⏳", "🔍", "❌", // task_status
        "🔬", "🛠️", "🏗️", "🚀", "🔧", "⏸️", "🗄️", // project_status
        "🏭", "📐", // board_status
        "💻", "⚖️", "ℹ️", "📝", "👍", "🆕", "🗣️", // log_kinds
    ];
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(360.0, 200.0))
        .with_theme(Theme::Dark)
        .build_ui(move |ui| {
            let bg = ve_theme::Tokens::of(ui.ctx(), Theme::Dark).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            ui.horizontal_wrapped(|ui| {
                for e in emoji {
                    ui.label(egui::RichText::new(e).size(28.0));
                }
            });
        });
    h.fit_contents();
    h.run();
    h.snapshot("status_vocab_emoji");
}

/// Every status tinted by its tone (THM-15): the same glyphs as `status_vocab_emoji_snapshot`, now in
/// colour. `status_icon_with` adds nothing egui's text painting didn't already do: the glyph takes the
/// colour it is drawn with, the same as any other character (no colour-glyph font support to lose).
#[test]
fn status_vocab_color_snapshot() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(420.0, 420.0))
        .with_theme(Theme::Dark)
        .build_ui(move |ui| {
            let bg = ve_theme::Tokens::of(ui.ctx(), Theme::Dark).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            egui::Grid::new("status_colors")
                .spacing(vec2(12.0, 6.0))
                .show(ui, |ui| {
                    for s in ve_theme::STATUS_GLYPHS {
                        ve_theme::status_icon_with(
                            ui,
                            s.glyph,
                            s.tone,
                            format!("{} ({:?})", s.name, s.tone),
                        );
                        ui.label(s.name);
                        ui.end_row();
                    }
                });
        });
    h.fit_contents();
    h.run();
    h.snapshot("status_vocab_color");
}

/// `status_icon` looks a status up by name; a name outside `STATUS_GLYPHS` still shows the bare word
/// (neutral tone) rather than disappearing, and every icon carries its tooltip.
#[test]
fn status_icon_shows_tooltip_and_falls_back_for_unknown_names() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(300.0, 120.0))
        .build_ui(|ui| {
            ve_theme::status_icon(ui, "done", "finished, believed correct");
            ve_theme::status_icon(ui, "not-a-known-status", "an app's own status");
        });
    h.run();
    hover_tooltip(&mut h, "✅", "finished, believed correct");
    h.get_by_label("not-a-known-status");
}

/// Every status glyph stands out from the background it is drawn on, in both themes (THM-16): the neutral
/// ones (📋 planned, 💡 idea, ⬜ stub: most of a task list) were painted in `line_strong`, a hairline colour,
/// and read as no colour at all. Checked as a person would see it, on the colour the frame painted.
#[test]
fn status_glyphs_stand_out_in_both_themes() {
    for theme in [Theme::Dark, Theme::Light] {
        let mut h = Harness::builder()
            .with_context_setup(ve_theme::setup)
            .with_size(vec2(200.0, 80.0))
            .with_theme(theme)
            .build_ui(|ui| {
                ve_theme::status_icon(ui, "planned", "planned");
                ve_theme::status_icon(ui, "done", "done");
            });
        h.run();
        let t = ve_theme::Tokens::of(&h.ctx, theme);
        let painted: Vec<(char, egui::Color32)> = h
            .output()
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(s) => Some((
                    s.galley.job.text.chars().next()?,
                    s.galley.job.sections[0].format.color,
                )),
                _ => None,
            })
            .collect();
        let planned = painted
            .iter()
            .find(|(c, _)| *c == '📋')
            .expect("📋 painted")
            .1;
        assert_eq!(planned, Tone::Neutral.ink(&t));
        assert_eq!(
            planned, t.colors.text_muted,
            "neutral ink is the muted text"
        );
        assert!(
            ve_theme::contrast::contrast(planned, t.colors.bg) >= 3.0,
            "{theme:?}: planned at {:.1}:1",
            ve_theme::contrast::contrast(planned, t.colors.bg)
        );
        let done = painted
            .iter()
            .find(|(c, _)| *c == '✅')
            .expect("✅ painted")
            .1;
        assert_eq!(done, Tone::Good.color(&t));
    }
}

/// The perforated light (CHR-2) at 1x, 1.25x and 2x in both themes: every tone lit, `Off` unlit, the 3 by 3
/// status light, the 4 by 4 and 6 by 6 discs, each beside a label as in a bar. The pixels are the review: holes
/// one pixel apart at 1x, no blur, glow only between lit holes.
fn perforation_snapshot(theme: Theme, ppp: f32, name: &str) -> egui_kittest::SnapshotResults {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(340.0, 90.0))
        .with_pixels_per_point(ppp)
        .with_theme(theme)
        .build_ui(move |ui| {
            let tokens = ve_theme::Tokens::of(ui.ctx(), theme);
            ui.painter()
                .rect_filled(ui.ctx().viewport_rect(), 0.0, tokens.colors.surface);
            for holes in [3, 4, 6] {
                ui.horizontal(|ui| {
                    for tone in [Tone::Good, Tone::Warn, Tone::Crit, Tone::Accent, Tone::Off] {
                        ui.add(ve_theme::PerforatedLight::tone(tone, &tokens).holes(holes));
                        ui.label(format!("{tone:?}"));
                    }
                });
            }
        });
    h.run();
    h.snapshot(name);
    h.take_snapshot_results()
}

#[test]
fn perforation_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        for (ppp, s) in [(1.0, "1x"), (1.25, "1_25x"), (2.0, "2x")] {
            results.extend(perforation_snapshot(
                theme,
                ppp,
                &format!("perforation_{t}_{s}"),
            ));
        }
    }
}

#[cfg(feature = "icons")]
#[path = "icons/mod.rs"]
mod icons;

/// The raised minus of `10⁻⁶` is in the text font within the pass that sets the theme up: no frame shows a box for it.
#[test]
fn a_power_of_ten_has_its_letters_from_the_first_pass() {
    let ctx = egui::Context::default();
    let mut has = Vec::new();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        ve_theme::setup(ui.ctx());
        let font = egui::FontId::proportional(12.0);
        has.push(ui.ctx().fonts_mut(|f| f.has_glyphs(&font, "10⁻⁶")));
    });
    // nothing is painted here
    out.textures_delta.clear();
    assert_eq!(has, [true]);
}
