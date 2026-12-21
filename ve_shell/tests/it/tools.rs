//! Tool panels (CHR-37, [`ve_shell::Slots::tools`]): toggles at the foot of the left panel's rail, the open
//! tool in a lower split under the page's own panel or filling the panel, the split and the open tool kept.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_shell::{Load, MemoryStorage, Shell, Slots, Tab};

use crate::review::options;

/// Pages on the rail, one with a panel of its own; two tools at the rail's foot; tabs above them when `tabs`.
#[derive(Default)]
struct Tooled {
    shell: Option<Shell>,
    storage: Option<MemoryStorage>,
    /// Left tabs without pages (an app on `left_tabs` alone) instead of the pages.
    tabs: bool,
    /// The tool the saved layout names before the first frame.
    saved_tool: Option<&'static str>,
    /// [`ve_shell::ShellOptions::first_tool`].
    first_tool: Option<&'static str>,
    /// Both tools without a toggle on the rail ([`Tab::off_rail`]).
    off_rail: bool,
}

impl Tooled {
    fn frame(&mut self, ui: &mut egui::Ui) {
        let storage = self.storage.take();
        let saved_tool = self.saved_tool.take();
        let first_tool = self.first_tool;
        let shell = self.shell.get_or_insert_with(|| {
            let mut shell = Shell::new(
                ui.ctx(),
                storage.as_ref().map(|s| s as &dyn Load),
                match first_tool {
                    Some(id) => options().first_tool(id),
                    None => options(),
                },
            );
            if let Some(id) = saved_tool {
                shell.open_tool(id);
            }
            shell
        });
        let mut tools = vec![
            Tab::new("sources", "S", "Sources").summary("Devices and captures"),
            Tab::new("agents", "A", "Agents").count(2),
        ];
        if self.off_rail {
            tools = tools.into_iter().map(Tab::off_rail).collect();
        }
        let mut slots = Slots::new().tools(tools, |ui, id| {
            ui.label(format!("tool {id}"));
        });
        if self.tabs {
            let tabs = vec![Tab::new("files", "F", "Files")];
            slots = slots.left_tabs("Side", tabs, |ui, id| {
                ui.label(format!("tab {id}"));
            });
        } else {
            let places = vec![
                Tab::new("timeline", "1", "Timeline"),
                Tab::new("devices", "2", "Devices").panel("Device list"),
            ];
            slots = slots
                .nav("Pages", places, |ui, id| {
                    ui.label(format!("centre shows {id}"));
                })
                .place_panel(|ui, id| {
                    ui.label(format!("panel of {id}"));
                });
        }
        let _ = shell.show(ui, slots);
    }
}

fn harness(app: Tooled) -> Harness<'static, Tooled> {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 700.0))
        .with_theme(Theme::Dark)
        .build_ui_state(|ui, app: &mut Tooled| app.frame(ui), app);
    h.run();
    h
}

fn shows<S>(h: &Harness<'_, S>, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

/// The rail item `label`: a button (a header may repeat its name).
fn rail_item<'h>(h: &'h Harness<'_, Tooled>, label: &'h str) -> egui_kittest::Node<'h> {
    h.query_all_by_label(label)
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap_or_else(|| panic!("no rail item {label}"))
}

