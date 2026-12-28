//! What the palette lists for a query: the matching commands and the app's items, in groups, best first in each.

use ve_basics::actions::{Actions, match_query};

use super::{COMMANDS, COMMANDS_PREFIX, Group, RESULTS_MAX};
use crate::icons::Icon;

/// What a row runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// The action with this id.
    Action(&'static str),
    /// The item at this index of the app group at this index.
    Item(usize, usize),
}

/// One row of the list.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) target: Target,
    pub(crate) title: String,
    /// Indices of the title's chars the query matched.
    pub(crate) hits: Vec<usize>,
    /// Where it lives: the action's menu (`View › Panels`), the item's detail.
    pub(crate) detail: String,
    pub(crate) icon: Option<Icon>,
    /// Key chips, each a key of the first chord.
    pub(crate) keys: Vec<String>,
    /// Why it cannot run now.
    pub(crate) disabled: Option<String>,
    /// The tooltip.
    pub(crate) help: String,
}

/// A group's heading and its rows.
#[derive(Clone, Debug)]
pub(crate) struct Section {
    pub(crate) title: String,
    pub(crate) rows: Vec<Row>,
}

/// The query with a group's prefix taken off: the prefix's group index (`None`: every group; `Some(None)`: the
/// commands) and the rest of the query.
pub(crate) fn split_prefix<'q>(
    query: &'q str,
    has_actions: bool,
    groups: &[Group<'_>],
) -> (Option<Option<usize>>, &'q str) {
    let Some(first) = query.chars().next() else {
        return (None, query);
    };
    let rest = query[first.len_utf8()..].trim_start();
    if has_actions && first == COMMANDS_PREFIX {
        return (Some(None), rest);
    }
    match groups.iter().position(|g| g.prefix == Some(first)) {
        Some(at) => (Some(Some(at)), rest),
        None => (None, query),
    }
}

