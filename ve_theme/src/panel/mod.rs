//! The side panel and its rail (CHR-6): the chrome every app's tree, device list or inspector sits in.
//!
//! One model, two widths: a list of groups with rows ([`Group`], [`Row`]) that collapses to its own rail of
//! the groups' icons, their lights and unread counts.
//!
//! - **Header:** the title, the app's own actions, the ⋯ menu (dock left, dock right, float, collapse to
//!   rail, hide, reset width) and the collapse button.
//! - **Filter:** `/` focuses it; matched letters get a `warning.soft` mark, groups keep their heads with
//!   "0 of 2", rows that do not match fold into "Not matching N" (nothing vanishes), the footer says how many
//!   match.
//! - **Rows:** icon, label (cut with an ellipsis, whole in the tooltip), then right-aligned a mono value, a
//!   status light ([`LightStyle`](crate::LightStyle), S29) and a count (an unread count is a pill). Hover, selected (fill
//!   and a 2 px `focus` bar), keyboard focus (the 1 px inset ring), disabled (muted, the tooltip says why).
//!   ← and → fold and open, ↑ and ↓ move, Enter picks.
//! - **Resize:** the inner edge (a floating panel's right edge); on hover a 3 px `focus` line and a grip, the
//!   width read out on the footer while dragging, double click resets, Ctrl+Alt+← / → step by 16 (← → alone
//!   on the focused handle), docked under the minimum it snaps to the rail.
//! - **Place** ([`SidePanelState`], S7): docked left or right, floating (a window with a drag head that docks
//!   again when dropped on an edge), collapsed to its rail (Ctrl+B), hidden behind a vertical tab on its edge
//!   (Ctrl+Shift+B; shown again, it comes back open or on its rail as it was). With the keyboard focus inside,
//!   the focus follows the panel: to the rail's open button, the edge tab, or the filter.
//! - **Forms** ([`PanelForm`], S6): the list that collapses to its rail (B2, the pick), a rail of panel views
//!   beside the list (B1), the rail only with hover cards (B3).
//! - **Link** ([`RevealLink`]): a click on a row reveals it in the view beside the panel; a selection in the
//!   view reveals it in the tree; hover lights both; [`Follow`] (S28) keeps one in step with the other.
//!
//! Every size and colour comes from the [`Tokens`] of the `Ui`'s theme (`Tokens::chrome` for the density).
//! Fills, bars and the focus ring are whole-pixel rectangles, never stroked hairlines.
//!
//! ```ignore
//! let r = SidePanel::new("tracks", "Tracks").noun("tracks").link(&mut link)
//!     .show(ui, &mut state.tracks, |list| {
//!         list.group(Group::new("dev0 · bench rig"), |g| {
//!             g.row(Row::new(Key::Can0, "can0").icon("∿").value("0x123").light(Tone::Good).selected(sel));
//!         });
//!     });
//! if let Some(k) = r.clicked { selection = k; }
//! ```

mod demo;
pub(crate) mod glide;
mod list;
mod model;
pub(crate) mod paint;
pub(crate) mod parts;
mod rail;
mod reveal;
mod state;
mod tool;

use std::sync::Arc;

use egui::{Frame, Id, Key, KeyboardShortcut, Modifiers, Rect, Ui, UiBuilder, pos2};

pub use demo::{PanelGallery, row_states, set_density};
pub use list::ROWS_MAX;
pub use model::{Count, GROUPS_MAX, Group, Icon, IconPainter, PanelBuilder, Row, RowKey};
pub use reveal::RevealLink;
pub use state::{FOLDS_MAX, Follow, PanelForm, PanelSettings, Shown, Side, SidePanelState};

use ve_basics::actions::{Chord, Platform, is_grabbed};

use crate::split::SplitState;
use crate::{Tip, Tokens, Tone};
use paint::key_text;
use rail::RailItem;

/// A panel view on the views rail (form B1): an icon and a name.
#[derive(Clone, Debug)]
pub struct View {
    icon: Icon,
    name: String,
    summary: Option<String>,
    unread: u32,
    /// Why it is off ([`Self::off`]).
    off: Option<String>,
    /// Its content is the panel's rows, not free content ([`Self::list`]).
    list: bool,
    /// Its status light on the rail ([`Self::light`]).
    light: Option<Tone>,
    /// A tool the host opens by a control of its own, without a toggle on the rail ([`Self::off_rail`]).
    off_rail: bool,
}

