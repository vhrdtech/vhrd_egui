//! The ring of the keyboard focus: neutral, and drawn only while the keyboard is in use (THM-65).

use egui::{Key, Theme, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::Tokens;
use ve_theme::menu::StopSlider;
use ve_theme::segments::{Segment, Segments};

use crate::red_marks::{edges, harness};

/// Whether something inside the widget called `name` is edged in the colour of the ring.
fn has_ring<S>(h: &Harness<'_, S>, name: &str, theme: Theme) -> bool {
    let ring = Tokens::of(&h.ctx, theme).colors.focus;
    let around = h.get_by_label(name).rect().expand(4.0);
    edges(h, ring).iter().any(|r| around.contains_rect(*r))
}

fn slider(ui: &mut Ui, stop: &mut usize) {
    ui.add(StopSlider::new("FFT size", stop, ["256", "512", "1024"]));
    Segments::new("view")
        .actions([(0, Segment::text("Fit", "Shows it all"))])
        .show(ui);
}

/// A click takes the focus without a ring; the next arrow key shows it, the next click hides it.
#[test]
fn the_ring_is_there_for_the_keyboard_only() {
    for theme in [Theme::Dark, Theme::Light] {
        let mut h = harness(theme, 0, slider);
        let handle = h.get_by_label("FFT size").rect().left_center() + egui::vec2(6.0, 0.0);
        let click = |h: &mut Harness<'_, usize>| {
            h.hover_at(handle);
            h.run();
            h.drag_at(handle);
            h.run();
            h.drop_at(handle);
            h.run();
            let slider = h.get_by_label("FFT size");
            assert!(slider.accesskit_node().is_focused(), "a click focuses it");
        };
        click(&mut h);
        assert!(!has_ring(&h, "FFT size", theme), "{theme:?}: after a click");
        h.key_press(Key::ArrowRight);
        h.run();
        assert_eq!(*h.state(), 1, "the arrow key moves it");
        assert!(has_ring(&h, "FFT size", theme), "{theme:?}: after a key");
        *h.state_mut() = 0;
        h.run();
        click(&mut h);
        assert!(!has_ring(&h, "FFT size", theme), "{theme:?}: clicked again");
    }
}

/// Tab shows the ring where it lands, also as the first thing that happens.
#[test]
fn tab_shows_the_ring() {
    for theme in [Theme::Dark, Theme::Light] {
        let mut h = harness(theme, 0, slider);
        for name in ["FFT size", "FFT size: 256", "Fit"] {
            h.key_press(Key::Tab);
            h.run();
            assert!(h.get_by_label(name).accesskit_node().is_focused(), "{name}");
            assert!(has_ring(&h, name, theme), "{theme:?}: {name}");
        }
        assert!(!has_ring(&h, "FFT size", theme), "{theme:?}: one ring");
    }
}
