//! A [`ve_shell::Body`] fills what the app's slots leave: the centre, Debug window sections, its own actions,
//! what makes Quit ask, and its part of *Reset storage to defaults*.

use egui::{Key, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_basics::actions::Action;
use ve_basics::perf::Recorder;
use ve_basics::trim::{PartBytes, PartTrim, TrimLevel, TrimReport};
use ve_shell::{Body, Shell, Slots};

use crate::{button, click, press_release};

const THING: &str = "body.thing";
const APP: &str = "app.thing";

#[derive(Default)]
struct Parts {
    /// Calls of each hook, in order.
    calls: Vec<&'static str>,
    busy: bool,
    things: usize,
    resets: usize,
    /// Bytes of a cache a trim drops.
    cache: usize,
}

impl Body for Parts {
    fn begin(&mut self, _rec: Option<&Recorder>) {
        self.calls.push("begin");
    }

    fn centre(&mut self, ui: &mut Ui, _rec: Option<&Recorder>, free: bool) {
        self.calls.push("centre");
        if free {
            ui.label("The body's centre");
        }
    }

    fn end(&mut self, _ui: &mut Ui, _rec: Option<&Recorder>) {
        self.calls.push("end");
    }

    fn debug(&mut self, ui: &mut Ui) {
        ui.label("The body's section");
    }

    fn action(&mut self, _ctx: &egui::Context, id: &str) -> bool {
        let mine = id == THING;
        self.things += usize::from(mine);
        mine
    }

    fn busy(&self) -> Vec<String> {
        if self.busy {
            vec!["Recorder".to_owned()]
        } else {
            Vec::new()
        }
    }

    fn reset(&mut self) {
        self.resets += 1;
    }

    fn memory(&self, parts: &mut Vec<PartBytes>) {
        parts.push(PartBytes {
            name: "Body cache".to_owned(),
            bytes: self.cache,
        });
    }

    fn trim(&mut self, level: TrimLevel, report: &mut TrimReport) {
        let before = self.cache;
        self.cache = 0;
        self.calls.push(level.name());
        report.add(PartTrim {
            name: "Body cache".to_owned(),
            before,
            freed: before,
            after: 0,
        });
    }
}

struct WithBody {
    shell: Option<Shell>,
    body: Parts,
    /// The app gives its own centre.
    centre: bool,
    /// What reached the app.
    fired: Vec<&'static str>,
    /// Frames that said the quit dialog was cancelled.
    cancels: u32,
}

fn harness() -> Harness<'static, WithBody> {
    let app = WithBody {
        shell: None,
        body: Parts::default(),
        centre: false,
        fired: Vec::new(),
        cancels: 0,
    };
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 700.0))
        .build_ui_state(
            |ui, app: &mut WithBody| {
                let shell = app.shell.get_or_insert_with(|| {
                    let options = crate::review::options().actions([
                        Action::new(THING, "Body thing").group("Tools"),
                        Action::new(APP, "App thing").group("Tools"),
                    ]);
                    Shell::new(ui.ctx(), None, options)
                });
                let mut slots = Slots::new();
                if app.centre {
                    slots = slots.centre(|ui| {
                        ui.label("The app's centre");
                    });
                }
                let out = shell.show_with(ui, slots, &mut app.body);
                app.fired.extend(out.fired.iter().map(|f| f.id));
                app.cancels += u32::from(out.quit_cancelled);
            },
            app,
        );
    h.run();
    h
}

#[test]
fn the_body_fills_a_free_centre_and_draws_over_the_apps() {
    let mut h = harness();
    h.get_by_label("The body's centre");
    let calls = &h.state().body.calls;
    assert_eq!(
        &calls[..3],
        ["begin", "centre", "end"],
        "one frame's hooks in order"
    );
    h.state_mut().centre = true;
    h.run();
    h.get_by_label("The app's centre");
    assert!(h.query_by_label("The body's centre").is_none());
    assert_eq!(h.state().body.calls.last(), Some(&"end"), "still called");
}

