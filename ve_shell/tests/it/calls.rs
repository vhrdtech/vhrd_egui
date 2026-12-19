//! BAS-17: the Debug window lists the app's calls in flight on the runtime it gave the shell.

use std::future::pending;
use std::time::Duration;

use egui::{Theme, vec2};
use egui_kittest::kittest::Queryable;
use ve_basics::calls::im_promise::{Promise, Runtime, Settings, Spec, Wake};

use crate::{click, harness_with};

#[test]
fn the_debug_window_lists_the_calls_in_flight() {
    let (runtime, manual) = Runtime::manual(Wake::None, Settings::default());
    let options = crate::review::options().calls(runtime.clone());
    let mut h = harness_with(options, None, vec2(1600.0, 900.0), Theme::Dark);
    click(&mut h, "Windows");
    click(&mut h, "Debug");
    h.get_by_label("Calls").click();
    h.run();
    h.get_by_label("No call runs");
    let _call: Promise<(), std::io::Error> =
        Promise::call(&runtime, Spec::read("devices.scan"), pending);
    manual.advance(Duration::from_secs(3));
    h.run();
    h.get_by_label("1 call runs, oldest first:");
    h.get_by_label("devices.scan (read), 3 s, try 1");
}

#[test]
fn without_a_runtime_the_debug_window_says_so() {
    let mut h = harness_with(
        crate::review::options(),
        None,
        vec2(1600.0, 900.0),
        Theme::Dark,
    );
    click(&mut h, "Windows");
    click(&mut h, "Debug");
    h.get_by_label("Calls").click();
    h.run();
    h.get_by_label("The app gave the shell no runtime: its calls are not listed");
}