impl View {
    /// A view named `name` with `icon`.
    pub fn new(icon: impl Into<Icon>, name: impl Into<String>) -> Self {
        Self {
            icon: icon.into(),
            name: name.into(),
            summary: None,
            unread: 0,
            off: None,
            list: false,
            light: None,
            off_rail: false,
        }
    }

    /// A status light in its rail icon's top corner, in the panel's light style; an unread count wins.
    pub fn light(mut self, tone: Tone) -> Self {
        self.light = Some(tone);
        self
    }

    /// As a tool ([`SidePanel::tools`]): it has no toggle at the rail's foot, since the host opens and closes it
    /// by a control of its own. The rail stays, also with no other tool on it.
    pub fn off_rail(mut self) -> Self {
        self.off_rail = true;
        self
    }

    /// In a panel of views with free content ([`SidePanel::show_views`]): this view holds the panel's rows
    /// instead, with the filter (where [`SidePanel::filter`] is on), the list's keys and the row picks of
    /// [`PanelResponse::clicked`].
    pub fn list(mut self) -> Self {
        self.list = true;
        self
    }

    /// A line under the name on its rail icon's hover card: what the view holds.
    pub fn summary(mut self, text: impl Into<String>) -> Self {
        self.summary = Some(text.into());
        self
    }

    /// An unread count on its rail icon.
    pub fn unread(mut self, n: u32) -> Self {
        self.unread = n;
        self
    }

    /// Off for the reason `why`: its rail icon is drawn in `colors.off` and its hover card says why. A click still
    /// opens it, so its content can say what would turn it on.
    pub fn off(mut self, why: impl Into<String>) -> Self {
        self.off = Some(why.into());
        self
    }

    fn rail_item(&self, active: bool) -> RailItem<'_> {
        RailItem {
            icon: Some(&self.icon),
            name: &self.name,
            summary: self.summary.as_deref(),
            key: None,
            light: self.light,
            unread: self.unread,
            active,
            pressed: false,
            off: self.off.as_deref(),
        }
    }
}

/// What a click on a tool panel's toggle asks of the host ([`SidePanel::tools`]), which keeps the open tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolPick {
    /// Open the tool at this index in the lower split; another one open closes.
    Open(usize),
    /// Close the open tool.
    Close,
}

/// What the person did in the panel this frame.
#[derive(Clone, Debug)]
pub struct PanelResponse<K> {
    /// A row picked (click, or Enter on a focused row).
    pub clicked: Option<K>,
    /// A row double-clicked.
    pub double_clicked: Option<K>,
    /// The row under the pointer.
    pub hovered: Option<K>,
    /// A rail item clicked in form B3 (the group's index); the other forms open the panel at the group.
    pub rail_clicked: Option<usize>,
    /// A place clicked on the views rail ([`SidePanel::places`]): its index.
    pub place_clicked: Option<usize>,
    /// A tool panel's toggle pressed ([`SidePanel::tools`]): on the rail's foot, or the open tool's hide
    /// button.
    pub tool_pick: Option<ToolPick>,
    /// How much of the panel shows after this frame.
    pub shown: Shown,
    /// Whether it floats.
    pub floating: bool,
    /// The panel's rectangle, the edge tab's while hidden ([`Rect::NOTHING`] without one).
    pub rect: Rect,
}

impl<K> PanelResponse<K> {
    fn new(state: &SidePanelState) -> Self {
        Self {
            clicked: None,
            double_clicked: None,
            hovered: None,
            rail_clicked: None,
            place_clicked: None,
            tool_pick: None,
            shown: state.shown,
            floating: state.floating,
            rect: Rect::NOTHING,
        }
    }
}

type Actions<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;
/// Free content of a panel, given the view picked on its views rail.
type Content<'a> = Box<dyn FnOnce(&mut Ui, usize) + 'a>;
type RowMenu<'a, K> = Box<dyn FnMut(&mut Ui, &K) + 'a>;

/// The open tool panel's content and the split it shares with the panel's own content.
struct ToolPart<'a> {
    split: &'a mut SplitState,
    add: Content<'a>,
}

