//! The shell's chrome each frame (CHR-11): the top bar, the bottom bar and the two side panels, filled from the
//! shell's options and state and from what the app put into [`Slots`](crate::Slots).

use egui::{Frame, Panel, Ui};
use ve_basics::AppMenuAction;
use ve_dash::{BarOutput, BottomBar, Item, Message};
use ve_theme::icons;
use ve_theme::panel::{
    Count, Group, PanelBuilder, PanelForm, PanelResponse, PanelSettings, Row, SidePanel, View,
};
use ve_theme::topbar::{Brand, PanelToggle, TopBar, TopBarOutput};
use ve_theme::{Chrome, Tokens, Tone};

use crate::slots::{Draw, ListFill, PanelFill, Tab, TabsFill, TopItem};
use crate::state::State;
use crate::{Body, Shell, actions};

/// The id of the tab made for a navigation list in a left panel of tabs that marks none ([`Tab::places`]).
pub(crate) const PLACES_TAB: &str = "ve_shell.places";

/// Characters of the frame readout's value ("16.7 ms", "idle").
const FRAME_CHARS: usize = 7;

/// The density (S3) and the status lights (S29) of the state in both themes' tokens; applied again only when
/// they differ (a desktop theme reload rebuilds the tokens).
pub(crate) fn apply_look(ctx: &egui::Context, state: &State) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let t = Tokens::of(ctx, theme);
        let want = Chrome::for_density(state.density);
        if t.chrome.top_bar == want.top_bar && t.chrome.lights == state.lights {
            continue;
        }
        let mut t = (*t).clone();
        let keep = t.chrome;
        t.chrome = Chrome {
            lights: state.lights,
            flash_secs: keep.flash_secs,
            flash: keep.flash,
            side_panel_max_share: keep.side_panel_max_share,
            ..want
        };
        t.apply(ctx, theme);
    }
}

/// The top bar: brand, menus from the action registry, the app's slot items, badge, global actions, window
/// controls. A confirmed storage reset from the app menu runs here; refused actions are said on the bottom bar.
pub(crate) fn top_bar(
    shell: &mut Shell,
    ui: &mut Ui,
    body: &mut dyn Body,
    document: Option<(&str, &str, bool)>,
    left: Vec<TopItem<'_>>,
    right: Vec<TopItem<'_>>,
) -> TopBarOutput {
    let height = Tokens::of_ui(ui).chrome.top_bar;
    let [has_left, has_right] = shell.options.panels();
    let Shell {
        options,
        state,
        actions,
        ..
    } = shell;
    let crate::state::State {
        top_bar,
        side_panel,
        right_panel,
        ..
    } = state;
    let brand = Brand::new(&options.app_name, &options.build_info)
        .description(&options.description)
        .resets(&options.resets)
        .logo(options.logo.clone());
    let out = Panel::top("ve_shell_top_bar")
        .exact_size(height)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::NONE)
        .show(ui, |ui| {
            let left_toggle =
                has_left.then(|| PanelToggle::new(actions::LEFT_PANEL, "Left", side_panel));
            let right_toggle =
                has_right.then(|| PanelToggle::new(actions::RIGHT_PANEL, "Right", right_panel));
            let mut bar = TopBar::new(&brand, top_bar)
                .menus(actions)
                .globals(actions::GLOBALS)
                .panel_toggles(left_toggle, right_toggle);
            if let Some(d) = options.desktop {
                bar = bar.desktop(d);
            }
            if let Some((name, path, dirty)) = document {
                bar = bar.document(name, dirty).document_path(path);
            }
            for it in left {
                bar = bar.left(it.label, it.width, it.add);
            }
            for it in right {
                bar = bar.right(it.label, it.width, it.add);
            }
            bar.show(ui)
        })
        .inner;
    for p in &out.problems {
        log::debug!("ve_shell: top bar: {p:?}");
    }
    for refused in &out.refused {
        shell
            .messages
            .push(Message::new(Tone::Neutral, refused.to_string()));
    }
    if out.app_menu == Some(AppMenuAction::ResetStorage) {
        shell.reset_storage(ui.ctx(), body);
    }
    out
}

