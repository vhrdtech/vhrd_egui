//! The whole app as eframe starts it: the shell with a tab per page, `--page` bringing one forward and drawing it
//! inside its tab.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_demo::pages::{Key, VIEWS};

/// A socket nobody listens on: the SpaceMouse pages say so and go on.
fn no_socket() -> std::path::PathBuf {
    std::env::temp_dir().join("ve_demo_test_no_spacenavd.sock")
}

/// A text only `key`'s page shows: it is made and drawn.
fn own_text(key: Key) -> &'static str {
    match key {
        Key::Gallery => "Widgets",
        Key::Dash => "ve_dash",
        Key::BottomBar => "Start a job",
        Key::Frames => "meter blocks",
        Key::Settle => "Pause",
        Key::Backdrop => "Renderer",
        Key::View3d => "Measure",
        Key::Spacemouse => "Fired",
        Key::Bits => "Bit size",
    }
}

#[test]
fn every_page_opens_in_its_tab_inside_the_shell() {
    for key in Key::ALL {
        let mut h = Harness::builder()
            .with_size(vec2(1400.0, 900.0))
            .build_eframe(|cc| ve_demo::App::new(cc, Some(key), no_socket()));
        h.run_steps(4);
        for view in VIEWS {
            assert!(
                h.query_all_by_label(view.title).next().is_some(),
                "{key:?}: the tab {} is there",
                view.title
            );
        }
        assert!(
            h.query_all_by_label_contains(own_text(key))
                .next()
                .is_some(),
            "{key:?}: the page is drawn"
        );
    }
}