/// A side panel: build it each frame, fill it from a closure, keep its [`SidePanelState`] in the app's visual
/// state. See the [module docs](self).
pub struct SidePanel<'a, K> {
    id: Id,
    title: String,
    noun: String,
    filter_hint: Option<String>,
    footer: Option<String>,
    filter: bool,
    settings: PanelSettings,
    views: Vec<View>,
    /// The places above the views on the rail, and the picked one ([`Self::places`]).
    places: Vec<View>,
    place: Option<usize>,
    /// The tool panels at the rail's foot, and the open one ([`Self::tools`]).
    tools: Vec<View>,
    tool: Option<usize>,
    tool_part: Option<ToolPart<'a>>,
    /// The panel's own content is empty this frame ([`Self::empty`]).
    empty: bool,
    actions: Option<Actions<'a>>,
    link: Option<&'a mut RevealLink<K>>,
    row_menu: Option<RowMenu<'a, K>>,
    icon: Option<Icon>,
    custom: Option<Content<'a>>,
    collapse_key: Option<KeyboardShortcut>,
    hide_key: Option<KeyboardShortcut>,
    /// The host's control of the panel's state, when it has one ([`Self::controlled_by`]).
    controlled_by: Option<String>,
    /// A navigation list ([`Self::nav`]).
    nav: bool,
}

/// The key that collapses a panel to its rail and opens it again, unless [`SidePanel::keys`] gives another.
pub const COLLAPSE_KEY: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::B);
/// The key that hides a panel and brings it back, unless [`SidePanel::keys`] gives another.
pub const HIDE_KEY: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::B);

/// Whether the focused widget grabs `key` ([`is_grabbed`]).
fn is_kept(ui: &Ui, key: KeyboardShortcut) -> bool {
    let platform = Platform::of(ui.ctx());
    Chord::of_press(key.logical_key, key.modifiers, platform)
        .is_some_and(|chord| is_grabbed(ui.ctx(), chord))
}

