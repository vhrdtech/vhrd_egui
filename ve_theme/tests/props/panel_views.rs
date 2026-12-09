//! A panel of views where one view holds rows and another free content (CHR-33): the rows pick, the rail
//! switches to the free view and back.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::icons::ph;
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
        .views([
            View::new(ph::LIST, "Pages").list(),
            View::new(ph::TREE_STRUCTURE, "Sources"),
        ])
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
        .with_size(vec2(800.0, 500.0))
        .build_ui_state(mixed, Mixed::default());
    ve_theme::setup(&h.ctx);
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
