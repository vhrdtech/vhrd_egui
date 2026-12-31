//! The whole app as its window starts it: the shell with every page in its navigation list (CHR-18), `--page`
//! starting at one and drawing it in the centre, a pick in the list or the command palette showing another.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_basics::perf::{ManualClock, Recorder, RingRecorder, Settings};
use ve_demo::pages::{Key, PAGES};

use crate::host::Host;

/// A socket nobody listens on: the SpaceMouse pages say so and go on.
pub(crate) fn no_socket() -> std::path::PathBuf {
    std::env::temp_dir().join("ve_demo_test_no_spacenavd.sock")
}

/// A text only `key`'s page shows: it is made and drawn.
fn own_text(key: Key) -> &'static str {
    match key {
        Key::TopBar => "Collapsed menu",
        Key::BottomBar => "Start a job",
        Key::Settings => "Which device the remote drives",
        Key::Tiles => "Load",
        Key::Widgets => "labels and running text",
        Key::Props => "Scalar property",
        Key::Segments => "Kinds of sections",
        Key::Transport => "Stopped at the start, no selection",
        Key::Menus => "Lane menu",
        Key::Icons => "One colour",
        Key::Dash => "ve_dash",
        Key::Frames => "meter blocks",
        Key::Settle => "Pause",
        Key::Backdrop => "Renderer",
        Key::View3d => "Measure",
        Key::Parts => "Shoulder",
        Key::Spacemouse => "Fired",
        Key::Calls => "Busy tries",
        Key::Bits => "Bit size",
        Key::Graph => "Keep it moving",
        Key::Chart => "Million samples",
        Key::Diagram => "Copy as SVG",
        Key::Device => "Plug VBUS",
        Key::Terminal => "Recorded",
        Key::Report => "What happened",
        Key::Board => "Two boards",
        Key::I18n => "Unit symbols",
    }
}

/// The app's options made the same on every machine and run: a fixed build, the brand colours whatever the
/// desktop theme, no window controls, the frame readout on a clock that does not move.
pub(crate) fn fixed() -> ve_app::ShellOptions {
    let mut options = ve_demo::options();
    options.shell.build_info = ve_basics::BuildInfo {
        name: "ve_demo",
        version: "1.2.3",
        git_sha: "abc1234",
        build_time: "6 Dec 2026 12:00",
        debug: false,
        commit_unix: None,
    };
    options.shell.desktop_theme = None;
    // Neither the desktop's Hyprland nor the machine's memory pressure decides a test.
    options.shell.resume.hyprland = false;
    options.shell.resume.pressure = None;
    // Nor the process's faults and swap, nor a prefetch of its memory (CHR-32).
    options.shell.resume_guard = Some(
        ve_app::ve_shell::ResumeGuard::new(options.shell.resume)
            .with_probe(Box::new(ve_os::resume::FakeProbe::new()))
            .with_prefetcher(ve_os::resume::Prefetcher::fake().0),
    );
    let rec =
        RingRecorder::with_clock(Settings::default(), ManualClock::new()).expect("valid settings");
    options
        .desktop(ve_theme::topbar::Desktop::Tiling)
        .recorder(Recorder::new(rec))
}

fn app(page: Option<Key>) -> Harness<'static, Host> {
    app_high(page, 900.0)
}

/// [`app`] in a window `height` points high.
fn app_high(page: Option<Key>, height: f32) -> Harness<'static, Host> {
    let mut h = Harness::builder()
        // The name of the pseudo-language has letters that no bundled font has.
        .allow_missing_glyphs()
        .with_size(vec2(1400.0, height))
        .build_eframe(move |cc| {
            Host::new(cc, move |window| {
                ve_demo::App::with_options(window, fixed(), page, no_socket())
            })
        });
    h.run_steps(4);
    h
}

fn drawn(h: &Harness<'_, Host>, key: Key) -> bool {
    h.query_all_by_label_contains(own_text(key))
        .next()
        .is_some()
}