/// The bottom bar: the app's items, the messages and jobs, the frame readout.
pub(crate) fn bottom_bar(
    shell: &mut Shell,
    ui: &mut Ui,
    left: Vec<Item>,
    right: Vec<Item>,
    contents: Vec<(String, Draw<'_>)>,
) -> BarOutput {
    let height = Tokens::of_ui(ui).chrome.bottom_bar;
    let frame = shell
        .options
        .frame_readout
        .then(|| frame_item(shell.perf.readout.shown()));
    let Shell {
        state,
        jobs,
        messages,
        ..
    } = shell;
    Panel::bottom("ve_shell_bottom_bar")
        .exact_size(height)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::NONE)
        .show(ui, |ui| {
            let mut bar = BottomBar::new(&mut state.bottom_bar, jobs, messages);
            for it in left {
                bar = bar.left(it);
            }
            for it in right {
                bar = bar.right(it);
            }
            if let Some(f) = frame {
                bar = bar.right(f);
            }
            for (id, add) in contents {
                bar = bar.content(id, add);
            }
            bar.show(ui)
        })
        .inner
}

/// The frame time: the median CPU time per frame of the last tick, `warn` past the budget, `crit` past twice
/// the budget; "idle" once frames stopped.
fn frame_item(shown: &ve_basics::perf::Shown) -> Item {
    let budget = shown.budget.as_secs_f64() * 1000.0;
    let ms = shown.cpu.as_secs_f64() * 1000.0;
    let value = match shown.idle {
        Some(_) => "idle".to_owned(),
        None => format!("{ms:.1} ms"),
    };
    let item = Item::readout("frame", "frame", value, FRAME_CHARS).hover(format!(
        "CPU time per frame, the median of the last tick; the budget is {budget:.1} ms"
    ));
    if shown.idle.is_some() || budget <= 0.0 || ms <= budget {
        item
    } else if ms <= 2.0 * budget {
        item.tone(Tone::Warn)
    } else {
        item.tone(Tone::Crit)
    }
}

/// The left and the right side panel: the app's content this frame, else the options' closure; none without
/// either, and no left one where `nav` drew it. The right one has no keys of its own (Ctrl+B is the left
/// one's); *View → Right panel* toggles it.
pub(crate) fn panels(
    shell: &mut Shell,
    ui: &mut Ui,
    left: Option<PanelFill<'_>>,
    left_tabs: Option<TabsFill<'_>>,
    right: Option<PanelFill<'_>>,
    right_list: Option<ListFill<'_>>,
    nav: bool,
) -> (
    Option<PanelResponse<()>>,
    Option<PanelResponse<()>>,
    Option<String>,
) {
    let Shell { options, state, .. } = shell;
    let tabbed = left_tabs.is_some() || nav;
    let tabs = left_tabs
        .filter(|fill| !nav && !fill.tabs.is_empty())
        .map(|fill| tabs_panel(ui, fill, state, None).0);
    let left = left.filter(|_| !tabbed);
    let left = match (left, &mut options.side_panel) {
        (Some(fill), _) => Some(panel(
            ui,
            "ve_shell_side_panel",
            fill,
            &mut state.side_panel,
            true,
        )),
        (None, Some(add)) if !tabbed => {
            let fill = PanelFill {
                title: &options.side_panel_title,
                add: Box::new(|ui: &mut Ui| add(ui)),
            };
            Some(panel(
                ui,
                "ve_shell_side_panel",
                fill,
                &mut state.side_panel,
                true,
            ))
        }
        (None, _) => None,
    };
    let left = tabs.or(left);
    if let Some(fill) = right_list {
        // spirit-level: allow(egui-panel-api) ve_theme's own SidePanel, not egui's old one
        let out = SidePanel::<String>::new("ve_shell_right_panel", fill.title)
            .controlled_by(restore_control(false))
            .keys(None, None)
            .show(ui, &mut state.right_panel, fill.build);
        let clicked = out.clicked.clone();
        return (left, Some(unkeyed(out)), clicked);
    }
    let right = match (right, &mut options.right_panel) {
        (Some(fill), _) => Some(panel(
            ui,
            "ve_shell_right_panel",
            fill,
            &mut state.right_panel,
            false,
        )),
        (None, Some(add)) => {
            let fill = PanelFill {
                title: &options.right_panel_title,
                add: Box::new(|ui: &mut Ui| add(ui)),
            };
            Some(panel(
                ui,
                "ve_shell_right_panel",
                fill,
                &mut state.right_panel,
                false,
            ))
        }
        (None, None) => None,
    };
    (left, right, None)
}

