//! Document tabs in the shell's top bar (CHR-38, [`ve_shell::Slots::documents`]): what the person does comes
//! back in [`ve_shell::ShellOutput::documents`] by the document's id, and nothing changes until the app acts. A
//! tab's context menu holds the app's entries (CHR-40), disabled with why where one cannot be used.

use egui::accesskit::Role;
use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use egui_kittest::kittest::Queryable;
use ve_shell::{DocMenuEntry, DocMenuPick, DocTab, DocTabs, DocTabsOutput, Shell, Slots};
use ve_theme::topbar::{FIELD_LABEL, close_label};

use crate::review::options;

const MOVE: &str = "Move to a new window";
const MOVE_TIP: &str = "Open this project in a window of its own";
const ALONE: &str = "It is the only project in this window";
const RENAME: &str = "Rename";

/// An app with two open documents that applies none of what the bar reports, only keeps it.
#[derive(Default)]
struct Docs {
    shell: Option<Shell>,
    out: Vec<DocTabsOutput>,
    /// The documents have short names and no tag.
    short: bool,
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
            .menu(DocMenuEntry::new("move", MOVE).tooltip(MOVE_TIP))
            .menu(DocMenuEntry::new("rename", RENAME).off("Projects are named by their folder"))
            .tab(
                DocTab::new("a", if self.short { "bench" } else { "bench.wwt" })
                    .dirty(!self.short)
                    .menu_off("move", ALONE),
            );
        let tabs = if self.short {
            tabs.tab(DocTab::new("b", "empty"))
        } else {
            tabs.tab(DocTab::new("b", "rig.wwt").tag("read-only", "Another app writes it"))
        };
        let out = shell.show(ui, Slots::new().documents(tabs));
        if out.documents != DocTabsOutput::default() {
            self.out.push(out.documents);
        }
    }
}

fn harness() -> Harness<'static, Docs> {
    harness_at(1200.0, Docs::default())
}

/// [harness] in a window `width` points wide, over `docs`.
fn harness_at(width: f32, docs: Docs) -> Harness<'static, Docs> {
    let mut h = Harness::builder()
        .with_size(vec2(width, 500.0))
        .with_theme(Theme::Dark)
        .build_ui_state(|ui, app: &mut Docs| app.frame(ui), docs);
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

/// A secondary click on a tab opens its menu; an entry picked there comes back with the document's id. An entry
/// that cannot be used on that document, or on any, is disabled and says why.
#[test]
fn a_tab_menu_entry_comes_back_with_its_document() {
    let mut h = harness();
    let p = h.get_by_label("rig.wwt").rect().center();
    crate::right_click(&mut h, p);
    let entry = |h: &Harness<'_, Docs>, label: &str| {
        h.query_all_by_label(label)
            .find(|n| n.accesskit_node().role() == Role::Button)
            .map(|n| n.accesskit_node().is_disabled())
    };
    assert_eq!(entry(&h, MOVE), Some(false), "move is open on rig.wwt");
    assert_eq!(entry(&h, RENAME), Some(true), "rename is off everywhere");
    assert!(
        h.query_by_label("Projects are named by their folder")
            .is_some()
    );
    crate::click(&mut h, MOVE);
    let pick = DocTabsOutput {
        menu: Some(DocMenuPick {
            document: "b".into(),
            entry: "move".into(),
        }),
        ..Default::default()
    };
    assert_eq!(h.state().out, [pick]);
    assert!(h.query_by_label(MOVE).is_none(), "the menu closed");

    let p = h.get_by_label("bench.wwt").rect().center();
    crate::right_click(&mut h, p);
    assert_eq!(entry(&h, MOVE), Some(true), "move is off on bench.wwt");
    assert!(h.query_by_label(ALONE).is_some(), "and says why");
    let p = h.get_by_label(MOVE).rect().center();
    crate::pclick(&mut h, p);
    assert_eq!(h.state().out.len(), 1, "a disabled entry does nothing");
}

/// At 1100 points the menu row and two short tabs stand beside the search field (CHR-45): the field narrows
/// toward its least and moves right before anything folds. Snapshot `doc_tabs_1100`.
#[test]
fn at_1100_points_the_menus_and_two_short_tabs_stand() {
    let short = Docs {
        short: true,
        ..Docs::default()
    };
    let mut h = harness_at(1100.0, short);
    for menu in ["File", "View", "Windows", "Help"] {
        assert!(
            h.query_by_label(menu).is_some(),
            "the menu {menu} stands in the row"
        );
    }
    let field = h.get_by_label(FIELD_LABEL).rect();
    for tab in ["bench", "empty"] {
        let r = h.get_by_label(tab).rect();
        assert!(
            r.right() < field.left(),
            "{tab} stands before the field: {r:?}, {field:?}"
        );
    }
    assert!(
        h.query_by_label_contains("projects").is_none(),
        "nothing folds"
    );
    h.snapshot("doc_tabs_1100");
}