impl<'a, K: RowKey> SidePanel<'a, K> {
    /// A panel keyed by `id_salt` (unique per window), titled `title`.
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, title: impl Into<String>) -> Self {
        Self {
            id: Id::unique(("ve_theme::SidePanel", id_salt)),
            title: title.into(),
            noun: "rows".to_owned(),
            filter_hint: None,
            footer: None,
            filter: true,
            settings: PanelSettings::default(),
            views: Vec::new(),
            places: Vec::new(),
            place: None,
            tools: Vec::new(),
            tool: None,
            tool_part: None,
            empty: false,
            actions: None,
            link: None,
            row_menu: None,
            icon: None,
            custom: None,
            collapse_key: Some(COLLAPSE_KEY),
            hide_key: Some(HIDE_KEY),
            controlled_by: None,
            nav: false,
        }
    }

    /// A navigation list: its rows are the places the app shows (pages, views), the selected one the place in
    /// view. Collapsed, the rail holds every top-level row as its own icon, lit while selected, and a click
    /// there picks the row ([`PanelResponse::clicked`]) and leaves the panel on its rail.
    pub fn nav(mut self, nav: bool) -> Self {
        self.nav = nav;
        self
    }

    /// The host has its own control of the panel's state, named by `control` ("the panel button at the top
    /// bar's left end"), such as the top bar's panel toggle with its menu: the panel then has none of its own.
    /// No collapse, menu, dock or hide button in its header, no open button at its rail's foot, no tab on its
    /// edge while hidden. Its keys (Ctrl+B, Ctrl+Shift+B) still work.
    pub fn controlled_by(mut self, control: impl Into<String>) -> Self {
        self.controlled_by = Some(control.into());
        self
    }

    /// What the rows are, plural, for the footer and the filter's hint ("tracks").
    pub fn noun(mut self, noun: impl Into<String>) -> Self {
        self.noun = noun.into();
        self
    }

    /// The filter field's hint (default "Filter" and the noun).
    pub fn filter_hint(mut self, hint: impl Into<String>) -> Self {
        self.filter_hint = Some(hint.into());
        self
    }

    /// The footer's text while not filtering ("14 tracks · 3 runs · 2 groups"; default the row count).
    pub fn footer(mut self, text: impl Into<String>) -> Self {
        self.footer = Some(text.into());
        self
    }

    /// Show the filter field (default on).
    pub fn filter(mut self, on: bool) -> Self {
        self.filter = on;
        self
    }

    /// Form, follow and lights (S6, S28, S29).
    pub fn settings(mut self, settings: PanelSettings) -> Self {
        self.settings = settings;
        self
    }

    /// The panel views on the views rail (form B1); the closure reads the picked one with
    /// [`PanelBuilder::view`].
    pub fn views(mut self, views: impl IntoIterator<Item = View>) -> Self {
        self.views = views.into_iter().collect();
        self
    }

    /// The app's places (pages) on the views rail (form B1), above a divider and the views: `picked` is lit
    /// apart from the view picked. A click on a place comes back as [`PanelResponse::place_clicked`] and leaves
    /// the panel and its view as they are; the host shows the place.
    pub fn places(mut self, places: impl IntoIterator<Item = View>, picked: Option<usize>) -> Self {
        self.places = places.into_iter().collect();
        self.place = picked;
        self
    }

    /// Tool panels (CHR-37): toggles in a group at the views rail's foot, drawn pressed while open, apart from
    /// the places and views above. `open` is the tool open in a lower split under the panel's content, kept by
    /// the host: a toggle pressed comes back as [`PanelResponse::tool_pick`], and a press on a collapsed rail
    /// also opens the panel. [`Self::tool_ui`] draws the open tool.
    pub fn tools(mut self, tools: impl IntoIterator<Item = View>, open: Option<usize>) -> Self {
        self.tools = tools.into_iter().collect();
        self.tool = open;
        self
    }

    /// What the open tool shows ([`Self::tools`]), given its index: in the lower part of `split` (the ratio of
    /// the panel's content above it, kept by the host), under a head with its name and a hide button; alone,
    /// with the panel's header, while the panel's own content is [`Self::empty`].
    pub fn tool_ui(
        mut self,
        split: &'a mut SplitState,
        add: impl FnOnce(&mut Ui, usize) + 'a,
    ) -> Self {
        self.tool_part = Some(ToolPart {
            split,
            add: Box::new(add),
        });
        self
    }

    /// The panel has no content of its own this frame (a page without a panel of its own): an open tool fills
    /// it, and with none open it shows only its rail, while the state keeps it open.
    pub fn empty(mut self, empty: bool) -> Self {
        self.empty = empty;
        self
    }

    /// What the hide button of the open tool says: where the tool opens again.
    pub(crate) fn hide_tip(&self) -> &'static str {
        match self.tool.and_then(|i| self.tools.get(i)) {
            Some(v) if v.off_rail => "Hide this tool; the control that opened it shows it again",
            _ => "Hide this tool; its toggle at the rail's foot shows it again",
        }
    }

    /// The open tool's index and name, while there is a part to draw it.
    pub(crate) fn open_tool(&self) -> Option<(usize, String)> {
        self.tool_part.as_ref()?;
        let i = self.tool?;
        self.tools.get(i).map(|v| (i, v.name.clone()))
    }

    /// The panel's own actions in its header, right of the title, laid out left to right before the panel's
    /// own buttons.
    pub fn actions(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.actions = Some(Box::new(add));
        self
    }

    /// Link the tree to a view: a click reveals the row there, a reveal from there shows it here.
    pub fn link(mut self, link: &'a mut RevealLink<K>) -> Self {
        self.link = Some(link);
        self
    }

    /// A context menu on every row (right click), given the row's key.
    pub fn row_menu(mut self, menu: impl FnMut(&mut Ui, &K) + 'a) -> Self {
        self.row_menu = Some(Box::new(menu));
        self
    }

    /// The keys that collapse to the rail and hide (default Ctrl+B, Ctrl+Shift+B; `None` for a second panel).
    pub fn keys(
        mut self,
        collapse: Option<KeyboardShortcut>,
        hide: Option<KeyboardShortcut>,
    ) -> Self {
        self.collapse_key = collapse;
        self.hide_key = hide;
        self
    }

    /// The panel's icon on its rail when it holds free content ([`Self::show_ui`]).
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Draw the panel with free content under its header instead of rows: an inspector of property parts,
    /// an app's own controls. It scrolls; collapsed, its rail holds one item, the panel's [`Self::icon`].
    pub fn show_ui(
        self,
        ui: &mut Ui,
        state: &mut SidePanelState,
        add: impl FnOnce(&mut Ui) + 'a,
    ) -> PanelResponse<K> {
        self.show_view_ui(ui, state, |ui, _| add(ui))
    }

    /// [`Self::show_ui`] for a panel of views (form B1 with [`Self::views`]): `add` is given the index of the
    /// view picked on the views rail, the header reads its name, and collapsed the rail holds the views' icons.
    pub fn show_view_ui(
        self,
        ui: &mut Ui,
        state: &mut SidePanelState,
        add: impl FnOnce(&mut Ui, usize) + 'a,
    ) -> PanelResponse<K> {
        self.show_views(ui, state, |_| {}, add)
    }

    /// A panel of views where some hold rows and the others free content: a view made with [`View::list`]
    /// shows the rows `rows` adds, any other one what `add` draws given its index.
    pub fn show_views(
        mut self,
        ui: &mut Ui,
        state: &mut SidePanelState,
        rows: impl FnOnce(&mut PanelBuilder<K>),
        add: impl FnOnce(&mut Ui, usize) + 'a,
    ) -> PanelResponse<K> {
        self.custom = Some(Box::new(add));
        self.show(ui, state, rows)
    }

    /// Draw the panel at its place in `ui` (the window's root `Ui`, or the part of it the panel may take),
    /// filled by `add`.
    pub fn show(
        mut self,
        ui: &mut Ui,
        state: &mut SidePanelState,
        add: impl FnOnce(&mut PanelBuilder<K>),
    ) -> PanelResponse<K> {
        let t = Tokens::of_ui(ui);
        let id = self.id;
        state.view = state.view.min(self.views.len().saturating_sub(1));
        let mut b = PanelBuilder::new(state.view);
        add(&mut b);
        let groups = b.groups;
        self.handle_keys(ui, state);
        let mut reveal = None;
        if let Some(link) = self.link.as_deref_mut()
            && let Some(k) = link.take_for_tree_at(ui.input(|i| i.time))
        {
            unfold_to(state, &groups, &k);
            if state.shown != Shown::Open && self.settings.form != PanelForm::RailOnly {
                state.shown = Shown::Open;
            }
            reveal = Some(k);
        }
        let bounds = ui.available_rect_before_wrap();
        let mut out = PanelResponse::new(state);
        let mut shown = fit_shown(&t, state, bounds);
        if shown == Shown::Open && self.empty && self.open_tool().is_none() {
            // Nothing to show open: the rail alone, the person's choice kept.
            shown = Shown::Rail;
        }
        out.rect = match (self.settings.form, shown) {
            (_, Shown::Hidden) if self.controlled_by.is_some() => Rect::NOTHING,
            (_, Shown::Hidden) => {
                let tab = (self.title.as_str(), self.hide_key);
                parts::edge_tab(ui, &t, self.id, tab, state, bounds)
            }
            (PanelForm::RailOnly, _) | (_, Shown::Rail) => {
                self.docked_rail(ui, &t, state, &groups, &mut out)
            }
            (_, Shown::Open) if state.floating => {
                parts::floating(self, ui, &t, state, &groups, &mut out, reveal, bounds)
            }
            (_, Shown::Open) => self.docked(ui, &t, state, &groups, &mut out, reveal, bounds),
        };
        out.shown = state.shown;
        out.floating = state.floating;
        ui.data_mut(|d| d.insert_temp(id.with("rect"), out.rect));
        out
    }

    /// The panel's own keys, but for those that a focused widget grabs.
    fn handle_keys(&self, ui: &Ui, state: &mut SidePanelState) {
        let inside = focus_inside(ui, self.id);
        if let Some(k) = self.hide_key
            && !is_kept(ui, k)
            && ui.input_mut(|i| i.consume_shortcut(&k))
        {
            if state.shown == Shown::Hidden {
                state.unhide();
                if inside {
                    self.focus_after_open(ui, state);
                }
            } else {
                state.hide();
                if inside && self.controlled_by.is_none() {
                    focus_next(ui, self.id, FocusNext::EdgeTab);
                }
            }
        }
        if let Some(k) = self.collapse_key
            && !is_kept(ui, k)
            && ui.input_mut(|i| i.consume_shortcut(&k))
        {
            if state.shown == Shown::Open {
                state.floating = false;
                state.shown = Shown::Rail;
            } else {
                state.shown = Shown::Open;
            }
            if inside {
                self.focus_after_open(ui, state);
            }
        }
    }

    /// Where the keyboard focus goes after the panel changed form with focus inside it: the filter of an open
    /// panel, the rail's open button of a collapsed one.
    fn focus_after_open(&self, ui: &Ui, state: &SidePanelState) {
        match state.shown {
            Shown::Open if self.filter && !self.free_view(state.view) => {
                focus_next(ui, self.id, FocusNext::Filter);
            }
            Shown::Rail if self.settings.form != PanelForm::RailOnly => {
                focus_next(ui, self.id, FocusNext::RailFoot);
            }
            _ => {}
        }
    }

    /// The panel docked to its edge: views rail (B1), header, filter, list, footer; the resize handle.
    #[expect(
        clippy::too_many_arguments,
        reason = "the panel's parts, each needed once"
    )]
    fn docked(
        &mut self,
        ui: &mut Ui,
        t: &Arc<Tokens>,
        state: &mut SidePanelState,
        groups: &[Group<K>],
        out: &mut PanelResponse<K>,
        reveal: Option<K>,
        bounds: Rect,
    ) -> Rect {
        let c = t.chrome;
        let width = parts::width(t, state, bounds);
        let views = self.has_views();
        let rail_w = if views { c.rail_width } else { 0.0 };
        let side = state.side;
        let rect = egui_panel(side, self.id)
            .resizable(false)
            .show_separator_line(false)
            .exact_size(width + rail_w)
            .frame(Frame::NONE)
            .show(ui, |ui| {
                let full = ui.max_rect();
                paint::fill(ui.painter(), full, 0, t.colors.surface);
                let (rail_rect, list_rect) = split(full, rail_w, side);
                if views {
                    let mut rail_ui = ui.new_child(UiBuilder::new().max_rect(rail_rect));
                    self.views_rail(&mut rail_ui, t, state, out, true);
                }
                let mut list_ui = ui.new_child(UiBuilder::new().max_rect(list_rect));
                tool::body(self, &mut list_ui, t, state, groups, out, reveal, None);
                // After the body: its ground frame would cover the line.
                parts::edge_line(ui, t, full, side);
                full
            })
            .inner;
        parts::resize(ui, t, self.id, &self.title, state, rect, rail_w, bounds);
        rect
    }

    /// Whether the view `view` shows free content rather than rows.
    pub(crate) fn free_view(&self, view: usize) -> bool {
        self.custom.is_some() && !self.views.get(view).is_some_and(|v| v.list)
    }

    /// Whether a rail of views stands beside the panel's content (form B1).
    pub(crate) fn has_views(&self) -> bool {
        self.settings.form == PanelForm::RailAndList
            && !(self.views.is_empty() && self.places.is_empty() && self.tools.is_empty())
    }

    /// The views rail: the places, a divider, then the views; the tools at its foot. Sets the place clicked and
    /// the tool picked in `out`; `open` says whether the panel is drawn open beside the rail.
    pub(crate) fn views_rail(
        &self,
        ui: &mut Ui,
        t: &Tokens,
        state: &mut SidePanelState,
        out: &mut PanelResponse<K>,
        open: bool,
    ) {
        let lights = self.settings.lights.unwrap_or(t.chrome.lights);
        let foot = !open && self.controlled_by.is_none();
        out.tool_pick = self.tools_rail(ui, t, state, foot, open);
        let place = if self.places.is_empty() {
            None
        } else {
            let items: Vec<RailItem<'_>> = self
                .places
                .iter()
                .enumerate()
                .map(|(i, v)| v.rail_item(self.place == Some(i)))
                .collect();
            let clicked = rail::items(ui, t, self.id.with("places"), lights, state.side, &items);
            if !self.views.is_empty() {
                rail::divider(ui, t);
            }
            clicked
        };
        let items: Vec<RailItem<'_>> = self
            .views
            .iter()
            .enumerate()
            .map(|(i, v)| v.rail_item(i == state.view))
            .collect();
        if let Some(i) = rail::items(ui, t, self.id.with("views"), lights, state.side, &items) {
            state.view = i;
            state.shown = Shown::Open;
        }
        out.place_clicked = place;
    }

    /// The tools at the rail's foot, above its open button when `foot`; returns what a press asks. A press on
    /// the open tool closes it while the panel is drawn `open`, else opens the panel.
    fn tools_rail(
        &self,
        ui: &mut Ui,
        t: &Tokens,
        state: &mut SidePanelState,
        foot: bool,
        open: bool,
    ) -> Option<ToolPick> {
        let on_rail: Vec<usize> = (0..self.tools.len())
            .filter(|&i| !self.tools[i].off_rail)
            .collect();
        if on_rail.is_empty() {
            return None;
        }
        let lights = self.settings.lights.unwrap_or(t.chrome.lights);
        let items: Vec<RailItem<'_>> = on_rail
            .iter()
            .map(|&i| RailItem {
                pressed: self.tool == Some(i),
                ..self.tools[i].rail_item(false)
            })
            .collect();
        let foot_room = if foot {
            t.chrome.bar_button + 2.0 * t.space.s
        } else {
            0.0
        };
        let i = rail::foot_items(
            ui,
            t,
            self.id.with("tools"),
            lights,
            state.side,
            &items,
            foot_room,
        )?;
        let i = *on_rail.get(i)?;
        if self.tool == Some(i) && open {
            return Some(ToolPick::Close);
        }
        if state.shown != Shown::Open {
            state.shown = Shown::Open;
        }
        Some(ToolPick::Open(i))
    }

    /// The panel collapsed to its rail, or form B3.
    fn docked_rail(
        &self,
        ui: &mut Ui,
        t: &Arc<Tokens>,
        state: &mut SidePanelState,
        groups: &[Group<K>],
        out: &mut PanelResponse<K>,
    ) -> Rect {
        let side = state.side;
        let form = self.settings.form;
        egui_panel(side, self.id.with("rail"))
            .resizable(false)
            .show_separator_line(false)
            .exact_size(t.chrome.rail_width)
            .frame(Frame::NONE)
            .show(ui, |ui| {
                let full = ui.max_rect();
                paint::fill(ui.painter(), full, 0, t.colors.surface);
                parts::edge_line(ui, t, full, side);
                if self.has_views() {
                    self.views_rail(ui, t, state, out, false);
                } else if self.custom.is_some() {
                    let own = [RailItem {
                        icon: self.icon.as_ref(),
                        name: &self.title,
                        summary: None,
                        key: None,
                        light: None,
                        unread: 0,
                        active: false,
                        pressed: false,
                        off: None,
                    }];
                    if rail::items(
                        ui,
                        t,
                        self.id.with("own"),
                        self.settings.lights.unwrap_or(t.chrome.lights),
                        side,
                        &own,
                    )
                    .is_some()
                    {
                        if form == PanelForm::RailOnly {
                            out.rail_clicked = Some(0);
                        } else {
                            state.shown = Shown::Open;
                        }
                    }
                } else if self.nav {
                    let rows: Vec<&Row<K>> = groups.iter().flat_map(|g| &g.rows).collect();
                    let items: Vec<RailItem<'_>> = rows.iter().map(|r| r.rail_item()).collect();
                    if let Some(i) = rail::items(
                        ui,
                        t,
                        self.id.with("rows"),
                        self.settings.lights.unwrap_or(t.chrome.lights),
                        side,
                        &items,
                    ) {
                        out.clicked = rows
                            .get(i)
                            .filter(|r| r.disabled_because.is_none())
                            .map(|r| r.key.clone());
                    }
                } else {
                    let items: Vec<RailItem<'_>> = groups
                        .iter()
                        .map(|g| RailItem {
                            icon: g.rail_icon(),
                            name: g.title.as_deref().unwrap_or(&self.title),
                            summary: g.summary.as_deref(),
                            key: g.key_hint.as_deref(),
                            light: g.rail_light(),
                            unread: g.unread(),
                            active: g.rows.iter().any(any_selected),
                            pressed: false,
                            off: None,
                        })
                        .collect();
                    if let Some(i) = rail::items(
                        ui,
                        t,
                        self.id.with("groups"),
                        self.settings.lights.unwrap_or(t.chrome.lights),
                        side,
                        &items,
                    ) {
                        if form == PanelForm::RailOnly {
                            out.rail_clicked = Some(i);
                        } else {
                            state.shown = Shown::Open;
                            if let Some(g) = groups.get(i) {
                                state.set_open(g.fold_key(i), true);
                            }
                            ui.data_mut(|d| d.insert_temp(self.id.with("scroll group"), i));
                        }
                    }
                }
                if form != PanelForm::RailOnly && self.controlled_by.is_none() {
                    let tip = Tip::new(format!("Open {}", self.title))
                        .key(key_text(ui, self.collapse_key))
                        .text("Opens the panel");
                    let r = rail::foot(ui, t, expand_glyph(side), tip);
                    if take_focus(ui, self.id, FocusNext::RailFoot) {
                        r.request_focus();
                    }
                    if r.clicked() {
                        state.shown = Shown::Open;
                        if r.has_focus() {
                            self.focus_after_open(ui, state);
                        }
                    }
                }
                full
            })
            .inner
    }
}