#[test]
fn every_page_opens_in_the_centre_inside_the_shell() {
    let _english = crate::LANGUAGE.lock();
    for key in Key::ALL {
        // High enough for the whole list: what is scrolled away is not in the tree.
        let h = app_high(Some(key), 1440.0);
        for page in PAGES {
            assert!(
                h.query_all_by_label(page.title).next().is_some(),
                "{key:?}: {} is in the list",
                page.title
            );
        }
        assert!(drawn(&h, key), "{key:?}: the page is drawn");
        assert_eq!(h.state().chrome().place(), Some(key.key()));
    }
}

#[test]
fn a_pick_in_the_list_shows_that_page_alone() {
    let mut h = app(Some(Key::Bits));
    h.get_by_label("Bottom bar").click();
    h.run_steps(4);
    assert!(drawn(&h, Key::BottomBar), "the picked page is drawn");
    assert!(!drawn(&h, Key::Bits), "the page left is not");
}

/// The pages are the command palette's `@` group (CHR-22): Ctrl K opens it, `@ bottom` leaves the bottom bar
/// page, and Enter shows that page alone.
#[test]
fn a_pick_in_the_palette_shows_that_page() {
    let mut h = app(Some(Key::Bits));
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run_steps(4);
    assert!(
        h.state().chrome().palette_open(),
        "Ctrl K opens the palette"
    );
    let icons = |h: &Harness<'_, Host>| h.query_all_by_label("Icons").count();
    assert_eq!(
        icons(&h),
        2,
        "every page is listed beside the navigation list"
    );
    h.event(egui::Event::Text("@ bottom".to_owned()));
    h.run_steps(4);
    assert_eq!(icons(&h), 1, "typing filters the other pages out");
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert!(!h.state().chrome().palette_open(), "a pick closes it");
    assert_eq!(h.state().chrome().place(), Some(Key::BottomBar.key()));
    assert!(drawn(&h, Key::BottomBar), "the picked page is drawn");
    assert!(!drawn(&h, Key::Bits), "the page left is not");
}

/// Escape closes the palette and gives the top bar's field the focus back.
#[test]
fn escape_closes_the_palette_with_the_focus_back() {
    use ve_theme::topbar::FIELD_LABEL;
    let mut h = app(Some(Key::Bits));
    h.get_by_label(FIELD_LABEL).click();
    h.run_steps(4);
    assert!(h.state().chrome().palette_open(), "the field opens it");
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(!h.state().chrome().palette_open(), "Escape closes it");
    assert!(
        h.get_by_label(FIELD_LABEL).accesskit_node().is_focused(),
        "the field has the focus back"
    );
    assert!(drawn(&h, Key::Bits), "the page stays");
}

/// The app with the list open and on its rail, at the bit layouts.
#[test]
fn snapshot_navigation() {
    let mut h = app(Some(Key::Bits));
    h.snapshot("nav_open");
    h.get_by_label("Left panel").click();
    h.hover_at(egui::pos2(1300.0, 400.0));
    h.run_steps(4);
    h.snapshot("nav_rail");
}

#[test]
fn the_bottom_bar_page_drives_the_shells_own_bar() {
    let mut h = app(Some(Key::BottomBar));
    let link = "dev0 · USB · 12 Mbit/s";
    assert_eq!(
        h.query_all_by_label_contains(link).count(),
        1,
        "the page's link is on the shell's bar, and there is no second bar"
    );
    h.get_by_label("Start a job").click();
    h.run_steps(4);
    assert!(
        h.state().chrome().jobs().len() == 1,
        "the job runs on the shell's jobs"
    );
    h.get_by_label("Off").click();
    h.run_steps(4);
    let picked = h.state().chrome().bottom_bar_settings().strip;
    assert_eq!(
        picked,
        ve_dash::ProgressStrip::Off,
        "the strip is the shell's"
    );

    h.get_by_label("Widgets").click();
    h.run_steps(4);
    assert!(
        h.query_all_by_label_contains(link).next().is_none(),
        "another page: the page's items leave the bar"
    );
}

