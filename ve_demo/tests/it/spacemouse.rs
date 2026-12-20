//! The one SpaceMouse behind the SpaceMouse and 3D view pages (SPM-12), in the whole app against a fake spacenavd:
//! a change in the shared panel steers the 3D view, the 3D page links to the settings, and the question on closing
//! comes up on any page. No GPU: the 3D view turns its camera without drawing.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_demo::pages::{Key, view3d::CAMERA_KEY};
use ve_spacemouse::{Config, Event, FILE_NAME, FakeSpacenavd};
use ve_view3d::Camera;
use ve_view3d::glam::Vec3;

const LINK: &str = "Settings are on the SpaceMouse page";

/// The app at `page` on a fake spacenavd, its `spacemouse.toml` files in a folder of the test's own.
struct Rig {
    h: Harness<'static, ve_demo::App>,
    fake: FakeSpacenavd,
    _dir: tempfile::TempDir,
}

fn rig(page: Key) -> Rig {
    let dir = tempfile::tempdir().expect("a temp folder");
    let fake = FakeSpacenavd::start(dir.path().join("spnav.sock")).expect("the fake listens");
    let config = Config::load_from(dir.path(), Some(dir.path().join("user").join(FILE_NAME)));
    let socket = fake.path().to_owned();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|cc| {
            ve_demo::App::with_options(cc, crate::shell::fixed(), Some(page), socket)
                .spacemouse_files(config)
        });
    h.run_steps(4);
    assert!(
        fake.wait_for_clients(1, Duration::from_secs(30)),
        "the app connects"
    );
    Rig { h, fake, _dir: dir }
}

impl Rig {
    fn click(&mut self, label: &str) {
        self.h.get_by_label(label).click();
        self.h.run_steps(4);
    }

    fn place(&self) -> Option<&str> {
        self.h.state().chrome().place()
    }

    /// Tick *Reverse* in the row of the output `name`.
    fn reverse(&mut self, name: &str) {
        let row = self.h.get_by_label(name).rect().center().y;
        self.h
            .get_all_by_role(Role::CheckBox)
            .find(|c| c.rect().y_range().contains(row))
            .expect("the row has its Reverse")
            .click();
        self.h.run_steps(4);
    }

    /// The 3D view's camera, as the app saves it.
    fn camera(&mut self) -> Camera {
        let mut storage = Memory::default();
        eframe::App::save(self.h.state_mut(), &mut storage);
        eframe::get_value(&storage, CAMERA_KEY).expect("the 3D page saves its camera")
    }

    /// How far the content turns about the screen's horizontal in one frame: its sign is the tilt's direction.
    fn tilt(&mut self) -> f32 {
        let before = self.camera().rotation;
        self.h.step();
        let turned = before.inverse() * self.camera().rotation;
        turned.to_scaled_axis().dot(Vec3::X)
    }
}

#[derive(Default)]
struct Memory(HashMap<String, String>);

impl eframe::Storage for Memory {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

#[test]
fn a_change_in_the_panel_turns_the_3d_view_the_other_way() {
    let mut r = rig(Key::View3d);
    // The puck held tilted forward from here on.
    r.fake.send(Event::motion([0, 0, 0, 350, 0, 0]));
    let deadline = Instant::now() + Duration::from_secs(30);
    let before = loop {
        let tilt = r.tilt();
        if tilt != 0.0 {
            break tilt;
        }
        assert!(
            Instant::now() < deadline,
            "the puck's motion reaches the view"
        );
    };

    r.click(LINK);
    assert_eq!(r.place(), Some(Key::Spacemouse.key()));
    r.reverse("tilt forward");
    assert!(
        r.h.query_by_label_contains("Unsaved: axes").is_some(),
        "in use, not saved"
    );

    r.click("3D view");
    let after = r.tilt();
    assert!(before * after < 0.0, "before {before}, after {after}");
    assert_eq!(r.fake.clients(), 1, "both pages share one client");
}

#[test]
fn the_3d_page_links_to_the_settings_and_has_none() {
    let mut r = rig(Key::View3d);
    assert!(r.h.query_by_label("Calibrate…").is_none());
    assert!(r.h.query_by_label("Settings").is_some(), "the page's row");
    r.click(LINK);
    assert_eq!(r.place(), Some(Key::Spacemouse.key()));
    assert!(r.h.query_by_label("Calibrate…").is_some());
}

#[test]
fn closing_on_another_page_asks_about_unsaved_changes() {
    let mut r = rig(Key::Spacemouse);
    r.reverse("tilt forward");
    r.click("Bit layouts");
    r.h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    r.h.run_steps(4);
    assert!(
        r.h.query_by_label("Save the SpaceMouse's mapping?")
            .is_some()
    );
    r.click("Stay");
    assert!(
        r.h.query_by_label("Save the SpaceMouse's mapping?")
            .is_none()
    );
}

#[test]
fn the_calibration_window_is_one_for_both_pages() {
    let mut r = rig(Key::Spacemouse);
    r.click("Calibrate…");
    assert!(
        r.h.get_by_label("Calibrate…")
            .accesskit_node()
            .is_disabled()
    );
    r.click("3D view");
    assert_eq!(
        r.h.query_all_by_label_contains("Slide the puck to the right")
            .count(),
        1
    );
}
