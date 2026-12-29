//! The settings panel (CHR-10) on the gallery's settings page, driven as a person would at phone portrait,
//! phone landscape and desktop sizes: the phone's list and back, search across categories with the fold of the
//! rest, Reset and Undo, an inline problem, a disabled row, the list editor. Snapshots in dark and light
//! (`tests/snapshots/settings_*.png`; after an intended change:
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test props settings::`).

use egui::accesskit::Role;
use egui::{Key, Modifiers, Theme, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::gallery::SettingsGallery;

const PHONE: Vec2 = vec2(412.0, 915.0);
const LANDSCAPE: Vec2 = vec2(915.0, 412.0);
const DESKTOP: Vec2 = vec2(1280.0, 800.0);

fn harness(
    size: Vec2,
    theme: Theme,
    mut gallery: SettingsGallery,
) -> Harness<'static, SettingsGallery> {
    // Not the crate's version: a release must not change the snapshots.
    gallery.version = "1.2.3";
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(size)
        .with_theme(theme)
        .build_ui_state(
            move |ui, g: &mut SettingsGallery| g.themed(ui, theme),
            gallery,
        );
    settle(&mut h);
    h
}

/// A few frames: enough for a click to land and a focus to move.
fn settle(h: &mut Harness<'_, SettingsGallery>) {
    for _ in 0..4 {
        h.step();
    }
}

fn shown(h: &Harness<'_, SettingsGallery>, label: &str) -> bool {
    h.query_by_label(label).is_some()
}

fn shown_containing(h: &Harness<'_, SettingsGallery>, part: &str) -> bool {
    h.query_by_label_contains(part).is_some()
}

/// The search field: the first text input on the screen.
fn search(h: &mut Harness<'_, SettingsGallery>, text: &str) {
    type_into(h, true, text);
}

/// Clicks the first (or last) text input and types `text` into it.
fn type_into(h: &mut Harness<'_, SettingsGallery>, first: bool, text: &str) {
    let pick = |h: &Harness<'_, SettingsGallery>| {
        let mut all = h.get_all_by_role(Role::TextInput).collect::<Vec<_>>();
        let node = if first {
            all.swap_remove(0)
        } else {
            all.pop().expect("a text input")
        };
        node.click();
    };
    pick(h);
    settle(h);
    h.get_all_by_role(Role::TextInput)
        .find(|n| n.accesskit_node().is_focused())
        .expect("the clicked field has focus")
        .type_text(text);
    settle(h);
}

fn opened(category: &str) -> SettingsGallery {
    let mut g = SettingsGallery::default();
    g.state.open(category);
    g
}

#[test]
fn snapshots_at_phone_landscape_and_desktop_sizes() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, look) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut g = opened("pointer");
        g.values.scale = 5.0;
        for (size, g, name) in [
            (PHONE, SettingsGallery::default(), "phone_list"),
            (PHONE, opened("device"), "phone_page"),
            (LANDSCAPE, opened("device"), "landscape"),
            (DESKTOP, g, "desktop"),
        ] {
            let mut h = harness(size, theme, g);
            h.snapshot(format!("settings_{name}_{look}"));
            results.extend(h.take_snapshot_results());
        }
    }
    let mut h = harness(DESKTOP, Theme::Dark, SettingsGallery::default());
    search(&mut h, "s");
    h.snapshot("settings_desktop_search_dark");
    results.extend(h.take_snapshot_results());
}

/// A tap on a category card opens its page; "‹ Settings" and Esc go back to the list.
#[test]
fn phone_list_opens_a_page_and_goes_back() {
    let mut h = harness(PHONE, Theme::Dark, SettingsGallery::default());
    assert!(
        shown(&h, "Device") && shown(&h, "Touchpad"),
        "the list shows every category"
    );
    assert!(
        !shown(&h, "Move scale"),
        "no row before a category is opened"
    );
    h.get_by_label("Touchpad").click();
    settle(&mut h);
    assert!(shown(&h, "Move scale"), "the Touchpad page");
    assert!(
        !shown(&h, "Saved addresses"),
        "only the opened category's rows"
    );
    h.get_by_label("‹ Settings").click();
    settle(&mut h);
    assert!(!h.state().state.page_open(), "back at the list");
    assert!(!shown(&h, "Move scale"));
    h.get_by_label("Screen").click();
    settle(&mut h);
    assert!(shown(&h, "Dim after"));
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().state.page_open(), "Esc goes back too");
}

/// The desktop's sidebar switches the page; a phone in landscape gets the same wide layout.
#[test]
fn wide_sidebar_switches_the_page() {
    for size in [DESKTOP, LANDSCAPE] {
        let mut h = harness(size, Theme::Light, SettingsGallery::default());
        assert!(
            shown(&h, "Saved addresses"),
            "the first category opens by default"
        );
        assert!(!shown(&h, "‹ Settings"), "no back button when wide");
        h.get_all_by_label("Screen")
            .next()
            .expect("the sidebar row")
            .click();
        settle(&mut h);
        assert!(shown(&h, "Dim after"));
        assert!(!shown(&h, "Saved addresses"));
        assert_eq!(h.state().state.category(), Some("screen"));
    }
}

/// The search finds rows in every category by label, description and keyword; the sidebar counts the matches;
/// the rest folds into one line that lists them; Esc clears.
#[test]
fn search_spans_categories_and_folds_the_rest() {
    for size in [DESKTOP, PHONE] {
        let mut h = harness(size, Theme::Dark, SettingsGallery::default());
        search(&mut h, "sensitivity");
        assert!(
            shown(&h, "Move scale"),
            "found by a keyword in another category"
        );
        assert!(!shown(&h, "Saved addresses"));
        let fold = "6 settings not matching “sensitivity”";
        assert!(shown_containing(&h, fold), "the rest is named, not hidden");
        h.get_by_label_contains(fold).click();
        settle(&mut h);
        assert!(
            shown(&h, "Device › Saved addresses"),
            "the fold lists every row left out"
        );
        h.key_press(Key::Escape);
        settle(&mut h);
        assert_eq!(h.state().state.query(), "", "Esc clears the search");
        let mut h = harness(size, Theme::Dark, SettingsGallery::default());
        search(&mut h, "zzz");
        assert!(shown_containing(&h, "No setting matches “zzz”"));
    }
    let mut h = harness(DESKTOP, Theme::Dark, SettingsGallery::default());
    search(&mut h, "dark theme");
    assert!(shown(&h, "Dark theme"), "every word must match");
    assert!(
        !shown(&h, "Dim after"),
        "one word alone does not keep a row"
    );
    let screen_only = h
        .get_all_by_label("Device")
        .any(|n| n.accesskit_node().is_disabled());
    assert!(
        screen_only,
        "a category without a match is off in the sidebar"
    );
}

/// Ctrl+F focuses the search from anywhere.
#[test]
fn ctrl_f_focuses_the_search() {
    let mut h = harness(DESKTOP, Theme::Dark, opened("pointer"));
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    settle(&mut h);
    h.event(egui::Event::Text("dim".to_owned()));
    settle(&mut h);
    assert_eq!(h.state().state.query(), "dim");
}

/// Reset puts the default back and offers Undo; Undo puts the value back; a changed row says "changed".
#[test]
fn reset_and_undo_a_row() {
    for size in [DESKTOP, PHONE] {
        let mut g = opened("pointer");
        g.values.scale = 3.0;
        let mut h = harness(size, Theme::Dark, g);
        assert!(shown(&h, "changed"));
        if size == DESKTOP {
            h.get_all_by_label("Touchpad")
                .next()
                .expect("its category")
                .hover();
            settle(&mut h);
            assert!(shown_containing(&h, "1 changed"), "the category counts it");
        }
        h.get_by_label("Reset Move scale").click();
        settle(&mut h);
        assert_eq!(h.state().values.scale, 2.0);
        assert!(!shown(&h, "changed"));
        h.get_by_label("Undo Move scale").click();
        settle(&mut h);
        assert_eq!(
            h.state().values.scale,
            3.0,
            "Undo restores the value before Reset"
        );
        assert!(shown(&h, "Reset Move scale"), "Undo is spent");
    }
    let h = harness(DESKTOP, Theme::Dark, opened("pointer"));
    let reset = h.get_by_label("Reset Move scale");
    assert!(
        reset.accesskit_node().is_disabled(),
        "the default needs no reset"
    );
}

/// A value with a problem says it under the control, and the sidebar marks its category.
#[test]
fn a_problem_shows_inline_and_marks_the_category() {
    let mut g = opened("pointer");
    g.values.scale = 5.0;
    let mut h = harness(DESKTOP, Theme::Dark, g);
    assert!(shown_containing(&h, "the pointer jumps past small targets"));
    h.get_all_by_label("Touchpad")
        .next()
        .expect("its category")
        .hover();
    settle(&mut h);
    assert!(shown_containing(&h, "1 to fix"), "the category counts it");
    let mut g = SettingsGallery::default();
    g.values.scale = 5.0;
    let mut h = harness(PHONE, Theme::Dark, g);
    h.get_by_label("Touchpad").hover();
    settle(&mut h);
    assert!(
        shown_containing(&h, "1 to fix"),
        "the phone's card counts it"
    );
}

/// A disabled row keeps its control, off, with the reason on a line under it.
#[test]
fn a_disabled_row_says_why() {
    let mut g = opened("device");
    g.values.demo = true;
    let h = harness(DESKTOP, Theme::Dark, g);
    assert!(shown(&h, "Off: the demo device is on"));
    let remove = h.get_by_label("Remove");
    assert!(remove.accesskit_node().is_disabled());
}

/// The list editor: an invalid entry is refused with its reason, a valid one is added, a removal is undone.
#[test]
fn list_editor_checks_adds_removes_and_undoes() {
    for size in [DESKTOP, PHONE] {
        let mut h = harness(size, Theme::Dark, opened("device"));
        type_into(&mut h, false, "tv.local");
        settle(&mut h);
        assert!(
            shown_containing(&h, "tv.local is not HOST:PORT"),
            "the reason under the field"
        );
        assert!(h.get_by_label("Add").accesskit_node().is_disabled());
        type_into(&mut h, false, ":7590");
        settle(&mut h);
        h.get_by_label("Add").click();
        settle(&mut h);
        assert_eq!(
            h.state().values.addresses,
            ["100.64.0.7:7590", "tv.local:7590"]
        );
        assert!(shown(&h, "changed"));
        h.get_all_by_label("Up")
            .last()
            .expect("Up of the second")
            .click();
        settle(&mut h);
        assert_eq!(
            h.state().values.addresses,
            ["tv.local:7590", "100.64.0.7:7590"]
        );
        h.get_all_by_label("Remove")
            .next()
            .expect("Remove of the first")
            .click();
        settle(&mut h);
        assert_eq!(h.state().values.addresses, ["100.64.0.7:7590"]);
        h.get_by_label("Undo removing tv.local:7590").click();
        settle(&mut h);
        assert_eq!(
            h.state().values.addresses,
            ["tv.local:7590", "100.64.0.7:7590"]
        );
    }
}

/// An empty list is a problem said in the row.
#[test]
fn an_empty_address_list_is_a_problem() {
    let mut g = opened("device");
    g.values.addresses.clear();
    let h = harness(DESKTOP, Theme::Dark, g);
    assert!(shown(&h, "No saved address"));
    assert!(shown_containing(&h, "away from home nothing is dialled"));
}

/// Close is reported to the app.
#[test]
fn close_is_reported() {
    let mut h = harness(PHONE, Theme::Dark, SettingsGallery::default());
    h.get_by_label("Close").click();
    settle(&mut h);
    assert_eq!(h.state().closed, 1);
}
