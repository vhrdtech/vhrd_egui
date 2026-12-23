//! A trackpad pinch on Wayland as egui's zoom (PLT-21).
//!
//! winit 0.30 makes a pinch event only on macOS and iOS, so on Wayland `egui::InputState::zoom_delta` never sees a
//! pinch. A compositor sends one only through the pointer gestures protocol (`zwp_pointer_gestures_v1`) and only to
//! the client whose surface has the pointer. [`Pinch::start`] binds that protocol on the connection winit opened, on
//! an event queue a thread of its own reads; [`Pinch::feed`] hands the zoom made since the last frame to egui's raw
//! input as one [`egui::Event::Zoom`], from `eframe::App::raw_input_hook` or `ve_native`'s `WindowApp::raw_input`.
//!
//! Every reader on a connection hears every pinch on the app's surfaces, so each keeps only those over the surface of
//! its own window: a pinch over one window does not zoom another.
//!
//! On other platforms, under X11 and where the compositor lacks the protocol, the [`Pinch`] feeds nothing: macOS
//! gets its pinch from winit.

use std::sync::{Arc, Mutex, PoisonError};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

#[cfg(target_os = "linux")]
mod wayland;

/// The zoom pinched over one window as egui takes it; owned by what runs in the window, fed into each frame's raw
/// input.
#[derive(Default)]
pub struct Pinch {
    /// The zoom made since it was last fed.
    steps: Arc<Mutex<Steps>>,
    /// The thread that reads the window's pinches; none feeds nothing.
    #[cfg(target_os = "linux")]
    _reader: Option<wayland::Reader>,
}

impl Pinch {
    /// Starts reading the pinches over `window`, each step waking `ctx`. `window` is eframe's `CreationContext` or a
    /// winit `Window`.
    ///
    /// Keep the `Pinch` in what the window runs: eframe and `ve_native` drop that while the window and its display
    /// are open, and the drop stops the reading. A `Pinch` that outlives the display reads a closed one.
    #[must_use]
    pub fn start(ctx: &egui::Context, window: &(impl HasDisplayHandle + HasWindowHandle)) -> Self {
        let steps = Arc::new(Mutex::new(Steps::default()));
        #[cfg(target_os = "linux")]
        let reader = wayland::Reader::start(ctx, window, Arc::clone(&steps));
        #[cfg(not(target_os = "linux"))]
        let _ = (ctx, window);
        Self {
            steps,
            #[cfg(target_os = "linux")]
            _reader: reader,
        }
    }

    /// Whether pinches are read: the window is on Wayland and the compositor has the protocol, as far as known when
    /// it started.
    #[must_use]
    pub fn reads(&self) -> bool {
        #[cfg(target_os = "linux")]
        return self._reader.is_some();
        #[cfg(not(target_os = "linux"))]
        false
    }

    /// Adds the zoom pinched since the last call to `raw` as one [`egui::Event::Zoom`]; nothing when there was none.
    pub fn feed(&self, raw: &mut egui::RawInput) {
        if let Some(factor) = self
            .steps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            raw.events.push(egui::Event::Zoom(factor));
        }
    }
}

/// A pinch's steps as the compositor reports them, the scale since the pinch began, turned into the zoom since it
/// was last taken.
#[derive(Debug)]
struct Steps {
    /// The scale of the pinch at its last step; none between pinches.
    #[cfg_attr(
        all(not(target_os = "linux"), not(test)),
        expect(dead_code, reason = "only the Wayland reader steps a pinch")
    )]
    last: Option<f64>,
    /// The zoom since it was last taken: the product of the steps.
    pending: f64,
}

impl Default for Steps {
    fn default() -> Self {
        Self {
            last: None,
            pending: 1.0,
        }
    }
}

impl Steps {
    /// A pinch began: its scale is 1.
    #[cfg_attr(
        all(not(target_os = "linux"), not(test)),
        expect(dead_code, reason = "only the Wayland reader steps a pinch")
    )]
    fn begin(&mut self) {
        self.last = Some(1.0);
    }

    /// The pinch is at `scale` times its size when it began; a step outside a pinch, or not positive, is dropped.
    #[cfg_attr(
        all(not(target_os = "linux"), not(test)),
        expect(dead_code, reason = "only the Wayland reader steps a pinch")
    )]
    fn update(&mut self, scale: f64) {
        if let Some(last) = self.last.filter(|l| *l > 0.0)
            && scale > 0.0
            && scale.is_finite()
        {
            self.pending *= scale / last;
            self.last = Some(scale);
        }
    }

    /// The pinch ended, done or cancelled: what it zoomed stays.
    #[cfg_attr(
        all(not(target_os = "linux"), not(test)),
        expect(dead_code, reason = "only the Wayland reader steps a pinch")
    )]
    fn end(&mut self) {
        self.last = None;
    }

    /// The zoom since the last take, when there was one.
    fn take(&mut self) -> Option<f32> {
        let factor = std::mem::replace(&mut self.pending, 1.0);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a zoom factor is near 1, well inside f32"
        )]
        let factor = factor as f32;
        (factor != 1.0 && factor.is_finite()).then_some(factor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_of_one_pinch_zoom_by_the_scale_reached() {
        let mut s = Steps::default();
        s.begin();
        s.update(1.25);
        s.update(1.5);
        let first = s.take().expect("a zoom");
        assert!((first - 1.5).abs() < 1e-6, "{first}");
        s.update(3.0);
        let second = s.take().expect("a zoom");
        assert!(
            (second - 2.0).abs() < 1e-6,
            "the steps since the last take: {second}"
        );
        s.end();
        assert_eq!(s.take(), None, "nothing since");
    }

    #[test]
    fn a_step_outside_a_pinch_or_not_positive_is_dropped() {
        let mut s = Steps::default();
        s.update(2.0);
        assert_eq!(s.take(), None, "no pinch began");
        s.begin();
        s.update(0.0);
        s.update(-1.0);
        s.update(f64::NAN);
        assert_eq!(s.take(), None);
        s.update(0.5);
        let out = s.take().expect("a zoom out");
        assert!((out - 0.5).abs() < 1e-6, "{out}");
    }

    #[test]
    fn feed_adds_one_zoom_event_and_then_none() {
        let pinch = Pinch::default();
        pinch.steps.lock().expect("steps").begin();
        pinch.steps.lock().expect("steps").update(2.0);
        let mut raw = egui::RawInput::default();
        pinch.feed(&mut raw);
        assert!(
            matches!(raw.events.as_slice(), [egui::Event::Zoom(z)] if (*z - 2.0).abs() < 1e-6),
            "{:?}",
            raw.events
        );
        pinch.feed(&mut raw);
        assert_eq!(raw.events.len(), 1, "no second zoom");
        assert!(!pinch.reads());
    }
}