/// The tiles page is the shell's own tiles: its widgets each sit in a tile under the frame-header tab bar.
#[test]
fn the_tiles_page_shows_the_shells_tiles() {
    let h = app(Some(Key::Tiles));
    for tab in ["Load", "Wave"] {
        assert!(
            h.query_all_by_label_contains(tab).next().is_some(),
            "the {tab} widget's tab"
        );
    }
    let mut h = app(Some(Key::Bits));
    h.get_by_label("Tiles").click();
    h.run_steps(4);
    assert!(drawn(&h, Key::Tiles), "a pick in the list shows the tiles");
    assert!(!drawn(&h, Key::Bits), "and nothing of the page left");
}

/// The tiles page opens widgets of two projects: their tabs carry owner bands, named in the tab's tooltip
/// (CHR-64). Moved into one project, the bands go.
#[test]
fn the_tiles_page_bands_the_tabs_of_two_projects() {
    let mut h = app(Some(Key::Tiles));
    // The Beta wave sits alone at the right: its tab and its picker are the rightmost of their names.
    let rightmost = |h: &Harness<'_, Host>, label: &str, act: fn(&egui_kittest::Node<'_>)| {
        let node = h
            .query_all_by_label_contains(label)
            .max_by(|a, b| a.rect().center().x.total_cmp(&b.rect().center().x))
            .unwrap_or_else(|| panic!("no {label}"));
        act(&node);
    };
    rightmost(&h, "Wave", |n| n.hover());
    h.run_steps(4);
    h.get_by_label_contains("Belongs to project Beta");

    rightmost(&h, "Alpha", |n| n.click());
    h.run_steps(4);
    rightmost(&h, "Wave", |n| n.hover());
    h.run_steps(4);
    assert!(
        h.query_by_label_contains("Belongs to").is_none(),
        "one project left: no band"
    );
}

/// The top bar page changes the window's own bar, and follows a change made elsewhere (the Settings window).
#[test]
fn the_top_bar_page_drives_the_shells_own_bar() {
    use ve_theme::topbar::MenuStyle;
    let mut h = app(Some(Key::TopBar));
    h.get_by_label("Classic").click();
    h.run_steps(4);
    let style = h.state().chrome().top_bar_settings().menu_style;
    assert_eq!(style, MenuStyle::Classic, "the page's pick is the shell's");
    h.state_mut().chrome_mut().top_bar_settings_mut().menu_style = MenuStyle::Button;
    h.run_steps(4);
    let style = h.state().chrome().top_bar_settings().menu_style;
    assert_eq!(
        style,
        MenuStyle::Button,
        "a change elsewhere is not undone by the page"
    );
}

/// The right panel is a list like the left one: its rows, and its toggle at the top bar's right end.
#[test]
fn the_right_panel_lists_the_row_states() {
    let h = app(Some(Key::Widgets));
    assert!(
        h.query_by_label("status light and count").is_some(),
        "its rows"
    );
    assert!(h.query_by_label("Right panel").is_some(), "its toggle");
}

/// The top bar holds the window's one command palette and one theme switch: the Widgets page shows no palette
/// sheet of its own, the Bits page no theme buttons of its own.
#[test]
fn pages_leave_the_palette_and_the_theme_to_the_top_bar() {
    let h = app(Some(Key::Widgets));
    assert!(drawn(&h, Key::Widgets));
    assert!(
        h.query_all_by_label("Open the palette…").next().is_none(),
        "the Widgets page has no palette sheet"
    );
    let h = app(Some(Key::Bits));
    assert!(drawn(&h, Key::Bits));
    for theme in ["💻 System", "☀ Light", "🌙 Dark"] {
        assert!(
            h.query_all_by_label(theme).next().is_none(),
            "the Bits page has no {theme} button"
        );
    }
}
