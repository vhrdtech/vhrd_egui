//! The chrome on the review app: the top bar's menus with the app's actions, its slot item, both side panels
//! resizing and keeping their widths, the bottom bar's controls, a split whose ratio survives a restart, Quit,
//! and the whole window at 1600 and 900 px in both themes.

use egui::{Key, Modifiers, Pos2, Theme, ViewportCommand, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_shell::MemoryStorage;

use crate::review::{FOLLOW, PLAY, options};
use crate::{App, button, click, harness, harness_sized, harness_with, pclick, press_release};

/// The top bar holds the shell's menus and the app's, each entry an action; the app's fire to the app. Nothing
/// of the widget tiles (open widget, reset layout) is there.
#[test]
fn menus_hold_the_shell_and_the_app_actions() {
    let mut h = harness();
    for (menu, entries) in [
        ("File", &["Settings…", "Quit"][..]),
        ("View", &["Left panel", "Right panel", "Dark theme"]),
        ("Windows", &["Debug", "Center on screen"]),
        ("Help", &["About", "Reset UI memory"]),
        ("Transport", &["Play", "Follow playhead"]),
    ] {
        click(&mut h, menu);
        for entry in entries {
            assert!(button(&h, entry).is_some(), "menu {menu} must have {entry}");
        }
        if menu == "View" {
            for absent in ["Open widget", "Reset layout"] {
                assert!(button(&h, absent).is_none(), "no {absent} without widgets");
            }
        }
        h.key_press(Key::Escape);
        h.run();
    }
    // Play is off until a broadcast is open, and says why.
    click(&mut h, "Transport");
    assert!(
        h.query_by_label("Nothing to play: open a broadcast first")
            .is_some()
    );
    h.key_press(Key::Escape);
    h.run();
    click(&mut h, "bench-18nov2026");
    click(&mut h, "Transport");
    // The menu's Play, not the bottom bar's.
    let entry = h
        .query_all_by_label("Play")
        .map(|n| n.rect().center())
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .expect("Play in the menu");
    pclick(&mut h, entry);
    assert!(h.state().review().playing);
    assert_eq!(
        h.state().review().log.last().map(String::as_str),
        Some(PLAY)
    );
    click(&mut h, "Transport");
    click(&mut h, "Follow playhead");
    assert!(!h.state().review().follow, "the toggle went off");
    assert_eq!(
        h.state().review().log.last().map(String::as_str),
        Some(FOLLOW)
    );
}

/// The app's key fires its action; while the action is off the key says why on the bottom bar.
#[test]
fn keys_fire_the_apps_actions() {
    let mut h = harness();
    h.key_press(Key::K);
    h.run();
    assert!(!h.state().review().playing);
    assert!(
        h.query_by_label_contains("Nothing to play: open a broadcast first")
            .is_some(),
        "the refusal is on the bottom bar"
    );
    click(&mut h, "bench-18nov2026");
    h.key_press(Key::K);
    h.run();
    assert!(h.state().review().playing);
}

/// The build badge opens the app menu; the theme button switches the theme; the settings button opens the
/// settings window, which lists the chrome's settings.
#[test]
fn badge_theme_and_settings() {
    let mut h = harness();
    click(&mut h, ve_basics::BADGE_HOVER);
    assert!(h.query_by_label("Reset storage to defaults…").is_some());
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(h.ctx.theme(), Theme::Dark);
    click(&mut h, "Dark theme");
    assert_eq!(h.ctx.theme(), Theme::Light);
    click(&mut h, "Settings…");
    for row in ["Density", "Status lights"] {
        // the row's label and its Reset, named for it
        assert!(
            h.query_all_by_label_contains(row).next().is_some(),
            "settings: {row}"
        );
    }
}

/// The app's top bar item works.
#[test]
fn the_top_bar_slot_item_works() {
    let mut h = harness();
    h.get_by_label("Import…").click();
    h.run();
    assert_eq!(h.state().review().log, ["import"]);
}

/// The bottom bar's controls: a button off with its reason, then on; a toggle; a choice; a popover.
#[test]
fn bottom_bar_controls() {
    let mut h = harness();
    assert!(h.get_by_label("Play").accesskit_node().is_disabled());
    click(&mut h, "bench-18nov2026");
    h.get_by_label("Play").click();
    h.run();
    assert!(h.state().review().playing);
    h.get_by_label("Follow").click();
    h.run();
    assert!(!h.state().review().follow);
    h.get_by_label("Load 50 %").click();
    h.run();
    h.get_by_label("80 %").click();
    h.run();
    assert_eq!(h.state().review().load, 7);
    h.get_by_label("3 units").click();
    h.run();
    h.get_by_label("decoder · running");
}

/// The place of the resize handle of the panel or split named `title`.
fn handle(h: &Harness<'_, App>, title: &str) -> Pos2 {
    h.get_by_label(&format!("Resize {title}")).rect().center()
}

fn drag(h: &mut Harness<'_, App>, from: Pos2, by: egui::Vec2) {
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    h.hover_at(from + by);
    h.step();
    h.drop_at(from + by);
    h.run();
}

/// Both side panels resize and keep their widths, the split keeps its ratio, all of it through a restart that
/// reads what [`ve_shell::Shell::save`] wrote.
#[test]
fn panels_and_split_keep_their_sizes_through_a_restart() {
    let mut h = harness();
    let left = handle(&h, "Broadcasts");
    drag(&mut h, egui::pos2(left.x, 400.0), vec2(60.0, 0.0));
    let right = handle(&h, "Decision");
    drag(&mut h, egui::pos2(right.x, 400.0), vec2(-80.0, 0.0));
    let split = handle(&h, "Frames and Timeline");
    drag(&mut h, split, vec2(0.0, -90.0));
    let rect = |h: &Harness<'_, App>, l: &str| h.get_by_label(l).rect();
    let before = (
        handle(&h, "Broadcasts").x,
        handle(&h, "Decision").x,
        rect(&h, "Frames").bottom(),
    );
    assert!(
        (before.0 - left.x - 60.0).abs() <= 2.0,
        "left grew: {before:?}"
    );
    assert!(
        (right.x - before.1 - 80.0).abs() <= 2.0,
        "right grew: {before:?}"
    );

    let mut storage = MemoryStorage::new();
    h.state().review().shell.save(&mut storage);
    let h = harness_with(options(), Some(storage), vec2(1600.0, 900.0), Theme::Dark);
    let after = (
        handle(&h, "Broadcasts").x,
        handle(&h, "Decision").x,
        rect(&h, "Frames").bottom(),
    );
    assert_eq!(before, after, "the same sizes after a restart");
}

/// *View → Right panel* hides the right panel behind its edge tab and brings it back; the left one keeps
/// Ctrl+B.
#[test]
fn panels_hide_and_come_back() {
    let mut h = harness();
    // the toggle steps open, rail, hidden, open
    for _ in 0..2 {
        click(&mut h, "View");
        click(&mut h, "Right panel");
        assert!(
            h.query_by_label("Candidates and the decision bar go here.")
                .is_none()
        );
    }
    click(&mut h, "View");
    click(&mut h, "Right panel");
    h.get_by_label("Candidates and the decision bar go here.");
    h.key_press_modifiers(Modifiers::COMMAND, Key::B);
    h.run();
    assert!(
        h.query_by_label("bench-18nov2026").is_none(),
        "the left panel is on its rail"
    );
}

/// *File → Quit* closes the window through egui at once: nothing is busy without a body.
#[test]
fn quit_closes_the_window() {
    let mut h = harness();
    click(&mut h, "File");
    let quit = button(&h, "Quit").expect("Quit in File");
    press_release(&mut h, quit);
    let closes = h
        .output()
        .viewport_output
        .values()
        .any(|v| v.commands.contains(&ViewportCommand::Close));
    assert!(closes, "Quit asks egui to close the window");
    assert!(h.query_by_label_contains("busy").is_none(), "no dialog");
}

/// The whole window at 1600 and 900 px wide in both themes, a broadcast open.
#[test]
fn shell_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for width in [1600.0, 900.0] {
        for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
            let mut h = harness_sized(vec2(width, 720.0), theme);
            h.state_mut().review_mut().open = Some(0);
            h.run();
            h.snapshot(format!("shell_{width}_{t}"));
            results.extend(h.take_snapshot_results());
        }
    }
}

