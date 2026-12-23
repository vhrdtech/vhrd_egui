//! What the app puts into the shell each frame (zyablik's G3): items in the top and bottom bars, the contents of
//! the left and right side panels, the centre, the app's lists in the command palette; and what came back.

use egui::Ui;
use ve_basics::actions::Fired;
use ve_dash::{BarOutput, Item};
use ve_theme::Tone;
use ve_theme::command_palette::{Group, Item as PaletteItem};
use ve_theme::panel::{Icon, PanelBuilder, PanelResponse};
use ve_theme::settings::SettingsUi;
use ve_theme::split::Split;
use ve_theme::topbar::{DocTabs, DocTabsOutput, TopBarOutput};

pub(crate) type Draw<'a> = Box<dyn FnMut(&mut Ui) + 'a>;
pub(crate) type DrawOnce<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;
/// The app's part of the Settings window: categories, sections and rows on the shell's panel.
pub(crate) type DeclareSettings<'a> = Box<dyn FnMut(&mut SettingsUi<'_>) + 'a>;

/// An item of the top bar's left or right slot: its name in the menu when it folds, its width, its closure.
pub(crate) struct TopItem<'a> {
    pub label: &'a str,
    pub width: f32,
    pub add: Draw<'a>,
}

/// A side panel's content this frame.
pub(crate) struct PanelFill<'a> {
    pub title: &'a str,
    pub add: DrawOnce<'a>,
}

pub(crate) type DrawTab<'a> = Box<dyn FnOnce(&mut Ui, &str) + 'a>;
type BuildList<'a> = Box<dyn FnOnce(&mut PanelBuilder<String>) + 'a>;

/// The right panel as a list this frame: its title and what adds its rows.
pub(crate) struct ListFill<'a> {
    pub title: &'a str,
    pub build: BuildList<'a>,
}

/// The left panel as tabs this frame: the tabs on its rail and what draws the picked one.
pub(crate) struct TabsFill<'a> {
    pub title: &'a str,
    pub tabs: Vec<Tab>,
    pub add: DrawTab<'a>,
}

/// The tool panels on the left panel's rail this frame (CHR-37), and what draws the open one.
pub(crate) struct ToolsFill<'a> {
    pub tools: Vec<Tab>,
    pub add: DrawTab<'a>,
}

/// The app's places as the left panel's rows this frame, and what draws the picked one in the centre.
pub(crate) struct NavFill<'a> {
    pub title: &'a str,
    pub places: Vec<Tab>,
    pub centre: DrawTab<'a>,
}

/// One tab of the left panel ([`Slots::left_tabs`]): its icon on the rail, its name in the panel's header.
/// Also one place of [`Slots::nav`]: its icon and name in the list, its icon alone on the rail.
#[derive(Clone, Debug)]
pub struct Tab {
    pub(crate) id: String,
    pub(crate) icon: Icon,
    pub(crate) name: String,
    pub(crate) summary: Option<String>,
    pub(crate) count: u32,
    /// Why it is off ([`Self::off`]).
    pub(crate) off: Option<String>,
    /// Its status light.
    pub(crate) light: Option<Tone>,
    /// The caption of the group it sits in, in a navigation list.
    pub(crate) group: Option<String>,
    /// A place whose centre is the body's (the tiles of a `ve_app` shell), in a navigation list.
    pub(crate) body: bool,
    /// The title of the place's own left panel ([`Self::panel`]).
    pub(crate) panel: Option<String>,
    /// A tool without a toggle on the rail ([`Self::off_rail`]).
    pub(crate) off_rail: bool,
}

