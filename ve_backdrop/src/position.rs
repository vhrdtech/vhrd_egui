//! Where the window is on its monitor, for the emulated transparency to line the blurred wallpaper up with
//! the real one. X11, Windows and macOS tell (egui's `ViewportInfo::inner_rect`); Wayland never does, so
//! there the compositor is asked in its own way (Hyprland: `ve_os::hyprland::Hyprland`), or a [`PositionProvider`].

use egui::{Rect, Vec2};

/// The window on its monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// The window's content rectangle, relative to the top-left corner of its monitor.
    pub window: Rect,
    /// Size of that monitor, in the same unit as `window` (any unit: only the proportions are used).
    pub monitor: Vec2,
    /// Name of the monitor (`DP-1`, `eDP-1`), for desktops with a wallpaper per output.
    pub output: Option<String>,
}

/// Something that knows where the window is. Asked every frame from `ui()`, so it must answer from memory:
/// whatever talks to the compositor runs on a thread of its own and wakes the UI when the answer changes.
///
/// A [`Placement`] is itself a provider that always gives the same answer (an app that knows, a test).
pub trait PositionProvider: Send {
    /// The window's place now, or `None` when it is not known (the wallpaper is then fitted to the window).
    fn placement(&self) -> Option<Placement>;
}

impl PositionProvider for Placement {
    fn placement(&self) -> Option<Placement> {
        Some(self.clone())
    }
}

#[cfg(all(feature = "glass", unix))]
impl From<ve_os::hyprland::Window> for Placement {
    fn from(w: ve_os::hyprland::Window) -> Self {
        Self {
            window: Rect::from_min_size(w.at.into(), w.size.into()),
            monitor: w.monitor.into(),
            output: w.output,
        }
    }
}

/// Which of the process's windows on Hyprland is the one a backdrop is in.
#[cfg(all(feature = "glass", unix))]
#[derive(Debug, Default)]
pub(crate) struct OwnWindow {
    /// Hyprland's address of the window found last.
    address: Option<String>,
}

#[cfg(all(feature = "glass", unix))]
impl OwnWindow {
    /// The place of `ctx`'s window among `windows` (focused last first), found by its title. Of several with that
    /// title it is the one focused last. A title Hyprland does not have yet leaves it at the window found before;
    /// `None` when there was none.
    pub(crate) fn placement(
        &mut self,
        ctx: &egui::Context,
        windows: &[ve_os::hyprland::Window],
    ) -> Option<Placement> {
        let titled = ctx.input(|i| match &i.viewport().title {
            Some(title) => windows.iter().find(|w| w.title == *title),
            // an integration that tells no title: the one focused last
            None => windows.first(),
        });
        let known = self.address.as_deref();
        let own = titled.or_else(|| windows.iter().find(|w| Some(&*w.address) == known))?;
        if known != Some(&*own.address) {
            self.address = Some(own.address.clone());
        }
        Some(own.clone().into())
    }
}

/// The window focused last, whichever a backdrop is in: right for an app of one window. A backdrop left to find its
/// own place tells several apart.
#[cfg(all(feature = "glass", unix))]
impl PositionProvider for ve_os::hyprland::Hyprland {
    fn placement(&self) -> Option<Placement> {
        self.window().map(Placement::from)
    }
}

#[cfg(all(test, feature = "glass", unix))]
mod tests {
    use egui::{Context, RawInput};
    use ve_os::hyprland::Window;

    use super::*;

    fn window(address: &str, title: &str, x: f32) -> Window {
        Window {
            address: address.to_owned(),
            title: title.to_owned(),
            at: [x, 0.0],
            size: [400.0, 300.0],
            monitor: [1920.0, 1080.0],
            output: None,
            floating: false,
            shown: true,
            focused: false,
        }
    }

    /// Where `own` finds the window titled `title`, by its x.
    fn found(own: &mut OwnWindow, title: Option<&str>, windows: &[Window]) -> Option<f32> {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.viewports.entry(input.viewport_id).or_default().title = title.map(str::to_owned);
        let mut placement = None;
        let mut output = ctx.run_ui(input, |ui| {
            placement = own.placement(ui.ctx(), windows);
        });
        output.textures_delta.clear();
        placement.map(|p| p.window.min.x)
    }

    #[test]
    fn each_window_finds_its_own_place() {
        let windows = [window("0xb", "Scope", 900.0), window("0xa", "App", 10.0)];
        let at = |title| found(&mut OwnWindow::default(), title, &windows);
        assert_eq!(at(Some("App")), Some(10.0), "not the one focused last");
        assert_eq!(at(Some("Scope")), Some(900.0));
        assert_eq!(at(Some("Not mapped yet")), None, "no other window's place");
        assert_eq!(
            at(None),
            Some(900.0),
            "no title known: the one focused last"
        );
    }

    #[test]
    fn of_two_with_one_title_the_one_focused_last_is_it() {
        let windows = [window("0xb", "App", 900.0), window("0xa", "App", 10.0)];
        let place = found(&mut OwnWindow::default(), Some("App"), &windows);
        assert_eq!(place, Some(900.0));
    }

    #[test]
    fn a_title_the_compositor_has_not_heard_of_keeps_the_window() {
        let mut own = OwnWindow::default();
        let before = [window("0xb", "Scope", 900.0), window("0xa", "App", 10.0)];
        assert_eq!(found(&mut own, Some("App"), &before), Some(10.0));
        assert_eq!(found(&mut own, Some("App · Bits"), &before), Some(10.0));
        let moved = [
            window("0xb", "Scope", 900.0),
            window("0xa", "App · Bits", 50.0),
        ];
        assert_eq!(found(&mut own, Some("App · Bits"), &moved), Some(50.0));
        assert_eq!(
            found(&mut own, Some("App · New"), &moved[..1]),
            None,
            "it closed"
        );
    }
}