/// Where the keyboard focus goes next frame, after the widget that had it went away with the panel's form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FocusNext {
    /// The filter field of the open panel.
    Filter,
    /// The open button at the foot of the rail.
    RailFoot,
    /// The hidden panel's edge tab.
    EdgeTab,
}

pub(crate) fn focus_next(ui: &Ui, id: Id, next: FocusNext) {
    ui.data_mut(|d| d.insert_temp(id.with("focus next"), next));
}

/// Whether the focus should move to `here` now; once.
pub(crate) fn take_focus(ui: &Ui, id: Id, here: FocusNext) -> bool {
    let key = id.with("focus next");
    if ui.data(|d| d.get_temp::<FocusNext>(key)) == Some(here) {
        ui.data_mut(|d| d.remove::<FocusNext>(key));
        return true;
    }
    false
}

/// Whether the keyboard focus is on a widget inside the panel as it was drawn last frame.
pub(crate) fn focus_inside(ui: &Ui, id: Id) -> bool {
    let Some(panel) = ui.data(|d| d.get_temp::<Rect>(id.with("rect"))) else {
        return false;
    };
    ui.memory(|m| m.focused())
        .and_then(|f| ui.ctx().read_response(f))
        .is_some_and(|f| panel.expand(1.0).contains_rect(f.rect))
}