impl Tab {
    /// A tab keyed by `id`, which the saved state keeps while it is the picked one, so it stays picked across
    /// runs however the tabs are ordered.
    pub fn new(id: impl Into<String>, icon: impl Into<Icon>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            name: name.into(),
            summary: None,
            count: 0,
            off: None,
            light: None,
            group: None,
            body: false,
            panel: None,
            off_rail: false,
        }
    }

    /// Off for the reason `why`: its rail icon is drawn in the off colour and its hover card says why. A click
    /// still picks it, so its content can say what would turn it on.
    pub fn off(mut self, why: impl Into<String>) -> Self {
        self.off = Some(why.into());
        self
    }

    /// A tool ([`Slots::tools`]) without a toggle at the rail's foot: a control of the app opens and closes it
    /// ([`crate::Shell::open_tool`], [`crate::Shell::close_tool`]). It docks, splits and is saved as any other.
    pub fn off_rail(mut self) -> Self {
        self.off_rail = true;
        self
    }

    /// In a navigation list ([`Slots::nav`]): a status light at the row's end, drawn in the shell's light
    /// style (dot, perforated or app lights).
    pub fn light(mut self, tone: Tone) -> Self {
        self.light = Some(tone);
        self
    }

    /// In a navigation list ([`Slots::nav`]): the place sits under `caption`, with the places before and after
    /// it that have the same one.
    pub fn group(mut self, caption: impl Into<String>) -> Self {
        self.group = Some(caption.into());
        self
    }

    /// In a navigation list ([`Slots::nav`]): picked, the place shows the shell's body in the centre (a
    /// `ve_app` shell's tiles of widgets) instead of what the list's `centre` draws.
    pub fn body(mut self) -> Self {
        self.body = true;
        self
    }

    /// A place of [`Slots::nav`] with a left panel of its own, titled `title`: [`Slots::place_panel`] draws it
    /// while the place is picked, above an open tool (CHR-37). A place without one leaves the panel to the
    /// tools; with no tool open the panel shows its rail alone.
    pub fn panel(mut self, title: impl Into<String>) -> Self {
        self.panel = Some(title.into());
        self
    }

    /// A line under the name on its icon's hover card: what the tab holds.
    pub fn summary(mut self, text: impl Into<String>) -> Self {
        self.summary = Some(text.into());
        self
    }

    /// A count on its icon (none while 0).
    pub fn count(mut self, n: u32) -> Self {
        self.count = n;
        self
    }
}

/// The centre: the app's single view, or two views with a split between them.
pub(crate) enum Centre<'a> {
    One(DrawOnce<'a>),
    Split {
        key: &'a str,
        split: Split,
        first: DrawOnce<'a>,
        second: DrawOnce<'a>,
    },
}

/// What the app puts into the shell this frame, built with the setters and handed to [`crate::Shell::show`].
/// Everything is optional: an empty `Slots` draws the shell as [`crate::Shell::ui`] does.
///
/// ```ignore
/// let out = shell.show(ui, Slots::new()
///     .document("bench-18nov2026.efp", dirty)
///     .top_right("Import", 120.0, |ui| { if ui.button("Import…").clicked() { import = true; } })
///     .bottom_left(Item::toggle("follow", "Follow", follow))
///     .bottom_right(Item::choice("load", "Load", loads, load))
///     .left("Broadcasts", |ui| broadcasts(ui))
///     .right("Review", |ui| review(ui))
///     .centre_split("review.split", Split::vertical("review").names("Frames", "Timeline"),
///         |ui| frames(ui), |ui| timeline(ui)));
/// for fired in &out.fired { run(fired.id); }
/// ```
#[derive(Default)]
#[must_use = "pass to Shell::show"]
pub struct Slots<'a> {
    pub(crate) document: Option<(&'a str, &'a str, bool)>,
    pub(crate) documents: Option<DocTabs<'a>>,
    pub(crate) top_left: Vec<TopItem<'a>>,
    pub(crate) top_right: Vec<TopItem<'a>>,
    pub(crate) badge: Option<ve_theme::topbar::BadgeExtra<'a>>,
    pub(crate) bottom_left: Vec<Item>,
    pub(crate) bottom_right: Vec<Item>,
    pub(crate) bottom_contents: Vec<(String, Draw<'a>)>,
    pub(crate) left: Option<PanelFill<'a>>,
    pub(crate) left_tabs: Option<TabsFill<'a>>,
    pub(crate) nav: Option<NavFill<'a>>,
    pub(crate) place_panel: Option<DrawTab<'a>>,
    pub(crate) tools: Option<ToolsFill<'a>>,
    pub(crate) right: Option<PanelFill<'a>>,
    pub(crate) right_list: Option<ListFill<'a>>,
    pub(crate) centre: Option<Centre<'a>>,
    pub(crate) palette: Vec<Group<'a>>,
    pub(crate) settings: Option<DeclareSettings<'a>>,
}

