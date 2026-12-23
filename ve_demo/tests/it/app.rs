//! The app as the main window's `WindowApp` (WID-24): what it does around drawing reaches the shell and `main`: the
//! stall log, the swap rehearsal, the input before a pass, the colour behind the ui, what is saved.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use egui::{Event, ImeEvent, RawInput, ViewportCommand, ViewportId, vec2};
use egui_kittest::Harness;
use ve_app::ShellOptions;
use ve_app::ve_shell::RehearsalSettings;
use ve_demo::App;
use ve_demo::pages::Key;

use crate::host::Host;
use crate::shell::{fixed, no_socket};

/// eframe storage in memory.
#[derive(Default)]
pub(crate) struct Memory(HashMap<String, String>);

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

fn host(
    options: ShellOptions,
    page: Option<Key>,
    storage: Option<&'static Memory>,
    with: impl FnOnce(App) -> App + 'static,
) -> Harness<'static, Host> {
    Harness::builder()
        .with_size(vec2(1400.0, 900.0))
        .build_eframe(move |cc| {
            cc.storage = storage.map(|s| s as &dyn eframe::Storage);
            Host::new(cc, move |window| {
                with(App::with_options(window, options, page, no_socket()))
            })
        })
}

/// What `h`'s app saves, for a next start.
pub(crate) fn saved(h: &mut Harness<'_, Host>) -> &'static Memory {
    let mut storage = Memory::default();
    eframe::App::save(h.state_mut(), &mut storage);
    Box::leak(Box::new(storage))
}

#[test]
fn each_stall_reaches_the_sink_once() {
    let mut options = fixed();
    options.shell.process.stall_after = Duration::ZERO;
    let seen: Rc<RefCell<Vec<u64>>> = Rc::default();
    let sink = Rc::clone(&seen);
    let mut h = host(options, Some(Key::Bits), None, move |app| {
        app.log_stalls(Box::new(move |stall| sink.borrow_mut().push(stall.seq)))
    });
    h.run_steps(4);
    // The recorder's clock stands still, so all of them have one time: only the order of arrival tells them apart.
    let logged: Vec<u64> = h.state().chrome().stalls().map(|s| s.seq).collect();
    assert!(logged.len() > 1, "{logged:?}");
    assert_eq!(*seen.borrow(), logged);
}

#[test]
fn a_rehearsal_reports_its_outcome_and_closes_the_window() {
    let mut options = fixed();
    // Refused before it looks at the machine.
    options.shell.rehearsal = RehearsalSettings {
        frames: 0,
        ..RehearsalSettings::default()
    };
    let reported: Rc<RefCell<Vec<String>>> = Rc::default();
    let report = Rc::clone(&reported);
    let mut h = host(options, Some(Key::Bits), None, move |app| {
        app.rehearse_swap(Box::new(move |o| report.borrow_mut().push(o.to_string())))
    });
    let deadline = Instant::now() + Duration::from_secs(30);
    while reported.borrow().is_empty() {
        assert!(Instant::now() < deadline, "the rehearsal never answered");
        std::thread::yield_now();
        h.step();
    }
    let window = &h.output().viewport_output[&ViewportId::ROOT];
    assert!(window.commands.contains(&ViewportCommand::Close));
    h.run_steps(4);
    let reported = reported.borrow();
    assert_eq!(reported.len(), 1, "once: {reported:?}");
    assert!(reported[0].contains("refused"), "{reported:?}");
}

#[test]
fn the_shell_filters_the_input_and_gives_the_colour_behind_it() {
    let mut h = host(fixed(), Some(Key::Bits), None, |app| app);
    h.run_steps(4);
    let ctx = h.ctx.clone();
    let text = Event::Text("a".to_owned());
    let mut input = RawInput {
        events: vec![Event::Ime(ImeEvent::Commit(String::new())), text.clone()],
        ..RawInput::default()
    };
    eframe::App::raw_input_hook(h.state_mut(), &ctx, &mut input);
    assert_eq!(input.events, [text], "the input method's echo is dropped");

    let visuals = ctx.global_style().visuals.clone();
    assert_eq!(
        eframe::App::clear_color(h.state(), &visuals),
        visuals.panel_fill.to_normalized_gamma_f32()
    );
}

#[test]
fn the_picked_page_comes_back_after_a_restart() {
    let mut h = host(fixed(), Some(Key::Bits), None, |app| app);
    h.run_steps(4);
    let storage = saved(&mut h);
    let mut h = host(fixed(), None, Some(storage), |app| app);
    h.run_steps(4);
    assert_eq!(h.state().chrome().place(), Some(Key::Bits.key()));
    assert!(eframe::App::persist_egui_memory(h.state()));
}