/// What of a docked panel fits the room `bounds` leaves, without changing what the person chose: open needs
/// its minimum width and as much again for the work; else the rail, when the rail and that much work fit;
/// else only its edge tab. A floating panel is kept inside the window instead.
fn fit_shown(t: &Tokens, state: &SidePanelState, bounds: Rect) -> Shown {
    let room = bounds.width();
    let work = t.chrome.side_panel_min;
    if state.floating && state.shown == Shown::Open {
        return Shown::Open;
    }
    match state.shown {
        Shown::Open if room >= t.chrome.side_panel_min + work => Shown::Open,
        Shown::Open | Shown::Rail if room >= t.chrome.rail_width + work => Shown::Rail,
        _ => Shown::Hidden,
    }
}

fn egui_panel(side: Side, id: Id) -> egui::Panel {
    match side {
        Side::Left => egui::Panel::left(id),
        Side::Right => egui::Panel::right(id),
    }
}

/// The glyph of the button that opens a rail on `side`.
fn expand_glyph(side: Side) -> &'static str {
    match side {
        Side::Left => "»",
        Side::Right => "«",
    }
}

/// The rail part (outer edge) and the list part of a docked panel's rectangle.
fn split(full: Rect, rail_w: f32, side: Side) -> (Rect, Rect) {
    match side {
        Side::Left => (
            Rect::from_min_max(full.min, pos2(full.left() + rail_w, full.bottom())),
            Rect::from_min_max(pos2(full.left() + rail_w, full.top()), full.max),
        ),
        Side::Right => (
            Rect::from_min_max(pos2(full.right() - rail_w, full.top()), full.max),
            Rect::from_min_max(full.min, pos2(full.right() - rail_w, full.bottom())),
        ),
    }
}

fn any_selected<K>(row: &Row<K>) -> bool {
    row.selected || row.children.iter().any(any_selected)
}

/// Open the group and every parent row of `key`, so revealing it shows it.
fn unfold_to<K: RowKey>(state: &mut SidePanelState, groups: &[Group<K>], key: &K) {
    fn path<K: RowKey>(rows: &[Row<K>], key: &K, out: &mut Vec<u64>) -> bool {
        for r in rows {
            if &r.key == key {
                return true;
            }
            out.push(r.fold_key());
            if path(&r.children, key, out) {
                return true;
            }
            out.pop();
        }
        false
    }
    for (i, g) in groups.iter().enumerate() {
        let mut keys = Vec::new();
        if path(&g.rows, key, &mut keys) {
            state.set_open(g.fold_key(i), true);
            for k in keys {
                state.set_open(k, true);
            }
            state.filter.clear();
            return;
        }
    }
}