impl<'a> Slots<'a> {
    /// Nothing from the app this frame.
    pub fn new() -> Self {
        Self::default()
    }

    /// The open document in the top bar's command field: its name and whether it has unsaved changes.
    pub fn document(mut self, name: &'a str, dirty: bool) -> Self {
        self.document = Some((name, "", dirty));
        self
    }

    /// The open documents as tabs in the top bar (CHR-38), in place of [`Self::document`]'s one: each with its
    /// unsaved dot, colour band, tag and close button, a `+` for a new one, the rest folded into a menu of every
    /// document when they do not fit. The shell only reports what the person did, in
    /// [`ShellOutput::documents`]: the app focuses, closes and adds, and draws the focused document in the
    /// panels and the centre.
    pub fn documents(mut self, tabs: DocTabs<'a>) -> Self {
        self.documents = Some(tabs);
        self
    }

    /// The open document's folder or full path, shown whole when its name is hovered (after [`Self::document`]).
    pub fn document_path(mut self, path: &'a str) -> Self {
        if let Some(d) = &mut self.document {
            d.1 = path;
        }
        self
    }

    /// An item in the top bar's left slot, after the menus (`ve_theme::topbar::TopBar::left`): `label` names it in
    /// the menu when the bar folds it, `width` is the room it takes.
    pub fn top_left(mut self, label: &'a str, width: f32, add: impl FnMut(&mut Ui) + 'a) -> Self {
        self.top_left.push(TopItem {
            label,
            width,
            add: Box::new(add),
        });
        self
    }

    /// An item in the top bar's right slot, before the badge; items stack from the right.
    pub fn top_right(mut self, label: &'a str, width: f32, add: impl FnMut(&mut Ui) + 'a) -> Self {
        self.top_right.push(TopItem {
            label,
            width,
            add: Box::new(add),
        });
        self
    }

    /// What the app adds to the top bar's build badge (`ve_theme::topbar::TopBar::badge_extra`, CHR-60), such as
    /// `ve_update::UpdateBadge`'s updates.
    pub fn badge(mut self, extra: ve_theme::topbar::BadgeExtra<'a>) -> Self {
        self.badge = Some(extra);
        self
    }

    /// An item on the bottom bar's left, after the shell's own (`ve_dash::BottomBar::left`).
    pub fn bottom_left(mut self, item: Item) -> Self {
        self.bottom_left.push(item);
        self
    }

    /// An item on the bottom bar's right, before the shell's frame readout (`ve_dash::BottomBar::right`).
    pub fn bottom_right(mut self, item: Item) -> Self {
        self.bottom_right.push(item);
        self
    }

    /// The content of the popover of the bottom bar's `Item::popover` with this `id`, or of the cell of its
    /// `Item::slot` with this `id` (CHR-44).
    pub fn bottom_content(mut self, id: impl Into<String>, add: impl FnMut(&mut Ui) + 'a) -> Self {
        self.bottom_contents.push((id.into(), Box::new(add)));
        self
    }