/// A panel's response without the key of its rows.
fn unkeyed(out: PanelResponse<String>) -> PanelResponse<()> {
    PanelResponse {
        clicked: out.clicked.map(|_| ()),
        double_clicked: out.double_clicked.map(|_| ()),
        hovered: out.hovered.map(|_| ()),
        rail_clicked: out.rail_clicked,
        shown: out.shown,
        floating: out.floating,
        rect: out.rect,
    }
}

/// The app's places as the left panel (CHR-18): a navigation list of their icons and names, without a filter
/// or a footer; collapsed, a rail of the icons. Returns the panel's response and the id of the place to show,
/// kept in `picked`: the one picked now or before, else the first.
pub(crate) fn nav_panel(
    shell: &mut Shell,
    ui: &mut Ui,
    title: &str,
    places: &[Tab],
) -> (PanelResponse<()>, Option<String>) {
    let state = &mut shell.state;
    let at = place_at(state.place.as_deref(), places);
    // spirit-level: allow(egui-panel-api) ve_theme's own SidePanel, not egui's old one
    let out = SidePanel::<String>::new("ve_shell_side_panel", title)
        .nav(true)
        .filter(false)
        .controlled_by(restore_control(true))
        .show(ui, &mut state.side_panel, |b| {
            place_rows(b, places, at.as_deref())
        });
    let picked = picked_place(ui, &out, &mut state.place, at);
    (unkeyed(out), picked)
}

/// The place to show: the one picked before while it is there, else the first.
fn place_at(picked: Option<&str>, places: &[Tab]) -> Option<String> {
    picked
        .filter(|id| places.iter().any(|p| p.id == *id))
        .or_else(|| places.first().map(|p| p.id.as_str()))
        .map(str::to_owned)
}

/// The place picked in the list this frame, kept; else the one shown.
fn picked_place(
    ui: &Ui,
    out: &PanelResponse<String>,
    place: &mut Option<String>,
    at: Option<String>,
) -> Option<String> {
    match &out.clicked {
        Some(id) => {
            *place = Some(id.clone());
            // The list was drawn with the place left still lit.
            ui.ctx().request_repaint();
            Some(id.clone())
        }
        None => at,
    }
}

/// The places as rows: runs of places with the same caption make a group; places without one are rows of
/// their own.
fn place_rows(b: &mut PanelBuilder<String>, places: &[Tab], at: Option<&str>) {
    let row = |p: &Tab| {
        let mut row = Row::new(p.id.clone(), p.name.clone())
            .icon(p.icon.clone())
            .selected(at == Some(p.id.as_str()));
        if let Some(text) = &p.summary {
            row = row.tooltip(text.clone());
        }
        if p.count > 0 {
            row = row.count(Count::Unread(p.count));
        }
        if let Some(tone) = p.light {
            row = row.light(tone);
        }
        row
    };
    for run in places.chunk_by(|a, b| a.group == b.group) {
        match run.first().and_then(|p| p.group.as_ref()) {
            Some(caption) => b.group(Group::new(caption.clone()), |g| {
                for p in run {
                    g.row(row(p));
                }
            }),
            None => {
                for p in run {
                    b.row(row(p));
                }
            }
        }
    }
}