/// CHR-15: colours the app pins win over the desktop theme, which the shell follows otherwise; the Settings
/// window shows the *Colours* row off with the reason.
#[test]
fn fixed_colours_win_over_the_desktop_theme() {
    let dir = std::env::temp_dir().join(format!("ve_shell_fixed_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("colors.toml");
    std::fs::write(
        &file,
        "mode = \"dark\"\naccent = \"#7aa2f7\"\nbackground = \"#1a1b26\"\nforeground = \"#a9b1d6\"\n",
    )
    .unwrap();
    let size = vec2(1600.0, 900.0);
    let panel = |h: &Harness<'_, App>| h.ctx.style_of(Theme::Dark).visuals.panel_fill;

    let following = options().desktop_theme(Some(file.clone()));
    let mut h = harness_with(following, None, size, Theme::Dark);
    assert_eq!(
        panel(&h),
        ve_theme::Tokens::dark().colors.bg,
        "the brand by default"
    );
    click(&mut h, "Settings…");
    h.get_by_label("Desktop theme").click();
    h.run();
    assert_eq!(panel(&h), ve_theme::parse_hex("#1a1b26").unwrap());

    let fixed = options()
        .desktop_theme(Some(file))
        .fixed_colors(ve_theme::ColorSource::Brand);
    let mut h = harness_with(fixed, None, size, Theme::Dark);
    assert_eq!(panel(&h), ve_theme::Tokens::dark().colors.bg);
    click(&mut h, "Settings…");
    h.get_by_label_contains("draws its content in fixed colours");
    std::fs::remove_dir_all(dir).ok();
}

/// THM-18: a new app starts on the vhrd red brand in both styles, whatever the desktop theme; the desktop's
/// colours and a fixed accent stay a click away in Settings.
#[test]
fn a_new_app_starts_on_the_red_brand() {
    use ve_theme::{Tokens, vhrd};
    let dir = std::env::temp_dir().join(format!("ve_shell_red_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("colors.toml");
    std::fs::write(&file, "mode = \"dark\"\naccent = \"#7aa2f7\"\n").unwrap();
    let primary = |h: &Harness<'_, App>, theme| Tokens::of(&h.ctx, theme).colors.primary;
    let hover_outline = |h: &Harness<'_, App>| {
        h.ctx
            .style_of(Theme::Dark)
            .visuals
            .widgets
            .hovered
            .bg_stroke
            .color
    };

    let mut h = harness_with(
        options().desktop_theme(Some(file)),
        None,
        vec2(1600.0, 900.0),
        Theme::Dark,
    );
    assert_eq!(primary(&h, Theme::Dark), vhrd::dark::RED);
    assert_eq!(primary(&h, Theme::Light), vhrd::brand::RED);
    let focus = Tokens::of(&h.ctx, Theme::Dark).colors.focus;
    assert_eq!(
        hover_outline(&h),
        focus,
        "a hovered edge has the colour of the focus"
    );
    assert_ne!(
        focus,
        vhrd::dark::RED,
        "the focus is neutral: red is for trouble"
    );

    click(&mut h, "Settings…");
    h.get_by_label("Fixed accent").click();
    h.run();
    assert_eq!(
        primary(&h, Theme::Dark),
        Tokens::dark().colors.accent,
        "a fixed accent starts at the teal series colour"
    );
    h.get_by_label("Desktop theme").click();
    h.run();
    assert_eq!(
        primary(&h, Theme::Dark),
        ve_theme::parse_hex("#7aa2f7").unwrap()
    );
    std::fs::remove_dir_all(dir).ok();
}

/// The Settings window names itself once, in its header band (THM-22): the search field heads the sidebar
/// right under the band, and no second title row repeats the name (CHR-10).
#[test]
fn the_settings_window_names_itself_once_in_its_header() {
    let mut h = harness();
    click(&mut h, "File");
    click(&mut h, "Settings…");
    let window = h
        .query_all_by_label("Settings")
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Window)
        .expect("the Settings window")
        .rect();
    let titles: Vec<egui::Rect> = h
        .query_all_by_label("Settings")
        .filter(|n| n.accesskit_node().role() != egui::accesskit::Role::Window)
        .map(|n| n.rect())
        .collect();
    assert_eq!(titles.len(), 1, "one title, the window's: {titles:?}");
    let search = h
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .map(|n| n.rect())
        .find(|r| window.contains_rect(*r))
        .expect("the search field");
    // the sidebar's first category, under the search field
    let first = h
        .query_all_by_label("Appearance")
        .map(|n| n.rect())
        .find(|r| window.contains_rect(*r) && r.left() < search.right() && r.top() > search.top())
        .expect("the first category");
    let style = h.ctx.global_style();
    let band = window.top() + ve_theme::window::WINDOW_HEADER_H;
    let margin = f32::from(style.spacing.window_margin.top);
    assert!(
        search.top() <= band + margin + 1.0,
        "the search right under the {band} pt band: {search:?}"
    );
    let control = style.spacing.interact_size.y;
    assert!(
        first.top() - search.bottom() <= control,
        "the categories right under the search: {first:?}"
    );
}

/// The theme is a choice of three words, and a click on one is the theme of the app (THM-71).
#[test]
fn the_theme_is_chosen_in_words() {
    let mut h = harness();
    click(&mut h, "File");
    click(&mut h, "Settings…");
    for (name, theme) in [
        ("☀ Light", egui::ThemePreference::Light),
        ("🌙 Dark", egui::ThemePreference::Dark),
        ("💻 System", egui::ThemePreference::System),
    ] {
        click(&mut h, name);
        assert_eq!(h.ctx.options(|o| o.theme_preference), theme, "{name}");
    }
}

/// The app declares its settings per frame (CHR-10): a row joins the shell's Input page, beside its scroll
/// speeds, and a page of its own lists under the shell's; each row changes the app's state and resets to its
/// default. `Shell::open_settings` opens the window at a page.
#[test]
fn the_app_settings_join_the_settings_window() {
    let mut h = harness();
    click(&mut h, "File");
    click(&mut h, "Settings…");
    let inputs: Vec<_> = h.query_all_by_label("Input").map(|n| n.rect()).collect();
    assert_eq!(inputs.len(), 1, "one Input page: {inputs:?}");
    pclick(&mut h, inputs[0].center());
    h.get_by_label("Trackpad scroll speed");
    let row = h.get_by_label("Wheel zooms").rect();
    // the row's checkbox is in the control column, on the row's line
    let check = h
        .query_all_by_role(egui::accesskit::Role::CheckBox)
        .map(|n| n.rect())
        .find(|r| (r.center().y - row.center().y).abs() < row.height())
        .expect("the row's checkbox");
    pclick(&mut h, check.center());
    assert!(
        h.state().review().swap_wheel,
        "the row sets the app's state"
    );
    let reset = h.get_by_label("Reset Wheel zooms").rect();
    pclick(&mut h, reset.center());
    assert!(
        !h.state().review().swap_wheel,
        "Reset brings back the default"
    );

    // the shell opens the app's page
    click(&mut h, "Appearance");
    h.state_mut()
        .review_mut()
        .shell
        .open_settings(Some(crate::review::REVIEW_PAGE));
    h.run();
    h.get_by_label("Seconds the playhead runs ahead of the view");
    assert!(
        h.query_by_label("Trackpad scroll speed").is_none(),
        "only the Review page"
    );

    // the search finds the app's rows with the shell's
    h.state_mut().review_mut().shell.open_settings(None);
    let search = h
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .find(|n| n.rect().left() < inputs[0].right())
        .expect("the search field")
        .rect();
    pclick(&mut h, search.center());
    h.event(egui::Event::Text("wheel".to_owned()));
    h.run();
    h.get_by_label("Wheel zooms");
    h.get_by_label("Mouse wheel scroll speed");
}

/// *Windows › Center on screen* is greyed with its reason on Wayland, where the compositor places windows, and
/// enabled on the other sessions. The session is injected, not read from the environment.
#[test]
fn center_on_screen_says_why_it_is_off_on_wayland() {
    let reason = |session| {
        let options = crate::review::options().session(session);
        let mut h =
            crate::harness_with(options, None, egui::vec2(1600.0, 900.0), egui::Theme::Dark);
        h.run();
        let actions = h.state_mut().review_mut().shell.actions_mut();
        let enabled = actions.get(ve_shell::CENTER).map(|a| a.enabled);
        enabled.map(|e| e.map_err(|why| why.to_string()))
    };
    assert_eq!(reason(ve_native::Session::Other), Some(Ok(())));
    assert_eq!(
        reason(ve_native::Session::Wayland),
        Some(Err(
            "On Wayland the compositor places windows; use its own command (Hyprland: centerwindow)".to_string()
        ))
    );
}
