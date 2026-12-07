//! CHR-29: the shell while the app is surely hidden (chrome only, a Hidden trim after `trim_after`) and on a
//! memory pressure edge (a Pressure trim), with a sure Hidden from the window system and a fake PSI source.

use std::time::{Duration, Instant};

use egui::{Theme, ViewportId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_basics::trim::TrimLevel;
use ve_os::psi::Watcher;
use ve_shell::ResumeSettings;

use crate::{App, click, harness_with};

fn minimize(h: &mut Harness<'_, App>, minimized: bool) {
    h.input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .minimized = Some(minimized);
}

fn last_trim(h: &Harness<'_, App>) -> Option<TrimLevel> {
    h.state().review().shell.last_trim().map(|r| r.level)
}

#[test]
fn surely_hidden_draws_the_chrome_alone_and_trims_once() {
    let resume = ResumeSettings {
        trim_after: Some(Duration::ZERO),
        ..crate::review::options().resume
    };
    let options = crate::review::options().resume(resume);
    let mut h = harness_with(options, None, vec2(1600.0, 900.0), Theme::Dark);
    h.get_by_label("Import…");
    h.get_by_label("Frames");
    assert_eq!(last_trim(&h), None, "shown: no trim");

    minimize(&mut h, true);
    h.run();
    assert!(
        h.state()
            .review()
            .shell
            .presence()
            .is_some_and(|p| p.surely_hidden()),
        "minimized is a sure Hidden"
    );
    assert!(h.query_by_label("Import…").is_none(), "no app slots");
    assert!(h.query_by_label("Frames").is_none(), "no centre");
    h.get_by_label("Windows");
    assert_eq!(last_trim(&h), Some(TrimLevel::Hidden));
    let trimmed = h.state().review().shell.last_trim().map(|r| r.rss_before);
    h.run();
    assert_eq!(
        h.state().review().shell.last_trim().map(|r| r.rss_before),
        trimmed,
        "one trim per stretch of Hidden"
    );

    minimize(&mut h, false);
    h.run();
    h.get_by_label("Import…");
    h.get_by_label("Frames");
}

#[test]
fn the_debug_window_shows_presence_and_pressure() {
    let mut h = harness_with(
        crate::review::options(),
        None,
        vec2(1600.0, 900.0),
        Theme::Dark,
    );
    click(&mut h, "Windows");
    click(&mut h, "Debug");
    h.get_by_label("Presence and pressure").click();
    h.run();
    h.get_by_label_contains("Presence: shown");
    h.get_by_label("window system");
    h.get_by_label("Hyprland");
    h.get_by_label("off in the settings");
    h.get_by_label("Memory pressure: off in the settings");

    minimize(&mut h, true);
    h.run();
    h.get_by_label_contains("Presence: hidden (sure, by the window system)");
    h.get_by_label("minimized");
}

#[test]
fn a_pressure_edge_trims_once_within_the_gap() {
    let (pressure, mut psi) = Watcher::fake(Duration::from_secs(3600));
    let resume = ResumeSettings {
        pressure_trim_gap: Duration::from_secs(3600),
        ..crate::review::options().resume
    };
    let options = crate::review::options()
        .resume(resume)
        .pressure_watcher(pressure);
    let mut h = harness_with(options, None, vec2(1600.0, 900.0), Theme::Dark);
    assert_eq!(last_trim(&h), None);

    psi.fire();
    let deadline = Instant::now() + Duration::from_secs(10);
    while last_trim(&h).is_none() {
        assert!(
            Instant::now() < deadline,
            "the edge never reached the shell"
        );
        std::thread::yield_now();
        h.step();
    }
    assert_eq!(last_trim(&h), Some(TrimLevel::Pressure));
    let first = h.state().review().shell.last_trim().map(|r| r.rss_before);

    click(&mut h, "Windows");
    click(&mut h, "Debug");
    h.get_by_label("Presence and pressure").click();
    h.run();
    h.get_by_label_contains("Memory pressure: 1 edges");
    h.get_by_label("watched, 1 edges");

    psi.fire();
    // The label reads the watcher's edges as it is drawn, the shell acts on them in the frame's logic before:
    // wait until the shell has acted on the second.
    let deadline = Instant::now() + Duration::from_secs(10);
    while h
        .query_by_label_contains("1 within the trim gap")
        .is_none()
    {
        assert!(
            Instant::now() < deadline,
            "the second edge never reached the shell"
        );
        std::thread::yield_now();
        h.step();
    }
    h.get_by_label_contains("Memory pressure: 2 edges");
    assert_eq!(
        h.state().review().shell.last_trim().map(|r| r.rss_before),
        first,
        "no second trim within the gap"
    );
}
