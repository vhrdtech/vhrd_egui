//! A panel of views where one view holds rows and another free content (CHR-33): the rows pick, the rail
//! switches to the free view and back.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::panel::{PanelForm, PanelSettings, Row, SidePanel, SidePanelState, View};

#[derive(Default)]
struct Mixed {
    state: SidePanelState,
    clicked: Option<String>,
}

fn mixed(ui: &mut egui::Ui, m: &mut Mixed) {
    let settings = PanelSettings {
        form: PanelForm::RailAndList,
        ..PanelSettings::default()
    };
    // spirit-level: allow(egui-panel-api) ve_theme's own SidePanel, not egui's old one
    let out = SidePanel::<String>::new("mixed", "Left")
        .nav(true)
        .filter(false)
        .settings(settings)
        .views([View::new("≡", "Pages").list(), View::new("⊞", "Sources")])
        .show_views(
            ui,
            &mut m.state,
            |b| {
                b.row(Row::new("session".to_owned(), "Session"));
                b.row(Row::new("devices".to_owned(), "Devices"));
            },
            |ui, view| {
                ui.label(format!("free content of view {view}"));
            },
        );
    if out.clicked.is_some() {
        m.clicked = out.clicked;
    }
}

fn harness() -> Harness<'static, Mixed> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(800.0, 500.0))
        .build_ui_state(mixed, Mixed::default());
    h.run_steps(4);
    h
}

#[test]
fn a_list_view_shows_rows_and_a_free_view_its_content() {
    let mut h = harness();
    assert!(
        h.query_by_label("Devices").is_some(),
        "the list view's rows"
    );
    assert!(
        h.query_by_label("free content of view 0").is_none(),
        "a list view draws no free content"
    );
    h.get_by_label("Devices").click();
    h.run_steps(4);
    assert_eq!(h.state().clicked.as_deref(), Some("devices"));
    h.get_by_label("Sources").click();
    h.run_steps(4);
    assert_eq!(h.state().state.view, 1);
    assert!(h.query_by_label("free content of view 1").is_some());
    assert!(
        h.query_by_label("Devices").is_none(),
        "the rows went with their view"
    );
}

/// A panel with places above its views (CHR-36): a place click comes back and leaves the view and the panel.
#[derive(Default)]
struct Placed {
    state: SidePanelState,
    place: Option<usize>,
}

fn placed(ui: &mut egui::Ui, m: &mut Placed) {
    let settings = PanelSettings {
        form: PanelForm::RailAndList,
        ..PanelSettings::default()
    };
    // spirit-level: allow(egui-panel-api) ve_theme's own SidePanel, not egui's old one
    let out = SidePanel::<String>::new("placed", "Left")
        .filter(false)
        .settings(settings)
        .places(
            [View::new("1", "Session"), View::new("2", "Devices")],
            m.place,
        )
        .views([View::new("⊞", "Sources"), View::new("A", "Agents")])
        .show_view_ui(ui, &mut m.state, |ui, view| {
            ui.label(format!("free content of view {view}"));
        });
    if out.place_clicked.is_some() {
        m.place = out.place_clicked;
    }
}

#[test]
fn a_place_on_the_rail_leaves_the_view_and_the_panel() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(800.0, 500.0))
        .build_ui_state(placed, Placed::default());
    h.run_steps(4);
    h.get_by_label("Agents").click();
    h.run_steps(4);
    assert_eq!(h.state().state.view, 1);
    h.get_by_label("Devices").click();
    h.run_steps(4);
    assert_eq!(h.state().place, Some(1));
    assert_eq!(h.state().state.view, 1, "the view stays");
    assert!(h.query_by_label("free content of view 1").is_some());

    h.state_mut().state.shown = ve_theme::panel::Shown::Rail;
    h.run_steps(4);
    h.get_by_label("Session").click();
    h.run_steps(4);
    assert_eq!(
        h.state().place,
        Some(0),
        "the collapsed rail holds the places too"
    );
    assert_eq!(
        h.state().state.shown,
        ve_theme::panel::Shown::Rail,
        "a place keeps the rail"
    );
}

/// A panel with tools at its rail's foot (CHR-37) and no content of its own: the rail alone until a tool
/// opens; the host keeps the open tool from the picks that come back.
#[derive(Default)]
struct Tooled {
    state: SidePanelState,
    split: ve_theme::split::SplitState,
    open: Option<usize>,
}

fn tooled(ui: &mut egui::Ui, m: &mut Tooled) {
    let settings = PanelSettings {
        form: PanelForm::RailAndList,
        ..PanelSettings::default()
    };
    // spirit-level: allow(egui-panel-api) ve_theme's own SidePanel, not egui's old one
    let out = SidePanel::<String>::new("tooled", "Left")
        .filter(false)
        .settings(settings)
        .places([View::new("1", "Session")], Some(0))
        .tools(
            [View::new("S", "Sources"), View::new("A", "Agents")],
            m.open,
        )
        .tool_ui(&mut m.split, |ui, i| {
            ui.label(format!("tool {i}"));
        })
        .empty(true)
        .show_ui(ui, &mut m.state, |ui| {
            ui.label("own content");
        });
    match out.tool_pick {
        Some(ve_theme::panel::ToolPick::Open(i)) => m.open = Some(i),
        Some(ve_theme::panel::ToolPick::Close) => m.open = None,
        None => {}
    }
}

#[test]
fn a_tool_fills_an_empty_panel_and_its_hide_button_closes_it() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(800.0, 500.0))
        .build_ui_state(tooled, Tooled::default());
    h.run_steps(4);
    assert!(
        h.query_by_label("Collapse Left").is_none(),
        "empty: the rail alone"
    );
    assert_eq!(
        h.state().state.shown,
        ve_theme::panel::Shown::Open,
        "kept open"
    );
    h.get_by_label("Agents").click();
    h.run_steps(4);
    assert_eq!(h.state().open, Some(1));
    assert!(h.query_by_label("tool 1").is_some(), "the tool fills it");
    assert!(
        h.query_by_label("own content").is_none(),
        "an empty panel draws none of its own"
    );
    h.get_by_label("Hide Agents").click();
    h.run_steps(4);
    assert_eq!(h.state().open, None);
    assert!(h.query_by_label("tool 1").is_none());
}
