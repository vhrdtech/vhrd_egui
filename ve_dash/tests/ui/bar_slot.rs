//! A bar cell the app draws itself (CHR-44): its widgets sit in the cell and take their own clicks, the cell
//! reports none, and folded, the fold lists the slot by name with its widgets under it.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_dash::{BarOutput, BarSettings, BottomBar, Item, Jobs, Messages};
use ve_theme::Tokens;

/// The slot's width, points.
const SLOT_PX: f32 = 120.0;

struct App {
    settings: BarSettings,
    jobs: Jobs,
    messages: Messages,
    picks: u32,
    /// The least width of the slot, which never folds then.
    pinned: Option<f32>,
    out: Option<BarOutput>,
}

impl App {
    fn bar(&mut self, ui: &mut egui::Ui) {
        let bar_h = Tokens::of_ui(ui).chrome.bottom_bar;
        ui.add_space(ui.available_height() - bar_h);
        let picks = &mut self.picks;
        let tools = Item::slot("tools", "View tools", SLOT_PX);
        let tools = match self.pinned {
            Some(least) => tools.pinned(least),
            None => tools,
        };
        let out = BottomBar::new(&mut self.settings, &self.jobs, &self.messages)
            .left(Item::text("Connected to dev0"))
            .left(Item::text("untitled.sw"))
            .right(tools)
            .right(Item::readout("frame", "frame", "4.2 ms", 7))
            .content("tools", move |ui| {
                if ui.button("Pick").on_hover_text("Pick a tool").clicked() {
                    *picks += 1;
                }
            })
            .show(ui);
        self.out = Some(out);
    }

    fn item(&self, id: &str) -> Option<egui::Rect> {
        let out = self.out.as_ref().expect("the bar ran");
        out.items.iter().find(|(i, _)| i == id).map(|(_, r)| *r)
    }
}

fn harness(width: f32) -> Harness<'static, App> {
    harness_with(width, None)
}

fn harness_with(width: f32, pinned: Option<f32>) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(width, 320.0))
        .with_theme(Theme::Dark)
        .build_ui_state(
            |ui, app: &mut App| app.bar(ui),
            App {
                settings: BarSettings::default(),
                jobs: Jobs::default(),
                messages: Messages::default(),
                picks: 0,
                pinned,
                out: None,
            },
        );
    ve_dash::reset_steady(&h.ctx);
    h.run();
    h
}

/// The app's button sits inside the slot's cell, as wide as asked, and its click is the app's alone.
#[test]
fn a_slot_holds_the_apps_widgets() {
    let mut h = harness(900.0);
    let cell = h.state().item("tools").expect("the slot is on the bar");
    assert!(
        cell.width() >= SLOT_PX,
        "the cell holds the asked width: {cell:?}"
    );
    let button = h.get_by_label("Pick").rect();
    assert!(cell.contains(button.center()), "{button:?} inside {cell:?}");
    h.get_by_label("Pick").click();
    h.run();
    assert_eq!(h.state().picks, 1);
    assert_eq!(
        h.state().out.as_ref().and_then(|o| o.clicked.clone()),
        None,
        "the bar reports no click of its own"
    );
}

/// A click on the slot's empty part is no click of the bar's.
#[test]
fn a_slot_cell_is_no_button() {
    let mut h = harness(900.0);
    let cell = h.state().item("tools").expect("the slot is on the bar");
    let pos = egui::pos2(cell.right() - 4.0, cell.center().y);
    h.hover_at(pos);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.run();
    let out = h.state().out.as_ref().expect("the bar ran");
    assert_eq!(out.clicked, None);
    assert_eq!(h.state().picks, 0);
}

/// Narrow, the slot folds: the fold lists it by name and its widgets still work there.
#[test]
fn a_folded_slot_keeps_its_widgets() {
    let mut h = harness(160.0);
    assert!(h.state().item("tools").is_none(), "the slot folded");
    assert!(h.query_by_label("Pick").is_none());
    h.get_by_label_contains("more items").click();
    h.run();
    h.get_by_label("View tools");
    h.get_by_label("Pick").click();
    h.run();
    assert_eq!(h.state().picks, 1);
}

/// Narrow, everything but the pinned slot folds, and its button works.
#[test]
fn a_pinned_slot_stays_while_all_else_folds() {
    let mut h = harness_with(220.0, Some(60.0));
    let cell = h.state().item("tools").expect("it is on the bar");
    assert!(cell.width() >= SLOT_PX, "there is room for it: {cell:?}");
    h.get_by_label("Pick").click();
    h.run();
    assert_eq!(h.state().picks, 1);
    h.get_by_label_contains("more items").click();
    h.run();
    for folded in ["Connected to dev0", "untitled.sw"] {
        assert!(h.query_by_label_contains(folded).is_some(), "{folded}");
    }
    assert!(h.query_by_label("View tools").is_some(), "the cell alone");
}

/// Narrower than that, it gives up room down to its least width.
#[test]
fn a_pinned_slot_narrows_and_never_goes() {
    const LEAST: f32 = 60.0;
    let mut last = f32::INFINITY;
    for width in [220.0, 180.0, 150.0, 120.0, 80.0] {
        let h = harness_with(width, Some(LEAST));
        let cell = h.state().item("tools").expect("it is on the bar").width();
        assert!(
            (LEAST..=last).contains(&cell),
            "{width}: {cell} after {last}"
        );
        last = cell;
    }
    assert!(last < SLOT_PX, "it narrowed: {last}");
}

/// BAS-20: a job and a message list held by a thread wake the bar's window and never keep its context.
#[test]
fn the_handles_of_a_bar_never_keep_the_context() {
    let h = harness(900.0);
    let kept = std::sync::Arc::new(());
    let context = std::sync::Arc::downgrade(&kept);
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, kept));
    let owner = ve_basics::RepaintOwner::new(&h.ctx);
    let messages = h.state().messages.clone();
    let job = h.state().jobs.start("Copy");
    drop(h);
    assert!(context.upgrade().is_some(), "the owner keeps it");
    drop(owner);
    assert!(context.upgrade().is_none());
    job.set(0.5);
    messages.push(ve_dash::Message::new(ve_theme::Tone::Good, "closed"));
}
