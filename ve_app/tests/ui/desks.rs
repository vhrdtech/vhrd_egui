//! A layout per owner (WID-20): two projects with different splits each keep theirs over switches between them and
//! over a save and reopen; one's layout taken out, closed and given back under another key, all its widgets there.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_app::Layout;
use ve_app::prelude::*;
use ve_app::ve_shell::MemoryStorage;

use crate::views::{Board, Host, harness_with, options};

fn shell<'h>(h: &'h mut Harness<'_, Host>) -> &'h mut Shell {
    h.state_mut().shell.as_mut().expect("built")
}

fn show(h: &mut Harness<'_, Host>, owner: &str) {
    shell(h).show_owner(owner);
    h.run();
}

/// Beta over Alpha in one column, without Gamma.
fn column() -> serde_json::Value {
    let options = options().default_layout(|| {
        Layout::Vertical(vec![
            (1.0, Layout::View("beta")),
            (1.0, Layout::View("alpha")),
        ])
    });
    let mut h = harness_with(options, Board::default(), None);
    shell(&mut h)
        .arrangement_of("", |_, _| true)
        .expect("serializes")
}

/// P in the fresh layout (Alpha left of Beta, Gamma under both), Q in [`column`].
fn two_owners() -> Harness<'static, Host> {
    let mut h = harness_with(options(), Board::default(), None);
    show(&mut h, "p");
    shell(&mut h).arrange_beside("q", column()).expect("taken");
    h.run();
    h
}

#[track_caller]
fn assert_fresh_splits(h: &Harness<'_, Host>) {
    let at = |label| h.get_by_label(label).rect().center();
    let (alpha, beta, gamma) = (at("Alpha body"), at("Beta body"), at("Gamma count 0"));
    assert!(beta.x > alpha.x, "Beta right of Alpha");
    assert!(gamma.y > alpha.y, "Gamma under both");
}

#[track_caller]
fn assert_column(h: &Harness<'_, Host>) {
    let at = |label| h.get_by_label(label).rect().center();
    assert!(at("Alpha body").y > at("Beta body").y, "Alpha under Beta");
    assert!(h.query_by_label("Gamma count 0").is_none(), "no Gamma");
}

#[test]
fn two_owners_keep_their_splits_over_switches_and_a_reopen() {
    let mut h = two_owners();
    assert_fresh_splits(&h);
    show(&mut h, "q");
    assert_column(&h);
    assert!(!h.state().shell().is_view_open("gamma"), "asked of q");
    show(&mut h, "p");
    assert_fresh_splits(&h);
    assert!(h.state().shell().is_view_open("gamma"), "asked of p");

    let mut store = MemoryStorage::new();
    shell(&mut h).save(&mut store);
    let mut h = harness_with(options(), Board::default(), Some(store));
    show(&mut h, "q");
    assert_column(&h);
    show(&mut h, "p");
    assert_fresh_splits(&h);
}

/// The list of open widgets names the desk and the page of each, also of the owner not in front (WID-26).
#[test]
fn each_open_widget_names_its_desk() {
    let mut h = two_owners();
    let page = shell(&mut h).page().to_owned();
    let ctx = h.ctx.clone();
    let open: Vec<_> = shell(&mut h)
        .open_widgets()
        .map(|open| {
            assert_eq!(open.page, page, "the only page");
            let view = open.widget.app_view().expect("a view").to_owned();
            (
                open.owner.to_owned(),
                view,
                open.frame.place(&ctx).is_some(),
            )
        })
        .collect();
    let of = |owner: &str| {
        let mut views: Vec<_> = open.iter().filter(|(o, ..)| o == owner).collect();
        views.sort();
        views
            .iter()
            .map(|(_, view, shown)| (view.as_str(), *shown))
            .collect::<Vec<_>>()
    };
    assert_eq!(of("p"), [("alpha", true), ("beta", true), ("gamma", true)]);
    assert_eq!(of("q"), [("alpha", false), ("beta", false)], "behind");
}

/// Shows the id the shell gave it.
#[derive(Serialize, Deserialize)]
struct ShowsId;

#[typetag::serde]
impl Widget for ShowsId {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Shows id"
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, id: Id) {
        ui.label(format!("id {id:?}"));
    }
}

/// Slots are numbered per desk: without the desk in a widget's id, the first widgets of two owners would share the
/// state they keep under it.
#[test]
fn the_widgets_of_two_owners_have_ids_of_their_own() {
    let options = crate::fixed(ShellOptions::new("Ids", ve_basics::build_info!()))
        .default_widgets(|| vec![Box::new(ShowsId)]);
    let mut h = crate::harness(options);
    let shown = |h: &Harness<'_, Shell>| h.get_by_label_contains("id ").accesskit_node().value();
    let first = shown(&h);
    h.state_mut().show_owner("q");
    h.run();
    assert_ne!(shown(&h), first);
}

#[test]
fn a_closed_owner_comes_back_under_another_key() {
    let mut h = two_owners();
    let q = shell(&mut h)
        .arrangement_of("q", |_, _| true)
        .expect("serializes");
    shell(&mut h).close_owner("q");
    let owners: Vec<&str> = h.state().shell().owners().collect();
    assert_eq!(owners, ["", "p"], "q forgotten");
    assert_eq!(
        h.state().shell().widgets().count(),
        6,
        "p's and no one's stay"
    );

    shell(&mut h).arrange_beside("r", q).expect("taken");
    show(&mut h, "r");
    assert_column(&h);
    show(&mut h, "p");
    assert_fresh_splits(&h);
}

/// Two timelines of a project are two widgets of one type with equal seeds: closed and reopened beside a project
/// that has one open, both are there.
#[test]
fn both_widgets_of_one_type_come_back_with_their_owner() {
    let levels = |h: &Harness<'_, Shell>| {
        let shown = h.state().page_widgets("");
        shown.filter(|w| w.base_title() == "Level").count()
    };
    let mut h = crate::harness(crate::options());
    h.state_mut().show_owner("p");
    h.run();
    crate::open_level(&mut h);
    assert_eq!(levels(&h), 2, "the fresh one and the one opened");
    let kept = h
        .state()
        .arrangement_of("p", |_, _| true)
        .expect("serializes");

    h.state_mut().close_owner("p");
    h.state_mut().show_owner("q");
    h.run();
    assert_eq!(levels(&h), 1, "q's own");
    h.state_mut()
        .arrange_beside("p again", kept)
        .expect("taken");
    h.state_mut().show_owner("p again");
    h.run();
    assert_eq!(levels(&h), 2, "both of the reopened project");
    h.state_mut().show_owner("q");
    h.run();
    assert_eq!(levels(&h), 1, "q's untouched");
}