/// The places of a navigation list inside a left panel of tabs: the tab that holds them.
pub(crate) struct PlacesTab<'p> {
    pub places: &'p [Tab],
    /// Named after the navigation list, for a panel whose tabs mark none ([`Tab::places`]).
    pub title: &'p str,
}

/// The left panel as tabs (`ve_theme`'s form B1): their rail, and the picked one's content. The picked tab is
/// kept by its id; one that is not there this frame shows the first, and is picked again once it is back.
/// With `places`, the tab marked [`Tab::places`] (else a first one named after the list) holds the
/// navigation list; the place to show comes back as the second value.
pub(crate) fn tabs_panel(
    ui: &mut Ui,
    fill: TabsFill<'_>,
    state: &mut State,
    places: Option<PlacesTab<'_>>,
) -> (PanelResponse<()>, Option<String>) {
    let TabsFill {
        title,
        mut tabs,
        add,
    } = fill;
    if let Some(p) = &places
        && !tabs.iter().any(|t| t.places)
    {
        tabs.insert(0, Tab::new(PLACES_TAB, icons::ph::LIST, p.title).places());
    }
    let at = state
        .left_tab
        .as_deref()
        .and_then(|id| tabs.iter().position(|t| t.id == id))
        .unwrap_or(0);
    state.side_panel.view = at;
    let views = tabs.iter().map(|t| {
        let mut view = View::new(t.icon.clone(), t.name.clone()).unread(t.count);
        if let Some(text) = &t.summary {
            view = view.summary(text.clone());
        }
        if let Some(why) = &t.off {
            view = view.off(why.clone());
        }
        if t.places && places.is_some() {
            view = view.list();
        }
        view
    });
    let settings = PanelSettings {
        form: PanelForm::RailAndList,
        ..PanelSettings::default()
    };
    let ids: Vec<&str> = tabs.iter().map(|t| t.id.as_str()).collect();
    let place = places
        .as_ref()
        .and_then(|p| place_at(state.place.as_deref(), p.places));
    // spirit-level: allow(egui-panel-api) ve_theme's own SidePanel, not egui's old one
    let out = SidePanel::<String>::new("ve_shell_side_panel", title)
        .nav(places.is_some())
        .filter(false)
        .controlled_by(restore_control(true))
        .settings(settings)
        .views(views)
        .show_views(
            ui,
            &mut state.side_panel,
            |b| {
                if let Some(p) = &places {
                    place_rows(b, p.places, place.as_deref());
                }
            },
            |ui, view| {
                if let Some(id) = ids.get(view) {
                    add(ui, id);
                }
            },
        );
    if state.side_panel.view != at {
        state.left_tab = ids.get(state.side_panel.view).map(|id| (*id).to_owned());
        // The header and the content were laid out for the tab left.
        ui.ctx().request_discard("another tab of the side panel");
    }
    let place = picked_place(ui, &out, &mut state.place, place);
    (unkeyed(out), place)
}

fn panel(
    ui: &mut Ui,
    id: &str,
    fill: PanelFill<'_>,
    state: &mut ve_theme::panel::SidePanelState,
    keys: bool,
) -> PanelResponse<()> {
    // spirit-level: allow(egui-panel-api) ve_theme's own SidePanel, not egui's old one
    let mut p = SidePanel::<()>::new(id, fill.title).controlled_by(restore_control(keys));
    if !keys {
        p = p.keys(None, None);
    }
    p.show_ui(ui, state, fill.add)
}

/// What controls a panel's state: its toggle in the top bar, at the bar's end on the panel's side.
fn restore_control(left: bool) -> &'static str {
    if left {
        "the panel button at the top bar's left end"
    } else {
        "the panel button at the top bar's right end"
    }
}
