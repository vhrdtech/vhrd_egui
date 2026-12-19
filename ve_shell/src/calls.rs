//! The Debug window's *Calls* section (BAS-17): the app's calls in flight on its runtime.

use std::time::Duration;

use egui::Ui;
use im_promise::Runtime;
use ve_i18n::t;

/// Lists the calls in flight on `runtime`, oldest first; says so when the app gave the shell none.
pub(crate) fn section(ui: &mut Ui, runtime: Option<&Runtime>) {
    ui.collapsing(t!("calls-section"), |ui| {
        let Some(runtime) = runtime else {
            ui.weak(t!("calls-no-runtime"));
            return;
        };
        let mut calls = runtime.in_flight();
        if calls.is_empty() {
            ui.weak(t!("calls-idle"));
            return;
        }
        calls.sort_by_key(|call| std::cmp::Reverse(call.age));
        ui.label(t!("calls-in-flight", n = calls.len()));
        for call in &calls {
            ui.label(t!(
                "calls-row",
                name = call.name,
                kind = call.kind.as_str(),
                seconds = call.age.as_secs(),
                attempt = call.attempt
            ));
        }
        // the ages move without a wake
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    });
}
