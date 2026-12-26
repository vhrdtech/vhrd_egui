//! The shell's saved state through [`ve_shell::Load`] and [`ve_shell::Save`]: persistence off, a new layout
//! version and fields an older build wrote.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_shell::{Load, MemoryStorage, Save};
use ve_theme::panel::Shown;

use crate::review::options;
use crate::{App, harness, harness_with};

/// The right panel hidden, then saved.
fn saved_with_the_right_panel_hidden() -> MemoryStorage {
    let mut h = harness();
    crate::click(&mut h, "View");
    crate::click(&mut h, "Right panel");
    let mut storage = MemoryStorage::new();
    h.state().review().shell.save(&mut storage);
    storage
}

fn right_panel_shown(h: &Harness<'_, App>) -> bool {
    h.query_by_label("Candidates and the decision bar go here.")
        .is_some()
}

fn restored(storage: MemoryStorage, options: ve_shell::ShellOptions) -> Harness<'static, App> {
    harness_with(options, Some(storage), vec2(1600.0, 900.0), Theme::Dark)
}

#[test]
fn the_state_is_restored_unless_persist_is_off() {
    let storage = saved_with_the_right_panel_hidden();
    assert_eq!(storage.iter().count(), 1, "one key");
    assert!(
        !right_panel_shown(&restored(storage.clone(), options())),
        "restored"
    );
    assert!(
        right_panel_shown(&restored(storage.clone(), options().persist(false))),
        "persist off ignores saves"
    );
    assert!(
        !right_panel_shown(&restored(storage, options().layout_version(1))),
        "a raised layout version is about the tiles"
    );

    let mut h = restored(MemoryStorage::new(), options().persist(false));
    h.run();
    let mut written = MemoryStorage::new();
    h.state().review().shell.save(&mut written);
    assert_eq!(written, MemoryStorage::new(), "persist off writes nothing");
}

/// Fields the shell no longer knows (an older build's) are skipped; an unreadable save starts fresh.
#[test]
fn unknown_fields_are_skipped_and_an_unreadable_save_starts_fresh() {
    let storage = saved_with_the_right_panel_hidden();
    let (key, json) = storage
        .iter()
        .next()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .expect("saved");
    let mut old = MemoryStorage::new();
    old.set_string(
        &key,
        json.replace(
            "\"side_panel\":",
            "\"side_panel_open\":true,\"side_panel\":",
        ),
    );
    assert!(
        old.get_string(&key)
            .is_some_and(|j| j.contains("side_panel_open"))
    );
    assert!(
        !right_panel_shown(&restored(old, options())),
        "the old save loads"
    );

    let mut broken = MemoryStorage::new();
    broken.set_string(&key, "{\"version\":".to_owned());
    assert!(
        right_panel_shown(&restored(broken.clone(), options())),
        "fresh after an unreadable save"
    );
    let h = restored(broken, options());
    let shell = &h.state().review().shell;
    assert_eq!(shell.messages().len(), 1, "the person is told");
    let mut written = MemoryStorage::new();
    shell.save(&mut written);
    let kept = written.get_string("ve_shell_unread").expect("kept beside");
    assert!(kept.contains("version"), "the old text: {kept}");
}

/// One field of another shape falls back alone; the panels beside it stay, and its old value is kept (CHR-72).
#[test]
fn a_field_that_does_not_read_falls_back_alone() {
    let storage = saved_with_the_right_panel_hidden();
    let (key, json) = storage.iter().next().expect("saved");
    let mut saved: serde_json::Value = serde_json::from_str(json).expect("JSON");
    saved["density"] = "roomy".into();
    let mut broken = MemoryStorage::new();
    broken.set_string(key, saved.to_string());
    let h = restored(broken, options());
    assert!(!right_panel_shown(&h), "the panels stay as they were");
    let shell = &h.state().review().shell;
    assert_eq!(shell.messages().len(), 1);
    let mut written = MemoryStorage::new();
    shell.save(&mut written);
    let kept = written.get_string("ve_shell_unread").expect("kept beside");
    assert!(kept.contains("roomy"), "{kept}");
}

fn panels_shown(h: &Harness<'_, App>) -> (Shown, Shown) {
    let shell = &h.state().review().shell;
    (
        shell.left_panel_state().shown,
        shell.right_panel_state().shown,
    )
}

/// A fresh layout takes the panels' state from `ShellOptions::panels_shown` (CHR-62).
#[test]
fn a_fresh_layout_shows_the_panels_as_the_options_say() {
    let h = harness_with(
        options().panels_shown(Shown::Rail, Shown::Hidden),
        None,
        vec2(1600.0, 900.0),
        Theme::Dark,
    );
    assert_eq!(panels_shown(&h), (Shown::Rail, Shown::Hidden));
    assert!(!right_panel_shown(&h), "the right panel is hidden");
    assert_eq!(
        panels_shown(&harness()),
        (Shown::Open, Shown::Open),
        "both open by default"
    );
}

/// A saved layout keeps its own panels whatever `ShellOptions::panels_shown` says (CHR-62).
#[test]
fn a_saved_layout_keeps_its_panels_over_the_options() {
    let h = restored(
        saved_with_the_right_panel_hidden(),
        options().panels_shown(Shown::Hidden, Shown::Hidden),
    );
    assert_eq!(panels_shown(&h), (Shown::Open, Shown::Rail));
}
