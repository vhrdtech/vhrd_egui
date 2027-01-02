//! The rows of layered settings (CHR-35) on the settings panel, driven as a person would: a switch and a typed
//! value written to the user's file with its comments kept, Reset, a refused value kept as a draft, a later layer
//! that fixes a row and says so, a bad value at the start, no user file. Each on a small example settings type,
//! in a scratch home. Snapshot `tests/snapshots/layered_page.png`; after an intended visual change:
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_settings`.

use std::ffi::OsString;
use std::num::NonZeroU32;
use std::path::PathBuf;

use egui::accesskit::Role;
use egui::{Key, Modifiers, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use vc_settings::{Files, Tool};
use ve_settings::{Layered, NO_USER_FILE, Sources};
use ve_theme::UiExt as _;
use ve_theme::settings::{SettingsPanel, SettingsState};

/// The settings of an example bench app.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
struct Demo {
    /// The bench the app drives.
    bench: Bench,
}

/// The bench.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
struct Bench {
    /// Whether the bench powers the board at the start
    power: bool,
    /// The bench's name in the device list
    name: String,
    /// The most samples one capture takes
    samples_max: NonZeroU32,
    /// What the bench does when it is left alone
    idle: Idle,
}

/// What a bench left alone does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Idle {
    /// Goes on as it is.
    #[default]
    Nothing,
    /// Turns the board off after an hour.
    TurnOff,
    /// Asks the person.
    Ask,
}

impl Default for Bench {
    fn default() -> Self {
        Self {
            power: true,
            name: "bench".to_owned(),
            samples_max: NonZeroU32::new(256).expect("not zero"),
            idle: Idle::default(),
        }
    }
}

fn tool() -> Tool<Demo> {
    Tool::new("demo", "0.0.0")
}

/// A scratch folder that holds the user's file.
struct Home(tempfile::TempDir);

#[expect(
    clippy::disallowed_methods,
    reason = "a native test writes and reads its scratch user file; the crate's code never touches files"
)]
impl Home {
    /// A home whose user file holds `text`; none when `text` is empty.
    fn with(text: &str) -> Self {
        let home = Self(tempfile::tempdir().expect("a scratch home"));
        if !text.is_empty() {
            std::fs::create_dir_all(home.file().parent().expect("a folder"))
                .expect("the config folder");
            std::fs::write(home.file(), text).expect("the user file");
        }
        home
    }

    fn file(&self) -> PathBuf {
        self.0.path().join("demo").join("demo.toml")
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.file()).expect("the user file")
    }

    /// The settings in this home, with the variables `env` and the flags `sets`.
    fn layered(&self, env: &[(&str, &str)], sets: &[(&str, &str)]) -> Layered<Demo> {
        let tool = tool();
        let files = Files {
            user: Some(self.file()),
            ..Files::default()
        };
        let env: Vec<(String, OsString)> = env
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).into()))
            .collect();
        let var = |name: &str| env.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
        let sets = sets
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        let sources = Sources::new(&tool, files, var, sets);
        Layered::load(tool, sources)
    }
}

/// The panel with the Bench category, and what was not saved.
struct Page {
    layered: Layered<Demo>,
    state: SettingsState,
    failed: Vec<String>,
    below: Below,
}

/// What the app draws under the rows.
#[derive(Clone, Copy)]
enum Below {
    /// The page knows of no second value.
    Plain,
    /// It is asked for one, and no row has one.
    Nothing,
    /// A second value of `bench.power`.
    Power(bool),
}

/// The name of the switch of the second value.
const SECOND: &str = "bench.power on this rig";

/// The words under that switch.
const WHICH: &str = "The value of this rig holds.";

/// Draws the second value of `entry`, if `below` has one.
fn second(ui: &mut egui::Ui, entry: &vc_settings::Entry, below: &mut Below) {
    if let Below::Power(on) = below
        && entry.key == "bench.power"
    {
        ui.check(on, SECOND);
        ui.muted_label(WHICH);
    }
}

fn page(layered: Layered<Demo>) -> Harness<'static, Page> {
    page_below(layered, Below::Plain)
}

fn page_below(layered: Layered<Demo>, below: Below) -> Harness<'static, Page> {
    let page = Page {
        layered,
        state: SettingsState::default(),
        failed: Vec::new(),
        below,
    };
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(900.0, 560.0))
        .with_theme(Theme::Dark)
        .build_ui_state(
            |ui, p: &mut Page| {
                let r = SettingsPanel::new("demo.settings").show(ui, &mut p.state, |s| {
                    let page = ("bench", "Bench", "The bench the app drives");
                    if let Below::Plain = p.below {
                        p.layered.category(s, page.0, page.1, page.2);
                    } else {
                        let mut draw = |ui: &mut egui::Ui, entry: &vc_settings::Entry| {
                            second(ui, entry, &mut p.below);
                        };
                        p.layered.category_with_below(s, page, &mut draw);
                    }
                });
                assert!(!r.close_clicked, "the page has no Close");
                p.failed
                    .extend(p.layered.take_failed().iter().map(ToString::to_string));
            },
            page,
        );
    h.run_steps(4);
    h
}

/// Types `text` into the text field that shows `value`, in place of it, and presses Enter.
fn enter(h: &mut Harness<'static, Page>, value: &str, text: &str) {
    let field = || {
        h.get_all_by_value(value)
            .find(|n| n.accesskit_node().role() == Role::TextInput)
    };
    field().expect("a text field").focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    let focused = h.get_all_by_role(Role::TextInput).find(|n| n.is_focused());
    focused.expect("the field has the focus").type_text(text);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

/// Whether a text field shows `value`.
fn field_shows(h: &Harness<'static, Page>, value: &str) -> bool {
    h.get_all_by_value(value)
        .any(|n| n.accesskit_node().role() == Role::TextInput)
}

#[test]
fn the_switch_writes_the_user_file_and_keeps_its_comments() {
    let home = Home::with("# mine\n[bench]\npower = false # off on this desk\n");
    let mut h = page(home.layered(&[], &[]));
    assert!(
        !h.state().layered.settings().bench.power,
        "the file turned it off"
    );
    h.get_by_label("bench.power");
    h.get_by_role(Role::CheckBox).click();
    h.run_steps(4);
    assert!(h.state().layered.settings().bench.power, "on again");
    assert_eq!(
        home.text(),
        "# mine\n[bench]\npower = true # off on this desk\n"
    );
    assert!(h.state().failed.is_empty(), "{:?}", h.state().failed);
}

#[test]
fn one_of_a_few_texts_is_picked_by_a_click() {
    let home = Home::with("");
    let mut h = page(home.layered(&[], &[]));
    h.get_by_label("bench.idle: Turn off").hover();
    h.run_steps(30);
    h.get_by_label_contains("Turns the board off after an hour.");
    h.get_by_label("bench.idle: Turn off").click();
    h.run_steps(4);
    assert_eq!(h.state().layered.settings().bench.idle, Idle::TurnOff);
    assert_eq!(home.text(), "[bench]\nidle = \"turn_off\"\n");
    h.get_by_label("Reset bench.idle").click();
    h.run_steps(4);
    assert_eq!(h.state().layered.settings().bench.idle, Idle::Nothing);
    assert!(h.state().failed.is_empty(), "{:?}", h.state().failed);
}

#[test]
fn a_choice_a_later_layer_decides_is_off() {
    let home = Home::with("");
    let mut h = page(home.layered(&[("DEMO_BENCH_IDLE", "ask")], &[]));
    let button = h.get_by_label("bench.idle: Nothing");
    assert!(
        button.accesskit_node().is_disabled(),
        "the variable decides"
    );
    button.click();
    h.run_steps(4);
    assert_eq!(h.state().layered.settings().bench.idle, Idle::Ask);
}

#[test]
fn a_number_typed_is_saved_and_reset_takes_it_out() {
    let home = Home::with("");
    let mut h = page(home.layered(&[], &[]));
    enter(&mut h, "256", "2560");
    assert_eq!(h.state().layered.settings().bench.samples_max.get(), 2560);
    assert_eq!(home.text(), "[bench]\nsamples_max = 2560\n");
    assert!(field_shows(&h, "2560"), "the field shows the saved value");
    h.get_by_label("Reset bench.samples_max").click();
    h.run_steps(4);
    assert_eq!(h.state().layered.settings().bench, Bench::default());
    assert!(!home.text().contains("samples_max"), "{}", home.text());
}

/// For a setting where the default in the file is a choice of its own.
#[test]
fn reset_writes_the_default_where_the_app_asks_for_it() {
    let home = Home::with("[bench]\nname = \"rig a\"\nsamples_max = 77\n");
    let layered = home.layered(&[], &[]).reset_writes("bench.name");
    let mut h = page(layered);
    h.get_by_label("Reset bench.name").click();
    h.run_steps(4);
    assert_eq!(home.text(), "[bench]\nname = \"bench\"\nsamples_max = 77\n");
    let reset = h.get_by_label("Reset bench.name");
    assert!(
        reset.accesskit_node().is_disabled(),
        "nothing is left to reset"
    );
    assert!(h.state().failed.is_empty(), "{:?}", h.state().failed);
}

#[test]
fn a_text_typed_is_saved_as_a_text() {
    let home = Home::with("");
    let mut h = page(home.layered(&[], &[]));
    enter(&mut h, "bench", "rig a");
    assert_eq!(h.state().layered.settings().bench.name, "rig a");
    assert_eq!(home.text(), "[bench]\nname = \"rig a\"\n");
}

#[test]
fn a_value_the_setting_does_not_take_stays_as_a_draft_and_nothing_is_written() {
    let home = Home::with("[bench]\nsamples_max = 77\n");
    let mut h = page(home.layered(&[], &[]));
    enter(&mut h, "77", "x");
    let [failed] = &h.state().failed[..] else {
        panic!("one change not saved: {:?}", h.state().failed)
    };
    assert!(failed.contains("samples_max"), "{failed}");
    assert_eq!(
        home.text(),
        "[bench]\nsamples_max = 77\n",
        "the file stays as it was"
    );
    assert!(field_shows(&h, "x"), "the text stays, to be fixed");
    h.get_all_by_value("x")
        .find(|n| n.accesskit_node().role() == Role::TextInput)
        .expect("the field")
        .focus();
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(field_shows(&h, "77"), "Escape takes it back");
    assert_eq!(h.state().failed.len(), 1, "not written again");
}

#[test]
fn a_setting_a_later_layer_decides_says_why_it_cannot_change_here() {
    let home = Home::with("");
    let layered = home.layered(
        &[("DEMO_BENCH_POWER", "false")],
        &[("bench.samples_max", "4")],
    );
    let h = page(layered);
    assert!(
        h.get_by_role(Role::CheckBox).accesskit_node().is_disabled(),
        "the variable decides it"
    );
    h.get_by_label_contains("Comes from the environment DEMO_BENCH_POWER");
    h.get_by_label_contains("Comes from the flag --set");
    let field = h
        .get_all_by_value("4")
        .find(|n| n.accesskit_node().role() == Role::TextInput)
        .expect("the field");
    assert!(field.accesskit_node().is_disabled(), "the flag decides it");
    assert_eq!(h.state().layered.settings().bench.samples_max.get(), 4);
}

#[test]
fn a_bad_value_at_the_start_is_a_problem_and_the_default_stays() {
    let home = Home::with("[bench]\nsamples_max = 0\n");
    let layered = home.layered(&[], &[]);
    assert_eq!(
        *layered.settings(),
        Demo::default(),
        "the bad value is left out"
    );
    assert_eq!(layered.problems().len(), 1, "{:?}", layered.problems());
    let h = page(layered);
    h.get_by_label_contains(&format!("{}:2: `bench.samples_max`", home.file().display()));
}

#[test]
fn without_a_user_file_every_row_is_off_and_says_why() {
    let h = page(Layered::defaults(tool()));
    assert!(h.get_by_role(Role::CheckBox).accesskit_node().is_disabled());
    assert_eq!(
        h.query_all_by_label_contains(NO_USER_FILE).count(),
        4,
        "one line per row"
    );
}

#[test]
fn a_second_value_changes_below_a_row_that_is_off() {
    let home = Home::with("");
    let layered = home.layered(&[("DEMO_BENCH_POWER", "false")], &[]);
    let mut h = page_below(layered, Below::Power(true));
    let second = h.get_by_label(SECOND);
    assert!(
        !second.accesskit_node().is_disabled(),
        "the variable decides the row alone"
    );
    let own = h
        .get_all_by_role(Role::CheckBox)
        .find(|n| n.accesskit_node().is_disabled());
    let own = own.expect("the row's own switch is off").rect();
    assert!(own.bottom() <= second.rect().top(), "the second is below");
    second.click();
    h.run_steps(4);
    assert!(matches!(h.state().below, Below::Power(false)), "it changed");
    assert!(
        !home.file().exists(),
        "the second value is none of the user's file"
    );
    assert!(h.state().failed.is_empty(), "{:?}", h.state().failed);
}

#[test]
fn a_row_without_a_second_value_looks_as_before() {
    let home = Home::with("[bench]\nname = \"rig a\"\n");
    let places = |below: Below| {
        let h = page_below(home.layered(&[], &[]), below);
        let words = h.query_by_label(WHICH).map(|words| words.rect().bottom());
        let keys = [
            "bench.power",
            "bench.name",
            "bench.samples_max",
            "bench.idle",
        ];
        let rows = keys.map(|key| h.get_by_label(&format!("Reset {key}")).rect());
        (rows, words)
    };
    let (without, none) = places(Below::Plain);
    assert_eq!(places(Below::Nothing), (without, none));
    let (with, words) = places(Below::Power(true));
    assert_eq!(with[0], without[0], "its own row starts where it did");
    assert!(with[1].top() > without[1].top(), "and takes more room");
    let words = words.expect("the second value has words");
    assert!(with[1].top() >= words, "the next row is below them");
}

#[test]
fn the_page_in_dark() {
    // no problem here: it would name the scratch folder, which differs per run
    let home = Home::with("[bench]\nname = \"rig a\"\n");
    let mut h = page(home.layered(&[("DEMO_BENCH_POWER", "false")], &[]));
    h.snapshot("layered_page");
}