    /// The left side panel, titled `title`, holding what `add` draws; it replaces
    /// [`crate::ShellOptions::side_panel`]'s content this frame.
    pub fn left(mut self, title: &'a str, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.left = Some(PanelFill {
            title,
            add: Box::new(add),
        });
        self
    }

    /// The left side panel as tabs: a rail of their icons beside the picked one's content, drawn by `add` given
    /// its id; collapsed, only the rail shows and a click on an icon opens that tab. It takes the place of
    /// [`Self::left`]; `title` names the panel in its menus. The picked tab is kept with the
    /// layout; the host moves it with [`crate::Shell::open_left_tab`]. With no tabs the panel is not drawn.
    /// Given with [`Self::nav`], the places stand on the rail above a divider and the tabs.
    pub fn left_tabs(
        mut self,
        title: &'a str,
        tabs: Vec<Tab>,
        add: impl FnOnce(&mut Ui, &str) + 'a,
    ) -> Self {
        self.left_tabs = Some(TabsFill {
            title,
            tabs,
            add: Box::new(add),
        });
        self
    }

    /// The app's places (pages, views) as the left panel, a list of their icons and names that collapses to
    /// a rail of the icons and hides behind its top-bar toggle; the picked one fills the centre, drawn by
    /// `centre` given its id. It takes the place of [`Self::left`] and [`Self::centre`]; with
    /// [`Self::left_tabs`] there is no list: the places stand on the tabs' rail above a divider, and a click on one
    /// picks it and leaves the panel as it is. The picked place is kept with the
    /// layout by its id, the first one until a pick; the host moves it with [`crate::Shell::pick_place`] and
    /// reads it with [`crate::Shell::place`]. With no places the panel is not drawn and the centre is the
    /// body's.
    pub fn nav(
        mut self,
        title: &'a str,
        places: Vec<Tab>,
        centre: impl FnOnce(&mut Ui, &str) + 'a,
    ) -> Self {
        self.nav = Some(NavFill {
            title,
            places,
            centre: Box::new(centre),
        });
        self
    }

    /// The left panel of the place picked in [`Self::nav`], drawn by `add` given the place's id, for the places
    /// marked with [`Tab::panel`]; the panel shows only with its place. Not drawn while [`Self::left_tabs`] fills
    /// the panel.
    pub fn place_panel(mut self, add: impl FnOnce(&mut Ui, &str) + 'a) -> Self {
        self.place_panel = Some(Box::new(add));
        self
    }

    /// Tool panels (CHR-37): toggles in a group at the foot of the left panel's rail, drawn pressed while open,
    /// apart from the places above. The open tool, drawn by `add` given its id, takes a lower split of the left
    /// panel under the place's own panel ([`Self::place_panel`]), the tab ([`Self::left_tabs`]) or the panel's
    /// content ([`Self::left`]), as an IDE docks its lower tool windows; it fills the panel where there is none.
    /// One tool is open at a time, kept by its id with the layout, as is the split's ratio; the host moves it
    /// with [`crate::Shell::open_tool`] and [`crate::Shell::close_tool`].
    pub fn tools(mut self, tools: Vec<Tab>, add: impl FnOnce(&mut Ui, &str) + 'a) -> Self {
        self.tools = Some(ToolsFill {
            tools,
            add: Box::new(add),
        });
        self
    }

    /// The right side panel; it replaces [`crate::ShellOptions::right_panel`]'s content this frame.
    pub fn right(mut self, title: &'a str, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.right = Some(PanelFill {
            title,
            add: Box::new(add),
        });
        self
    }

    /// The right side panel as a list of `ve_theme` panel rows (icons, lights, counts, folding groups), with a
    /// filter and, collapsed, a rail of the icons; the row clicked comes back as
    /// [`ShellOutput::right_clicked`]. It takes the place of [`Self::right`].
    pub fn right_list(
        mut self,
        title: &'a str,
        build: impl FnOnce(&mut PanelBuilder<String>) + 'a,
    ) -> Self {
        self.right_list = Some(ListFill {
            title,
            build: Box::new(build),
        });
        self
    }

    /// The centre is the app's one view (a single-view app), in place of what the [`crate::Body`] draws there;
    /// the body still draws over it (`ve_app`: floating widgets, other OS windows).
    pub fn centre(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.centre = Some(Centre::One(Box::new(add)));
        self
    }

    /// The app's settings in the Settings window this frame, after the shell's: `declare` adds categories,
    /// sections and rows on the window's `ve_theme::settings::SettingsPanel` (CHR-10), with the app's state at
    /// hand, so each row has its label, search words, Reset and Undo. A category under a key of the shell's
    /// (`"input"`, `"appearance"`) adds to that page. The panel calls `declare` twice a frame (it counts, then
    /// draws) and only while the window is open.
    pub fn settings(mut self, declare: impl FnMut(&mut SettingsUi<'_>) + 'a) -> Self {
        self.settings = Some(Box::new(declare));
        self
    }

    /// A list of the app's own in the command palette (CHR-22), after the commands and the groups added before:
    /// pages, tracks, files. It is headed `title`, and `prefix` typed first narrows the palette to it (`@` pages,
    /// `#` tracks). The entry picked comes back as [`ShellOutput::palette_picked`].
    pub fn palette_group<'i: 'a>(
        mut self,
        title: &'a str,
        prefix: char,
        items: impl IntoIterator<Item = PaletteItem<'i>>,
    ) -> Self {
        // `Slots` is invariant in its lifetime: items that live longer (`'static` lists) shorten to it here.
        let mut group = Group::new(title, prefix);
        for item in items {
            group = group.item(item);
        }
        self.palette.push(group);
        self
    }

    /// The centre is two views with `split` between them; the shell keeps its ratio under `key` with the layout.
    pub fn centre_split(
        mut self,
        key: &'a str,
        split: Split,
        first: impl FnOnce(&mut Ui) + 'a,
        second: impl FnOnce(&mut Ui) + 'a,
    ) -> Self {
        self.centre = Some(Centre::Split {
            key,
            split,
            first: Box::new(first),
            second: Box::new(second),
        });
        self
    }
}

