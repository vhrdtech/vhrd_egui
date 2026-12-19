use super::*;

const RECENT_ID: &str = "file.recent";

fn recent(entries: Vec<DynamicEntry>) -> DynamicMenu {
    DynamicMenu::new(RECENT_ID, "File/Projects")
        .order(15)
        .entries(entries)
}

fn names(menu: &MenuNode) -> Vec<String> {
    menu.items
        .iter()
        .map(|i| match i {
            MenuItem::Action(id) => (*id).to_owned(),
            MenuItem::Dynamic(id) => format!("dyn:{id}"),
            MenuItem::Menu(m) => format!("menu:{}", m.name),
        })
        .collect()
}

#[test]
fn a_dynamic_menu_sits_as_a_submenu_by_its_order() {
    let mut actions = app();
    actions.set_dynamic(recent(Vec::new()));
    let tree = actions.menu_tree();
    let file = tree.iter().find(|m| m.name == "File").unwrap();
    let list = names(file);
    let at = list.iter().position(|n| n == "menu:Projects").unwrap();
    let open = list.iter().position(|n| n == "file.open").unwrap();
    let save = list.iter().position(|n| n == "file.save").unwrap();
    assert!(open < at && at < save, "order 10 < 15 < 20: {list:?}");
    let MenuItem::Menu(recent) = &file.items[at] else {
        panic!("a submenu");
    };
    assert!(names(recent).contains(&format!("dyn:{RECENT_ID}")));
}

#[test]
fn a_pick_fires_the_entry_s_key() {
    let mut actions = app();
    actions.set_dynamic(recent(vec![
        DynamicEntry::new("b", "Bravo"),
        DynamicEntry::new("a", "Alpha"),
    ]));
    actions.trigger_entry(RECENT_ID, "a", Source::Menu).unwrap();
    let mut want = Fired::new(RECENT_ID, Source::Menu);
    want.key = Some("a".to_owned());
    assert_eq!(actions.take_fired(), [want]);
    let keys: Vec<_> = actions
        .dynamic(RECENT_ID)
        .unwrap()
        .entry_list()
        .iter()
        .map(DynamicEntry::key)
        .collect();
    assert_eq!(keys, ["b", "a"], "kept in the order given");
}

#[test]
fn a_disabled_or_unknown_entry_is_refused() {
    let mut actions = app();
    actions.set_dynamic(recent(vec![
        DynamicEntry::new("gone", "Gone").disabled_because("The file moved"),
    ]));
    let err = actions
        .trigger_entry(RECENT_ID, "gone", Source::Menu)
        .unwrap_err();
    assert!(matches!(
        &err,
        Refused::Disabled { id, reason, .. } if *id == RECENT_ID && reason == "The file moved"
    ));
    assert!(matches!(
        actions.trigger_entry(RECENT_ID, "nope", Source::Menu),
        Err(Refused::Unknown(_))
    ));
    assert!(matches!(
        actions.trigger_entry("no.menu", "a", Source::Menu),
        Err(Refused::Unknown(_))
    ));
    assert_eq!(actions.take_fired(), []);
}

#[test]
fn setting_again_replaces_and_clearing_removes() {
    let mut actions = app();
    actions.set_dynamic(recent(vec![DynamicEntry::new("a", "Alpha")]));
    actions.set_dynamic(recent(vec![DynamicEntry::new("b", "Bravo")]));
    assert_eq!(actions.dynamic(RECENT_ID).unwrap().entry_list().len(), 1);
    assert_eq!(
        actions.dynamic(RECENT_ID).unwrap().entry_list()[0].key(),
        "b"
    );
    actions.clear_dynamic(RECENT_ID);
    let tree = actions.menu_tree();
    let file = tree.iter().find(|m| m.name == "File").unwrap();
    assert!(!names(file).contains(&"menu:Projects".to_owned()));
}

#[test]
fn the_list_is_capped() {
    let many = (0..DYNAMIC_ENTRIES_MAX + 10).map(|i| DynamicEntry::new(i.to_string(), "x"));
    let menu = recent(Vec::new()).entries(many);
    assert_eq!(menu.entry_list().len(), DYNAMIC_ENTRIES_MAX);
}

#[test]
fn dynamic_entries_stay_out_of_the_action_lookup() {
    let mut actions = app();
    let before = actions.ids();
    actions.set_dynamic(recent(vec![DynamicEntry::new("a", "Alpha")]));
    assert_eq!(actions.ids(), before);
    assert!(actions.find("alpha", 10).is_empty());
}
