//! The shell's saved state through [`ve_shell::Load`] and [`ve_shell::Save`]: persistence off, a new layout
//! version and fields an older build wrote.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_shell::{Load, MemoryStorage, Save};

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
fn the_state_is_restored_unless_persist_is_off_or_the_layout_version_changed() {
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
        right_panel_shown(&restored(storage, options().layout_version(1))),
        "a save of another layout version is dropped"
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
        right_panel_shown(&restored(broken, options())),
        "fresh after an unreadable save"
    );
}