/// The sections for `query`: commands first, then the app's groups in their order; empty groups left out.
pub(crate) fn sections(
    ctx: &egui::Context,
    actions: Option<&Actions>,
    groups: &[Group<'_>],
    query: &str,
) -> Vec<Section> {
    let (only, query) = split_prefix(query, actions.is_some(), groups);
    let mut out = Vec::new();
    if let Some(actions) = actions
        && only.is_none_or(|g| g.is_none())
    {
        let rows: Vec<Row> = actions
            .find(query, RESULTS_MAX)
            .into_iter()
            .filter_map(|f| {
                let s = actions.get(f.id)?;
                let a = s.action;
                Some(Row {
                    target: Target::Action(f.id),
                    title: a.title().to_owned(),
                    hits: f.title_hits,
                    detail: a.menu_group().replace('/', " › "),
                    icon: a.icon_name().and_then(Icon::named),
                    keys: s
                        .keys
                        .first()
                        .map(|&k| crate::topbar::chord_keys(ctx, k))
                        .unwrap_or_default(),
                    disabled: s.enabled.err().map(str::to_owned),
                    help: a.help_text().to_owned(),
                })
            })
            .collect();
        if !rows.is_empty() {
            out.push(Section {
                title: COMMANDS.to_owned(),
                rows,
            });
        }
    }
    for (gi, g) in groups.iter().enumerate() {
        if only.is_some_and(|o| o != Some(gi)) {
            continue;
        }
        let mut found: Vec<(i32, usize, Vec<usize>)> = g
            .items
            .iter()
            .enumerate()
            .filter_map(|(ii, item)| {
                // a blank query lists every item, unmarked
                let (score, hits) = if query.trim().is_empty() {
                    (0, Vec::new())
                } else {
                    match_item(item.title, item.also, query)?
                };
                Some((score, ii, hits))
            })
            .collect();
        // Stable: equal scores keep the app's order.
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        found.truncate(RESULTS_MAX);
        let rows: Vec<Row> = found
            .into_iter()
            .map(|(_, ii, hits)| {
                let item = &g.items[ii];
                Row {
                    target: Target::Item(gi, ii),
                    title: item.title.to_owned(),
                    hits,
                    detail: item.detail.to_owned(),
                    icon: item.icon,
                    keys: item.keys.iter().map(|&k| k.to_owned()).collect(),
                    disabled: item.disabled.map(str::to_owned),
                    help: item.help.to_owned(),
                }
            })
            .collect();
        if !rows.is_empty() {
            out.push(Section {
                title: g.title.to_owned(),
                rows,
            });
        }
    }
    out
}

/// How `query` matches an item: in its title, else each word in the title or, as a whole, in `also`. A match that needs
/// `also` comes after every match of the title alone. The indices are of the title's chars.
fn match_item(title: &str, also: &str, query: &str) -> Option<(i32, Vec<usize>)> {
    if let Some(found) = match_query(title, query) {
        return Some(found);
    }
    if also.is_empty() {
        return None;
    }
    let also = also.to_lowercase();
    let mut hits = Vec::new();
    for word in query.split_whitespace() {
        if !also.contains(&word.to_lowercase()) {
            hits.extend(match_query(title, word)?.1);
        }
    }
    hits.sort_unstable();
    hits.dedup();
    Some((i32::MIN, hits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_palette::Item;
    use ve_basics::actions::Action;

    fn actions() -> Actions {
        Actions::from_list([
            Action::new("track.spectrogram", "Show spectrogram")
                .group("Track")
                .keys(&["Ctrl+Alt+S"]),
            Action::new("run.levels", "Rebuild spectrogram levels").group("Run"),
            Action::new("app.spectrum_settings", "Spectrogram settings…").group("Settings"),
            Action::new("file.save", "Save").group("File"),
        ])
    }

    fn groups() -> Vec<Group<'static>> {
        vec![
            Group::new("Tracks", '#')
                .item(Item::new("t1", "phase current").detail("dev0 · motor"))
                .item(Item::new("t2", "rf · spectrum").detail("sdr0")),
            Group::new("Pages", '@').item(Item::new("p1", "Spectra overview").detail("gallery")),
        ]
    }

    fn titles(s: &[Section]) -> Vec<(String, Vec<String>)> {
        s.iter()
            .map(|s| {
                (
                    s.title.clone(),
                    s.rows.iter().map(|r| r.title.clone()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn commands_come_first_then_the_groups_best_first() {
        let ctx = egui::Context::default();
        let s = sections(&ctx, Some(&actions()), &groups(), "spec");
        assert_eq!(
            titles(&s),
            [
                (
                    "Commands".to_owned(),
                    vec![
                        "Spectrogram settings…".to_owned(),
                        "Rebuild spectrogram levels".to_owned(),
                        "Show spectrogram".to_owned()
                    ]
                ),
                ("Tracks".to_owned(), vec!["rf · spectrum".to_owned()]),
                ("Pages".to_owned(), vec!["Spectra overview".to_owned()]),
            ]
        );
        // A word start beats a run inside a word; equal scores sort by title.
        assert_eq!(s[0].rows[0].hits, [0, 1, 2, 3]);
        let show = &s[0].rows[2];
        assert_eq!(show.hits, [5, 6, 7, 8]);
        assert_eq!(show.detail, "Track");
        assert_eq!(show.keys, ["Ctrl", "Alt", "S"]);
    }

    #[test]
    fn a_prefix_narrows_to_its_group() {
        let ctx = egui::Context::default();
        let a = actions();
        let g = groups();
        let s = sections(&ctx, Some(&a), &g, "# spec");
        assert_eq!(
            titles(&s),
            [("Tracks".to_owned(), vec!["rf · spectrum".to_owned()])]
        );
        let s = sections(&ctx, Some(&a), &g, ">save");
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].title, "Commands");
        assert_eq!(s[0].rows[0].title, "Save");
        // Every item of the group with only the prefix typed.
        let s = sections(&ctx, Some(&a), &g, "#");
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].rows.len(), 2);
        // A prefix nobody claims is part of the query.
        assert!(sections(&ctx, None, &g, ">").is_empty());
    }

    #[test]
    fn an_empty_query_lists_everything_in_order() {
        let ctx = egui::Context::default();
        let s = sections(&ctx, None, &groups(), "");
        assert_eq!(
            titles(&s),
            [
                (
                    "Tracks".to_owned(),
                    vec!["phase current".to_owned(), "rf · spectrum".to_owned()]
                ),
                ("Pages".to_owned(), vec!["Spectra overview".to_owned()]),
            ]
        );
    }

    #[test]
    fn an_item_is_found_by_a_part_of_what_also_finds_it_after_the_titles() {
        let ctx = egui::Context::default();
        let g = [Group::new("Runs", '#')
            .item(Item::new("a", "Night run").also("2026-12-24 bench-0c56751e"))
            .item(
                Item::new("b", "Morning run")
                    .also("2026-12-25 bench-D0784fe1")
                    .detail("lab"),
            )
            .item(Item::new("c", "Plan 2026-12-24"))];
        let found = |query: &str| -> Vec<String> {
            let s = sections(&ctx, None, &g, query);
            s.iter()
                .flat_map(|s| &s.rows)
                .map(|r| r.title.clone())
                .collect()
        };
        assert_eq!(found("0c56751e"), ["Night run"]);
        assert_eq!(found("d0784FE1"), ["Morning run"], "case does not matter");
        assert_eq!(found("2026-12-24"), ["Plan 2026-12-24", "Night run"]);
        assert_eq!(found("run 12-25"), ["Morning run"], "one word in each");
        assert!(found("bnch").is_empty(), "no scattered letters in it");
        assert!(found("lab").is_empty(), "the detail alone finds nothing");
        let s = sections(&ctx, None, &g, "night 0c56");
        assert_eq!(
            s[0].rows[0].hits,
            [0, 1, 2, 3, 4],
            "only the title is marked"
        );
    }

    #[test]
    fn results_are_bounded_per_group() {
        let ctx = egui::Context::default();
        let titles: Vec<String> = (0..RESULTS_MAX + 50).map(|i| format!("item {i}")).collect();
        let mut g = Group::new("Many", '#');
        for t in &titles {
            g = g.item(Item::new(t, t));
        }
        let s = sections(&ctx, None, &[g], "item");
        assert_eq!(s[0].rows.len(), RESULTS_MAX);
    }
}
