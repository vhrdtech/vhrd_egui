//! The shell's chrome each frame (CHR-11): the top bar, the bottom bar and the two side panels, filled from the
//! shell's options and state and from what the app put into [`Slots`](crate::Slots).

use egui::{Frame, Panel, Ui};
use ve_basics::AppMenuAction;
use ve_dash::{BarOutput, BottomBar, Item, Message};
use ve_theme::panel::{
    Count, Group, PanelBuilder, PanelForm, PanelResponse, PanelSettings, Row, SidePanel, ToolPick,
    View,
};
use ve_theme::topbar::{BadgeExtra, Brand, DocTabs, PanelToggle, TopBar, TopBarOutput};
use ve_theme::{Chrome, Tokens, Tone};

use crate::scope::Salt;
use crate::slots::{Draw, DrawTab, ListFill, PanelFill, Tab, TabsFill, ToolsFill, TopItem};
use crate::state::State;
use crate::{Body, Shell, actions};

/// Characters of the frame readout's value ("16.7 ms", "idle").
const FRAME_CHARS: usize = 7;
/// The key of the split between the left panel's upper part and its open tool, among the shell's splits.
const TOOL_SPLIT: &str = "ve_shell.left.tools";
/// The left panel's name while only tools fill it.
const TOOLS_TITLE: &str = "Tools";
/// The id salts of the chrome's panels, with the shell's scope in a scoped shell (CHR-39).
const TOP_BAR: &str = "ve_shell_top_bar";
const BOTTOM_BAR: &str = "ve_shell_bottom_bar";
const LEFT: &str = "ve_shell_side_panel";
const RIGHT: &str = "ve_shell_right_panel";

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
    (document, documents): (Option<(&str, &str, bool)>, Option<DocTabs<'_>>),
    (left, right): (Vec<TopItem<'_>>, Vec<TopItem<'_>>),
    badge: Option<BadgeExtra<'_>>,
) -> TopBarOutput {
    let height = Tokens::of_ui(ui).chrome.top_bar;
    let [has_left, has_right] = shell.options.panels();
    let id = shell.salt(TOP_BAR).id();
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
    let out = Panel::top(id)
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
                .unmarked(&[actions::THEME])
                .panel_toggles(left_toggle, right_toggle);
            if let Some(d) = options.desktop {
                bar = bar.desktop(d);
            }
            if let Some((name, path, dirty)) = document {
                bar = bar.document(name, dirty).document_path(path);
            }
            if let Some(tabs) = documents {
                bar = bar.documents(tabs);
            }
            for it in left {
                bar = bar.left(it.label, it.width, it.add);
            }
            for it in right {
                bar = bar.right(it.label, it.width, it.add);
            }
            if let Some(extra) = badge {
                bar = bar.badge_extra(extra);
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
    let id = shell.salt(BOTTOM_BAR).id();
    let frame = shell
        .options
        .frame_readout
        .then(|| match shell.frames.focused() {
            Some(other) => frame_item(&other.shown, Some(&other.title)),
            None => {
                let name = shell.frames.has_windows().then_some("the main window");
                frame_item(shell.perf.readout.shown(), name)
            }
        });
    let Shell {
        state,
        jobs,
        messages,
        ..
    } = shell;
    Panel::bottom(id)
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
/// the budget; "idle" once frames stopped. `window`: whose numbers they are, when there are several.
fn frame_item(shown: &ve_basics::perf::Shown, window: Option<&str>) -> Item {
    let budget = shown.budget.as_secs_f64() * 1000.0;
    let ms = shown.cpu.as_secs_f64() * 1000.0;
    let value = match shown.idle {
        Some(_) => "idle".to_owned(),
        None => format!("{ms:.1} ms"),
    };
    let of = window.map(|w| format!(" of {w}")).unwrap_or_default();
    let item = Item::readout("frame", "frame", value, FRAME_CHARS).hover(format!(
        "CPU time per frame{of}, the median of the last tick; the budget is {budget:.1} ms"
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
/// either, and no left one where `nav` drew it. With tools or tabs the left one has a rail ([`rail_panel`]).
/// The right one has no keys of its own (Ctrl+B is the left one's); *View → Right panel* toggles it.
#[expect(
    clippy::too_many_arguments,
    reason = "the slots of the two panels, each needed once"
)]
pub(crate) fn panels(
    shell: &mut Shell,
    ui: &mut Ui,
    left: Option<PanelFill<'_>>,
    left_tabs: Option<TabsFill<'_>>,
    tools: Option<ToolsFill<'_>>,
    right: Option<PanelFill<'_>>,
    right_list: Option<ListFill<'_>>,
    nav: bool,
) -> (
    Option<PanelResponse<()>>,
    Option<PanelResponse<()>>,
    Option<String>,
) {
    let Shell { options, state, .. } = shell;
    let scope = options.scope.as_deref();
    let upper = match (left_tabs, left, &mut options.side_panel) {
        _ if nav => Upper::None,
        (Some(tabs), _, _) => Upper::Tabs(tabs),
        (None, Some(fill), _) => Upper::Fill(fill),
        (None, None, Some(add)) => Upper::Fill(PanelFill {
            title: &options.side_panel_title,
            add: Box::new(|ui: &mut Ui| add(ui)),
        }),
        (None, None, None) => Upper::None,
    };
    let tools = tools.filter(|_| !nav);
    let left = match (upper, tools) {
        (Upper::None, None) => None,
        (Upper::Fill(fill), None) => Some(panel(
            ui,
            Salt::new(LEFT, scope),
            fill,
            &mut state.side_panel,
            true,
        )),
        (upper, tools) => {
            let title = match &upper {
                Upper::Tabs(fill) => fill.title,
                Upper::Fill(fill) => fill.title,
                Upper::None => TOOLS_TITLE,
            };
            let fill = RailFill {
                title,
                upper,
                places: &[],
                tools,
            };
            Some(rail_panel(ui, fill, state, scope).0)
        }
    };
    if let Some(fill) = right_list {
        // spirit-level: allow(egui-panel-api) ve_theme's own SidePanel, not egui's old one
        let out = SidePanel::<String>::new(Salt::new(RIGHT, scope), fill.title)
            .controlled_by(restore_control(false))
            .keys(None, None)
            .show(ui, &mut state.right_panel, fill.build);
        let clicked = out.clicked.clone();
        return (left, Some(unkeyed(out)), clicked);
    }
    let right = match (right, &mut options.right_panel) {
        (Some(fill), _) => Some(panel(
            ui,
            Salt::new(RIGHT, scope),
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
                Salt::new(RIGHT, scope),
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
        place_clicked: out.place_clicked,
        tool_pick: out.tool_pick,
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
    let Shell { options, state, .. } = shell;
    let at = place_at(state.place.as_deref(), places);
    // spirit-level: allow(egui-panel-api) ve_theme's own SidePanel, not egui's old one
    let out = SidePanel::<String>::new(Salt::new(LEFT, options.scope.as_deref()), title)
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
pub(crate) fn place_at(picked: Option<&str>, places: &[Tab]) -> Option<String> {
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

/// What fills the upper part of a left panel with a rail (CHR-37): the place's own panel or the panel's
/// content, the picked tab, or nothing.
pub(crate) enum Upper<'a> {
    None,
    Fill(PanelFill<'a>),
    Tabs(TabsFill<'a>),
}

/// A left panel with a rail: what fills it above an open tool, the places on its rail, the tools at its foot.
pub(crate) struct RailFill<'a, 'p> {
    pub title: &'a str,
    pub upper: Upper<'a>,
    pub places: &'p [Tab],
    pub tools: Option<ToolsFill<'a>>,
}

/// The left panel with a rail (`ve_theme`'s form B1). Its rail holds the places (CHR-36), a divider and the
/// tabs, and at its foot the tools (CHR-37); beside it the upper part ([`Upper`]) with the open tool in a split
/// under it, the tool alone where there is no upper part, the rail alone with neither.
///
/// The picked tab and the open tool are kept by their ids; a tab that is not there this frame shows the first,
/// a tool that is not there leaves none open. A click on a place picks it for the centre and leaves the panel
/// as it is; the place to show comes back as the second value.
pub(crate) fn rail_panel(
    ui: &mut Ui,
    fill: RailFill<'_, '_>,
    state: &mut State,
    scope: Option<&str>,
) -> (PanelResponse<()>, Option<String>) {
    let RailFill {
        title,
        upper,
        places,
        tools,
    } = fill;
    let State {
        side_panel,
        left_tab,
        place,
        tool,
        splits,
        ..
    } = state;
    let (tabs, add, title, empty): (Vec<Tab>, Option<DrawTab<'_>>, &str, bool) = match upper {
        Upper::Tabs(TabsFill { title, tabs, add }) => (tabs, Some(add), title, false),
        Upper::Fill(PanelFill { title, add }) => (
            Vec::new(),
            Some(Box::new(move |ui: &mut Ui, _: &str| add(ui))),
            title,
            false,
        ),
        Upper::None => (Vec::new(), None, title, true),
    };
    let at = left_tab
        .as_deref()
        .and_then(|id| tabs.iter().position(|t| t.id == id))
        .unwrap_or(0);
    side_panel.view = at;
    let settings = PanelSettings {
        form: PanelForm::RailAndList,
        ..PanelSettings::default()
    };
    let ids: Vec<&str> = tabs.iter().map(|t| t.id.as_str()).collect();
    let shown_place = place_at(place.as_deref(), places);
    let picked = shown_place
        .as_deref()
        .and_then(|id| places.iter().position(|p| p.id == id));
    let (tool_list, tool_add) = match tools {
        Some(ToolsFill { tools, add }) => (tools, Some(add)),
        None => (Vec::new(), None),
    };
    let open = tool
        .as_deref()
        .and_then(|id| tool_list.iter().position(|t| t.id == id));
    let tool_ids: Vec<&str> = tool_list.iter().map(|t| t.id.as_str()).collect();
    // spirit-level: allow(egui-panel-api) ve_theme's own SidePanel, not egui's old one
    let mut panel = SidePanel::<String>::new(Salt::new(LEFT, scope), title)
        .filter(false)
        .controlled_by(restore_control(true))
        .settings(settings)
        .places(places.iter().map(rail_view), picked)
        .views(tabs.iter().map(rail_view))
        .tools(tool_list.iter().map(rail_view), open)
        .empty(empty);
    if let Some(add) = tool_add {
        let split = splits.entry(TOOL_SPLIT.to_owned()).or_default();
        let tool_ids = tool_ids.clone();
        panel = panel.tool_ui(split, move |ui, i| {
            if let Some(id) = tool_ids.get(i) {
                add(ui, id);
            }
        });
    }
    let out = panel.show_view_ui(ui, side_panel, |ui, view| {
        let id = if ids.is_empty() {
            Some("")
        } else {
            ids.get(view).copied()
        };
        if let (Some(add), Some(id)) = (add, id) {
            add(ui, id);
        }
    });
    if !ids.is_empty() && side_panel.view != at {
        *left_tab = ids.get(side_panel.view).map(|id| (*id).to_owned());
        // The header and the content were laid out for the tab left.
        ui.ctx().request_discard("another tab of the side panel");
    }
    match out.tool_pick {
        Some(ToolPick::Open(i)) => {
            *tool = tool_ids.get(i).map(|id| (*id).to_owned());
            ui.ctx().request_discard("a tool panel opened");
        }
        Some(ToolPick::Close) => {
            *tool = None;
            ui.ctx().request_discard("a tool panel closed");
        }
        None => {}
    }
    let shown_place = match out.place_clicked.and_then(|i| places.get(i)) {
        Some(p) => {
            *place = Some(p.id.clone());
            // The rail was drawn with the place left still lit, the panel with its own panel.
            ui.ctx().request_discard("another place picked");
            Some(p.id.clone())
        }
        None => shown_place,
    };
    (unkeyed(out), shown_place)
}

/// A tab or a place as an icon on the rail.
fn rail_view(t: &Tab) -> View {
    let mut view = View::new(t.icon.clone(), t.name.clone()).unread(t.count);
    if let Some(text) = &t.summary {
        view = view.summary(text.clone());
    }
    if let Some(why) = &t.off {
        view = view.off(why.clone());
    }
    if let Some(tone) = t.light {
        view = view.light(tone);
    }
    if t.off_rail {
        view = view.off_rail();
    }
    view
}

fn panel(
    ui: &mut Ui,
    id: Salt<'_>,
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
