//! Document tabs in the shell's top bar (CHR-38, [`ve_shell::Slots::documents`]): what the person does comes
//! back in [`ve_shell::ShellOutput::documents`] by the document's id, and nothing changes until the app acts.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_shell::{DocTab, DocTabs, DocTabsOutput, Shell, Slots};
use ve_theme::topbar::close_label;

use crate::review::options;

/// An app with two open documents that applies none of what the bar reports, only keeps it.
#[derive(Default)]
struct Docs {
    shell: Option<Shell>,
    out: Vec<DocTabsOutput>,
}

impl Docs {
    fn frame(&mut self, ui: &mut egui::Ui) {
        let shell = self
            .shell
            .get_or_insert_with(|| Shell::new(ui.ctx(), None, options()));
        let tabs = DocTabs::new()
            .kind("projects")
            .new_button("New project")
            .focused("a")
            .tab(DocTab::new("a", "bench.wwt").dirty(true))
            .tab(DocTab::new("b", "rig.wwt").tag("read-only", "Another app writes it"));
        let out = shell.show(ui, Slots::new().documents(tabs));
        if out.documents != DocTabsOutput::default() {
            self.out.push(out.documents);
        }
    }
}

fn harness() -> Harness<'static, Docs> {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 500.0))
        .with_theme(Theme::Dark)
        .build_ui_state(|ui, app: &mut Docs| app.frame(ui), Docs::default());
    h.run();
    h
}

#[test]
fn picks_closes_and_new_come_back_by_id() {
    let mut h = harness();
    assert!(h.query_by_label("bench.wwt").is_some() && h.query_by_label("rig.wwt").is_some());
    let p = h.get_by_label("rig.wwt").rect().center();
    crate::pclick(&mut h, p);
    crate::click(&mut h, &close_label("bench.wwt"));
    crate::click(&mut h, "New project");
    let picked = DocTabsOutput {
        picked: Some("b".into()),
        ..Default::default()
    };
    let close = DocTabsOutput {
        close: Some("a".into()),
        ..Default::default()
    };
    let new = DocTabsOutput {
        new: true,
        ..Default::default()
    };
    assert_eq!(h.state().out, [picked, close, new]);
    assert!(
        h.query_by_label("bench.wwt").is_some(),
        "nothing closes by itself"
    );
}