/// What happened in the shell's chrome this frame.
pub struct ShellOutput {
    /// The app's actions fired this frame (menus, keys, top bar), in order; the shell's own are run by the
    /// shell and not listed.
    pub fired: Vec<Fired>,
    /// The top bar's output: refused actions, problems, what folded.
    pub top: TopBarOutput,
    /// What the person did with the document tabs ([`Slots::documents`]): picked, close asked, new asked.
    pub documents: DocTabsOutput,
    /// The bottom bar's output: the item clicked, the option chosen, a message's action.
    pub bottom: BarOutput,
    /// The left side panel's response, when there is one.
    pub left: Option<PanelResponse<()>>,
    /// The right side panel's response, when there is one.
    pub right: Option<PanelResponse<()>>,
    /// The row of the right panel's list ([`Slots::right_list`]) clicked this frame.
    pub right_clicked: Option<String>,
    /// The entry of an app's group in the command palette ([`Slots::palette_group`]) picked this frame; a command
    /// picked there fires as from the menus and comes back in [`Self::fired`] when it is the app's.
    pub palette_picked: Option<PalettePick>,
    /// The viewport the shell is drawn in closes this frame: its close was asked for (the window's button,
    /// *Quit*) and nothing busy held it, or the person confirmed. eframe closes the app's main window by itself;
    /// the host of a second shell in an OS window of its own (CHR-39) stops drawing that viewport and drops
    /// the shell.
    pub closing: bool,
    /// The person cancelled the quit dialog this frame: the window stays. An app that planned something for after
    /// the close (`ve_update::Relaunch::cancel`) takes it back.
    pub quit_cancelled: bool,
}

/// An entry of the app's own picked in the command palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PalettePick {
    /// The title of its group ([`Slots::palette_group`]).
    pub group: String,
    /// The entry's id.
    pub id: String,
}