/// Whether the rail item `label` is drawn on: a page lit, a tool pressed.
fn on(h: &Harness<'_, Tooled>, label: &str) -> bool {
    rail_item(h, label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

fn shell<'h>(h: &'h Harness<'_, Tooled>) -> &'h Shell {
    h.state().shell.as_ref().expect("made in the first frame")
}

#[test]
fn a_tool_opens_at_the_rails_foot_and_fills_a_page_without_a_panel() {
    let mut h = harness(Tooled::default());
    assert!(shows(&h, "centre shows timeline"));
    assert!(
        !shows(&h, "tool sources") && !shows(&h, "tool agents"),
        "no tool open at the start"
    );
    let page = rail_item(&h, "Devices").rect().bottom();
    let tool = rail_item(&h, "Sources").rect().top();
    let foot = h.ctx.content_rect().bottom();
    assert!(
        tool - page > foot - rail_item(&h, "Agents").rect().bottom(),
        "the tools stand at the rail's foot, apart from the pages: {page} {tool} {foot}"
    );

    crate::click(&mut h, "Sources");
    assert!(shows(&h, "tool sources"), "the tool fills the panel");
    assert!(on(&h, "Sources") && !on(&h, "Agents"), "drawn pressed");
    assert!(on(&h, "Timeline"), "the page stays lit apart from the tool");
    assert_eq!(shell(&h).tool(), Some("sources"));

    crate::click(&mut h, "Agents");
    assert!(
        shows(&h, "tool agents") && !shows(&h, "tool sources"),
        "one tool open at a time"
    );
    crate::click(&mut h, "Agents");
    assert!(!shows(&h, "tool agents"), "a second press closes it");
    assert!(!on(&h, "Agents"));
    assert_eq!(shell(&h).tool(), None);
}

#[test]
fn a_tool_off_the_rail_docks_as_any_other_and_leaves_the_rail_as_it_is() {
    let mut on_rail = harness(Tooled::default());
    let mut h = harness(Tooled {
        off_rail: true,
        ..Tooled::default()
    });
    assert!(!shows(&h, "Sources") && !shows(&h, "Agents"), "no toggles");
    let page = rail_item(&h, "Timeline").rect();
    assert_eq!(page, rail_item(&on_rail, "Timeline").rect(), "the rail");

    crate::click(&mut on_rail, "Sources");
    h.state_mut()
        .shell
        .as_mut()
        .expect("made in the first frame")
        .open_tool("sources");
    h.run();
    assert_eq!(
        h.get_by_label("tool sources").rect(),
        on_rail.get_by_label("tool sources").rect(),
        "in the same place as from the rail"
    );
    crate::click(&mut h, "Hide Sources");
    assert!(!shows(&h, "tool sources"), "its hide button closes it");
    assert_eq!(shell(&h).tool(), None);
    assert_eq!(page, rail_item(&h, "Timeline").rect(), "the rail stays");
}

#[test]
fn a_page_panel_shows_only_with_its_page_and_a_tool_splits_under_it() {
    let mut h = harness(Tooled::default());
    assert!(!shows(&h, "panel of devices"));
    crate::click(&mut h, "Devices");
    assert!(shows(&h, "centre shows devices"));
    assert!(shows(&h, "panel of devices"), "the page's own panel");
    assert!(shows(&h, "Device list"), "titled by the page");

    crate::click(&mut h, "Sources");
    let panel = h.get_by_label("panel of devices").rect();
    let tool = h.get_by_label("tool sources").rect();
    assert!(panel.bottom() < tool.top(), "the tool in a lower split");
    assert!(
        h.query_by_label("Resize Device list and Sources").is_some(),
        "the split between them has its handle"
    );

    crate::click(&mut h, "Timeline");
    assert!(
        !shows(&h, "panel of devices"),
        "the page's panel goes with it"
    );
    assert!(shows(&h, "tool sources"), "the tool stays open");

    crate::click(&mut h, "Devices");
    crate::click(&mut h, "Hide Sources");
    assert!(!shows(&h, "tool sources"), "its hide button closes it");
    assert!(shows(&h, "panel of devices"));
}

#[test]
fn the_open_tool_and_its_split_survive_a_restart() {
    let mut h = harness(Tooled::default());
    crate::click(&mut h, "Devices");
    crate::click(&mut h, "Agents");
    let handle = h
        .get_by_label("Resize Device list and Agents")
        .rect()
        .center();
    let before = h.get_by_label("tool agents").rect().top();
    h.drag_at(handle);
    h.step();
    h.hover_at(handle - vec2(0.0, 120.0));
    h.step();
    h.event(egui::Event::PointerButton {
        pos: handle - vec2(0.0, 120.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
    let moved = h.get_by_label("tool agents").rect().top();
    assert!(
        moved < before - 60.0,
        "the split moved: {before} to {moved}"
    );

    let mut storage = MemoryStorage::new();
    shell(&h).save(&mut storage);
    let h = harness(Tooled {
        storage: Some(storage),
        ..Default::default()
    });
    assert_eq!(shell(&h).tool(), Some("agents"));
    assert!(shows(&h, "panel of devices") && shows(&h, "tool agents"));
    let after = h.get_by_label("tool agents").rect().top();
    assert!(
        (after - moved).abs() < 2.0,
        "the split's ratio kept: {moved} vs {after}"
    );
}

#[test]
fn a_fresh_layout_opens_the_first_tool_and_a_saved_one_keeps_its_own() {
    let mut h = harness(Tooled {
        first_tool: Some("sources"),
        ..Default::default()
    });
    assert!(shows(&h, "tool sources"), "a fresh layout opens it");
    crate::click(&mut h, "Sources");
    assert!(!shows(&h, "tool sources"));
    let mut storage = MemoryStorage::new();
    shell(&h).save(&mut storage);
    let h = harness(Tooled {
        storage: Some(storage),
        first_tool: Some("sources"),
        ..Default::default()
    });
    assert!(!shows(&h, "tool sources"), "a saved layout keeps it closed");
}

#[test]
fn a_tool_on_the_collapsed_rail_opens_the_panel() {
    let mut h = harness(Tooled {
        saved_tool: Some("sources"),
        ..Default::default()
    });
    assert!(shows(&h, "tool sources"));
    crate::click(&mut h, "Left panel");
    assert!(!shows(&h, "tool sources"), "only the rail is left");
    assert!(on(&h, "Sources"), "still pressed on the rail");
    crate::click(&mut h, "Sources");
    assert!(
        shows(&h, "tool sources"),
        "a press opens the panel, not closes the tool"
    );
}

#[test]
fn a_saved_tool_that_is_gone_leaves_none_open() {
    let h = harness(Tooled {
        saved_tool: Some("inspector"),
        ..Default::default()
    });
    assert!(!shows(&h, "tool sources") && !shows(&h, "tool agents"));
    assert!(!on(&h, "Sources") && !on(&h, "Agents"));
}

#[test]
fn tools_split_under_left_tabs() {
    let mut h = harness(Tooled {
        tabs: true,
        ..Default::default()
    });
    assert!(shows(&h, "tab files"));
    crate::click(&mut h, "Agents");
    let tab = h.get_by_label("tab files").rect();
    let tool = h.get_by_label("tool agents").rect();
    assert!(tab.bottom() < tool.top(), "the tool under the tab");
}

/// The rail with pages and tools in both themes: a page with its panel lit, a tool pressed in the split under it.
#[test]
fn tools_rail_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut h = Harness::builder()
            .with_size(vec2(900.0, 500.0))
            .with_theme(theme)
            .build_ui_state(|ui, app: &mut Tooled| app.frame(ui), Tooled::default());
        h.run();
        crate::click(&mut h, "Devices");
        crate::click(&mut h, "Sources");
        h.hover_at(egui::pos2(600.0, 300.0));
        h.run();
        h.snapshot(format!("tools_rail_{t}"));
        results.extend(h.take_snapshot_results());
    }
}