#[test]
fn the_body_adds_debug_sections_and_runs_its_actions() {
    let mut h = harness();
    click(&mut h, "Tools");
    click(&mut h, "Body thing");
    click(&mut h, "Tools");
    click(&mut h, "App thing");
    assert_eq!(h.state().body.things, 1, "the body ran its own");
    assert_eq!(h.state().fired, [APP], "only the app's reach the app");

    click(&mut h, "Windows");
    click(&mut h, "Debug");
    h.get_by_label("The body's section");
    h.get_by_label("egui");
    // CHR-28: the UI thread's faults, the memory read after a pause, the stall log.
    h.get_by_label("Process").click();
    h.run();
    h.get_by_label_contains("UI thread faults");
    #[cfg(target_os = "linux")]
    h.get_by_label_contains("Resident");
    assert!(
        h.query_by_label_contains("No stalls").is_some()
            || h.query_by_label_contains("Stalls, frames of").is_some()
    );

    // THM-23: the Debug window slows every theme animation down and back.
    let slow = format!("Slow motion ×{}", ve_theme::motion::SLOW_FACTOR);
    h.get_by_label(&slow).click();
    h.run();
    assert_eq!(
        ve_theme::motion::slow_factor(&h.ctx),
        ve_theme::motion::SLOW_FACTOR
    );
    h.get_by_label(&slow).click();
    h.run();
    assert_eq!(ve_theme::motion::slow_factor(&h.ctx), 1.0);
}

/// BAS-13: the Debug window's Memory section lists the body's part; its button trims it and shows the report.
#[test]
fn the_memory_section_lists_and_trims_the_body() {
    let mut h = harness();
    h.state_mut().body.cache = 3 << 20;
    click(&mut h, "Windows");
    click(&mut h, "Debug");
    h.get_by_label("Memory").click();
    h.run();
    h.get_by_label("Body cache");
    assert!(h.query_all_by_label("3.0 MiB").count() >= 1, "its bytes");
    h.get_by_label(ve_basics::trim::EGUI_IMAGES);
    h.get_by_label("Not trimmed yet");

    click(&mut h, "Trim (pressure)");
    h.run();
    assert_eq!(h.state().body.cache, 0);
    assert!(
        h.state().body.calls.contains(&"pressure"),
        "trimmed at the level asked"
    );
    let shell = h.state().shell.as_ref().expect("made");
    let report = shell.last_trim().expect("trimmed");
    assert_eq!(report.level, TrimLevel::Pressure);
    assert!(
        report.heap.is_some(),
        "the heap was released after the parts"
    );
    let names: Vec<_> = report.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names.first(), Some(&ve_basics::trim::EGUI_IMAGES));
    assert!(names.contains(&"Body cache"), "{names:?}");
    h.get_by_label("Last trim (pressure): 3.0 MiB freed");
    h.get_by_label("3.0 MiB → 0 B");
}

#[test]
fn quit_asks_while_the_body_is_busy() {
    let mut h = harness();
    h.state_mut().body.busy = true;
    click(&mut h, "File");
    let quit = button(&h, "Quit").expect("Quit in File");
    press_release(&mut h, quit);
    h.run();
    h.get_by_label("Quit Review?");
    h.get_by_label("• Recorder");
    assert_eq!(h.state().cancels, 0, "not answered yet");
    h.key_press(Key::Escape);
    h.run();
    assert!(h.query_by_label("Quit Review?").is_none());
    assert_eq!(h.state().cancels, 1, "the app hears of the cancel once");
}

#[test]
fn reset_storage_resets_the_body() {
    let mut h = harness();
    click(&mut h, ve_basics::BADGE_HOVER);
    h.get_by_label("Reset storage to defaults…").click();
    h.run();
    h.get_by_label("Reset").click();
    h.run();
    assert_eq!(h.state().body.resets, 1);
}
