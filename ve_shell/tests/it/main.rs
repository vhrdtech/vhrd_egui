//! Headless UI tests of the shell through egui_kittest on a plain `egui::Context`, no eframe (CHR-14): the chrome
//! on a single-view review app (`review.rs`, `chrome.rs`), its command palette (`palette.rs`), its saved state
//! (`storage.rs`), the scale and scroll speeds (`view.rs`), a body that fills the rest (`body.rs`), the swap
//! rehearsal (`rehearse.rs`). The whole window is pixel-compared at 1600 and 900 px in both themes
//! (`tests/snapshots/shell_{1600,900}_{dark,light}.png`);
//! after an intended visual change: `UPDATE_SNAPSHOTS=1 cargo test -p ve_shell --test it` and commit the PNGs.
#![expect(
    clippy::disallowed_methods,
    reason = "native-only tests: temp folders and the real clock; the lib is a web crate"
)]

mod badge;
mod body;
mod calls;
mod chrome;
mod closing;
mod doc_tabs;
mod nav;
mod palette;
mod rail;
mod rehearse;
mod resume;
mod review;
mod storage;
mod tabs;
mod tools;
mod view;

use egui::{Event, Modifiers, PointerButton, Pos2, Theme, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use review::Review;
use ve_shell::{Load, MemoryStorage, Shell, ShellOptions};

/// The review app, made in the harness's first frame on the harness's context.
pub struct App {
    review: Option<Review>,
    /// What the shell is made from in the first frame.
    make: Option<(ShellOptions, Option<MemoryStorage>)>,
}

impl App {
    pub fn review(&self) -> &Review {
        self.review.as_ref().expect("made in the first frame")
    }

    pub fn review_mut(&mut self) -> &mut Review {
        self.review.as_mut().expect("made in the first frame")
    }

    fn frame(&mut self, ui: &mut egui::Ui) {
        if let Some((options, storage)) = self.make.take() {
            let shell = Shell::new(ui.ctx(), storage.as_ref().map(|s| s as &dyn Load), options);
            self.review = Some(Review::new(shell));
        }
        self.review_mut().frame(ui);
    }
}

pub fn harness_with(
    options: ShellOptions,
    storage: Option<MemoryStorage>,
    size: Vec2,
    theme: Theme,
) -> Harness<'static, App> {
    let app = App {
        review: None,
        make: Some((options, storage)),
    };
    let mut h = Harness::builder()
        .with_size(size)
        .with_theme(theme)
        .with_step_dt(1.0 / 40.0)
        .build_ui_state(|ui, app: &mut App| app.frame(ui), app);
    h.run();
    h
}

pub fn harness_sized(size: Vec2, theme: Theme) -> Harness<'static, App> {
    harness_with(review::options(), None, size, theme)
}

pub fn harness() -> Harness<'static, App> {
    harness_sized(vec2(1600.0, 900.0), Theme::Dark)
}

/// A press and a release a frame apart at `p`, without running on: the top bar's menus act on the pointer, as a
/// person clicks.
pub fn press_release<S>(h: &mut Harness<'_, S>, p: Pos2) {
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.event(Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
}

/// A right click at `p` with the pointer, then run until the UI settles.
pub fn right_click<S>(h: &mut Harness<'_, S>, p: Pos2) {
    h.hover_at(p);
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: p,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
}

/// [`press_release`], then run until the UI settles.
pub fn pclick<S>(h: &mut Harness<'_, S>, p: Pos2) {
    press_release(h, p);
    h.run();
}

/// The centre of the first button labelled `label`, one of a few buttons too.
pub fn button<S>(h: &Harness<'_, S>, label: &str) -> Option<Pos2> {
    h.query_all_by_label(label)
        .find(|n| {
            use egui::accesskit::Role;
            matches!(n.accesskit_node().role(), Role::Button | Role::RadioButton)
        })
        .map(|n| n.rect().center())
}

/// Click the button labelled `label` with the pointer.
pub fn click<S>(h: &mut Harness<'_, S>, label: &str) {
    let p = button(h, label).unwrap_or_else(|| panic!("no button {label}"));
    pclick(h, p);
}
