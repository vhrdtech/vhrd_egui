//! eframe as the host of a `ve_shell::Shell`: its storage through the shell's [`Load`] and [`Save`], and what it
//! knows of each frame. An app that keeps its `ve_shell::Shell` in an eframe-free crate uses these from its
//! eframe binary.

use std::time::Duration;

use ve_shell::{Load, Save};

/// eframe's storage as the shell reads it at startup: `EframeLoad(storage)` from `CreationContext::storage`.
pub struct EframeLoad<'a>(pub &'a dyn eframe::Storage);

impl Load for EframeLoad<'_> {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get_string(key)
    }
}

/// eframe's storage as the shell saves into it: `EframeSave(storage)` in `eframe::App::save`.
pub struct EframeSave<'a>(pub &'a mut dyn eframe::Storage);

impl Save for EframeSave<'_> {
    fn set_string(&mut self, key: &str, value: String) {
        self.0.set_string(key, value);
    }
}

/// Hand eframe's frame info to the shell's recorder before it draws: the whole previous frame's CPU time and, on
/// native, the monitor's refresh rate.
pub fn host_frame(shell: &mut ve_shell::Shell, frame: &eframe::Frame) {
    let cpu = frame.info().cpu_usage.map(Duration::from_secs_f32);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(window) = frame.winit_window() {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a refresh rate in millihertz fits an f32"
        )]
        let read = || {
            window
                .current_monitor()
                .and_then(|m| m.refresh_rate_millihertz())
                .map(|mhz| mhz as f32 / 1000.0)
        };
        shell.host_frame(cpu, Some(&read));
        return;
    }
    shell.host_frame(cpu, None);
}

/// [`host_frame`] in a window of [`ve_native::run_windows`]: the previous frame's CPU time and the monitor's
/// refresh rate.
pub fn window_frame(shell: &mut ve_shell::Shell, window: &ve_native::WindowFrame<'_>) {
    let cpu = window.cpu_usage().map(Duration::from_secs_f32);
    shell.host_frame(cpu, Some(&|| window.refresh_hz()));
}
