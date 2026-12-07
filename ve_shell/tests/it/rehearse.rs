//! OS-3: the swap rehearsal from the Debug window. A rehearsal that would reclaim depends on the machine's
//! cgroups and swap, so these drive the paths every machine takes: a refusal, and the button while one runs.

use std::time::{Duration, Instant};

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_shell::{RehearsalOutcome, RehearsalSettings};

use crate::{App, click, harness_with};

/// Settings the rehearsal refuses before it looks at the machine.
fn refused() -> RehearsalSettings {
    RehearsalSettings {
        frames: 0,
        ..RehearsalSettings::default()
    }
}

/// Steps until the rehearsal's thread is done and the shell took its outcome; the thread wakes the UI.
fn until_done(h: &mut Harness<'_, App>) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while h.state().review().shell.rehearsal_running().is_some() {
        assert!(
            Instant::now() < deadline,
            "the rehearsal's thread never answered"
        );
        std::thread::yield_now();
        h.step();
    }
    h.run();
}

#[test]
fn a_refused_rehearsal_says_why_in_the_debug_window() {
    let options = crate::review::options().rehearsal(refused());
    let mut h = harness_with(options, None, vec2(1600.0, 900.0), Theme::Dark);
    click(&mut h, "Windows");
    click(&mut h, "Debug");
    h.get_by_label("Swap rehearsal").click();
    h.run();
    h.get_by_label("No rehearsal yet");
    h.get_by_label("Rehearse a swap-out").click();
    h.step();
    until_done(&mut h);
    h.get_by_label_contains("swap rehearsal refused: settings out of range");
    let shell = &mut h.state_mut().review_mut().shell;
    let outcome = shell.rehearsal_finished().map(ToString::to_string);
    assert!(
        outcome.as_deref().is_some_and(|o| o.contains("refused")),
        "{outcome:?}"
    );
    assert!(shell.rehearsal_finished().is_none(), "handed out once");
}

#[test]
fn the_host_starts_a_rehearsal_and_gets_its_outcome_once() {
    let options = crate::review::options().rehearsal(refused());
    let mut h = harness_with(options, None, vec2(1600.0, 900.0), Theme::Dark);
    h.state_mut().review_mut().shell.rehearse();
    assert!(h.state().review().shell.rehearsal_running().is_some());
    until_done(&mut h);
    let shell = &mut h.state_mut().review_mut().shell;
    assert!(matches!(
        shell.rehearsal_finished(),
        Some(RehearsalOutcome::Refused(_))
    ));
}
