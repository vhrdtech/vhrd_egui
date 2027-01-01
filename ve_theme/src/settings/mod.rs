//! The settings panel (CHR-10): categories in a sidebar (a list on a phone), a search across every setting, and
//! rows with a label, a description, a control, Reset to the default with Undo, and a problem said under the
//! control.
//!
//! The app declares its settings in one closure; the panel calls it twice a frame. The first pass records the
//! rows (nothing is drawn, no control runs) so the sidebar can count and the search can match; the second draws
//! what the layout and the search show. The app keeps its values and edits them in place; the panel owns none.
//!
//! ```ignore
//! let r = SettingsPanel::new("app.settings").title("Settings").close_button(true).show(ui, &mut state, |s| {
//!     s.category("tv", "TV", "Which TV the remote drives", |s| {
//!         s.section("Addresses", |s| {
//!             s.value(
//!                 Setting::new("tv.addresses", "Saved addresses")
//!                     .description("Tried in order")
//!                     .keywords(&["ip", "fallback"])
//!                     .default_text("100.64.0.1:7590"),
//!                 &mut settings.addresses,
//!                 &defaults.addresses,
//!                 |ui, list| ListEditor::new("tv.addresses", list).show(ui),
//!             );
//!         });
//!     });
//! });
//! ```
//!
//! Wide (from [`SettingsPanel::narrow_below`] on): the header with the search, the categories on the left, the
//! page on the right. Narrow: the categories as a list of cards, a tap opens the page with a back button. With a
//! search, the matching rows of every category show under their category's name, and the rest fold into one
//! line that names them: nothing is hidden. Esc clears the search (or goes back on a phone's page); Ctrl+F
//! focuses it.

mod demo;
mod list_editor;
mod search;

use std::collections::HashMap;

use egui::{
    Align, Button, Id, Key, Layout, Modifiers, RichText, Role, ScrollArea, Sense, Stroke, Ui,
    WidgetInfo, pos2, vec2,
};

pub use demo::SettingsGallery;
pub use list_editor::ListEditor;

use crate::props::row_name::named_row;
use crate::props::{Group, ListRow, ListView, filter_field, hint, notice};
use crate::{Tokens, Tone};

/// The width below which the panel takes its phone layout, by default.
pub const NARROW_BELOW_DEFAULT: f32 = 560.0;

/// A row narrower than this puts its control under the label even in the wide layout.
const ROW_SPLIT_MIN: f32 = 420.0;

/// The share of a wide row its label and description take.
const ROW_LABEL_SHARE: f32 = 0.42;

/// The widest a page's rows grow, in multiples of the largest spacing token: a long line is hard to follow.
const PAGE_WIDTH_MAX_XXL: f32 = 32.0;

/// The share of the panel's width the sidebar takes, before its token limits.
const SIDEBAR_SHARE: f32 = 0.28;

/// Which category is open and what is searched: the panel's own state, kept by the app.
///
/// The open category and whether a phone shows its page are saved with the `serde` feature; the search is not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(default)
)]
pub struct SettingsState {
    category: Option<String>,
    page_open: bool,
    #[cfg_attr(feature = "serde", serde(skip))]
    query: String,
}

impl SettingsState {
    /// Opens the category `key`: selected in the sidebar, its page shown on a phone; the search is cleared.
    pub fn open(&mut self, key: impl Into<String>) {
        self.category = Some(key.into());
        self.page_open = true;
        self.query.clear();
    }

    /// The open category's key; `None` until the panel or [`Self::open`] picks one.
    #[must_use]
    pub fn category(&self) -> Option<&str> {
        self.category.as_deref()
    }

    /// Whether a phone shows the open category's page rather than the list of categories.
    #[must_use]
    pub fn page_open(&self) -> bool {
        self.page_open
    }

    /// The search text.
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Searches for `query`.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
    }
}

/// What happened in the panel this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[must_use]
pub struct SettingsResponse {
    /// The header's Close was clicked.
    pub close_clicked: bool,
}

/// One setting's metadata: what its row says and what the search matches.
#[derive(Clone, Debug)]
pub struct Setting {
    key: String,
    label: String,
    description: String,
    keywords: Vec<String>,
    default_text: Option<String>,
    problem: Option<String>,
    disabled_because: Option<String>,
    tooltip: Option<String>,
    modified: Option<bool>,
}

impl Setting {
    /// A setting under the stable `key` (unique in the panel), named `label`.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            description: String::new(),
            keywords: Vec::new(),
            default_text: None,
            problem: None,
            disabled_because: None,
            tooltip: None,
            modified: None,
        }
    }

    /// What it does, a visible line under the label (a phone has no hover).
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = text.into();
        self
    }

    /// More words the search finds it by: other names, units, what people may type.
    pub fn keywords(mut self, words: &[&str]) -> Self {
        self.keywords = words.iter().map(|w| (*w).to_owned()).collect();
        self
    }

    /// The default as text, named by Reset's tooltip.
    pub fn default_text(mut self, text: impl Into<String>) -> Self {
        self.default_text = Some(text.into());
        self
    }

    /// What is wrong with the value, said under the control while `Some`; the category counts it.
    pub fn problem(mut self, problem: Option<impl Into<String>>) -> Self {
        self.problem = problem.map(Into::into);
        self
    }

    /// The control is off, with this reason on a line under it, while `Some`.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }

    /// More about the setting, on hover of its label.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// For [`SettingsUi::row`]: whether the value differs from its default, which shows Reset. Unset: no Reset.
    pub fn modified(mut self, modified: bool) -> Self {
        self.modified = Some(modified);
        self
    }
}

/// What a row of [`SettingsUi::row`] gives back.
#[derive(Clone, Copy, Debug)]
pub struct RowResponse<R> {
    /// What the control returned.
    pub inner: R,
    /// Reset was clicked: the app puts the default back.
    pub reset_clicked: bool,
}

/// A category as the first pass saw it.
struct Category {
    key: String,
    title: String,
    description: String,
    changed: usize,
    problems: usize,
    matches: usize,
}

/// A row as the first pass saw it.
struct RowInfo {
    matches: bool,
}

/// What the first pass recorded.
struct Collected {
    words: Vec<String>,
    categories: Vec<Category>,
    rows: HashMap<String, RowInfo>,
    /// Matching rows per category index and section title.
    sections: HashMap<(usize, String), usize>,
    /// The settings the search does not keep: category index and label.
    unmatched: Vec<(usize, String)>,
}

impl Collected {
    fn searching(&self) -> bool {
        !self.words.is_empty()
    }

    fn matches(&self) -> usize {
        self.categories.iter().map(|c| c.matches).sum()
    }
}

/// What the second pass draws.
struct View {
    collected: Collected,
    /// Per category: its heading is drawn this frame (a search shows each category's heading once).
    headed: Vec<std::cell::Cell<bool>>,
    selected: Option<String>,
    narrow: bool,
    panel: Id,
}

enum Pass<'a> {
    Collect(&'a mut Collected),
    Draw { ui: &'a mut Ui, view: &'a View },
}

/// Where the app declares its categories, sections and rows; see the [module docs](self).
pub struct SettingsUi<'a> {
    pass: Pass<'a>,
    category: Option<usize>,
    section: Option<String>,
    rows_drawn: usize,
}

/// What a row's header asked for.
#[derive(Default)]
struct Actions {
    reset: bool,
    undo: bool,
}

impl SettingsUi<'_> {
    fn child<'b>(
        pass: Pass<'b>,
        category: Option<usize>,
        section: Option<String>,
    ) -> SettingsUi<'b> {
        SettingsUi {
            pass,
            category,
            section,
            rows_drawn: 0,
        }
    }

    /// A category: an entry in the sidebar, a page of its own. `key` is stable (saved as the open category).
    /// Declared again under the same `key` (an app adding to a page of the shell's), it is the same page: the
    /// rows join it, after the first declaration's, and the first title and description stay.
    pub fn category(
        &mut self,
        key: &str,
        title: &str,
        description: &str,
        body: impl FnOnce(&mut SettingsUi<'_>),
    ) {
        match &mut self.pass {
            Pass::Collect(c) => {
                // a key declared again is the same page: its rows join the first declaration's
                let index = match c.categories.iter().position(|c| c.key == key) {
                    Some(index) => index,
                    None => {
                        c.categories.push(Category {
                            key: key.to_owned(),
                            title: title.to_owned(),
                            description: description.to_owned(),
                            changed: 0,
                            problems: 0,
                            matches: 0,
                        });
                        c.categories.len() - 1
                    }
                };
                body(&mut SettingsUi::child(Pass::Collect(c), Some(index), None));
            }
            Pass::Draw { ui, view } => {
                let view: &View = view;
                let Some(index) = view.collected.categories.iter().position(|c| c.key == key)
                else {
                    return;
                };
                let searching = view.collected.searching();
                let shown = if searching {
                    view.collected.categories[index].matches > 0
                } else {
                    view.selected.as_deref() == Some(key)
                };
                if !shown {
                    return;
                }
                // a category declared twice gets its heading once, the first declaration's
                if searching && !view.headed[index].replace(true) {
                    let category = &view.collected.categories[index];
                    let (title, description) = (&category.title, &category.description);
                    let t = Tokens::of_ui(ui);
                    ui.add_space(t.space.s);
                    ui.label(
                        RichText::new(title)
                            .font(t.type_scale.heading.font_id())
                            .color(t.colors.title),
                    )
                    .on_hover_text(description);
                }
                body(&mut SettingsUi::child(
                    Pass::Draw { ui, view },
                    Some(index),
                    None,
                ));
            }
        }
    }

    /// A titled group of rows on the category's page.
    pub fn section(&mut self, title: &str, body: impl FnOnce(&mut SettingsUi<'_>)) {
        let category = self.category;
        match &mut self.pass {
            Pass::Collect(c) => body(&mut SettingsUi::child(
                Pass::Collect(c),
                category,
                Some(title.to_owned()),
            )),
            Pass::Draw { ui, view } => {
                let view: &View = view;
                if view.collected.searching() {
                    let key = (category.unwrap_or(usize::MAX), title.to_owned());
                    if view.collected.sections.get(&key).copied().unwrap_or(0) == 0 {
                        return;
                    }
                }
                let t = Tokens::of_ui(ui);
                Group::new(title).show(ui, |ui| {
                    body(&mut SettingsUi::child(
                        Pass::Draw { ui, view },
                        category,
                        Some(title.to_owned()),
                    ));
                });
                ui.add_space(t.space.s);
            }
        }
    }

    /// A row bound to `value` and its `default`: "changed" while they differ, Reset puts the default back and
    /// Undo the value before (until the value changes again or another row is reset). `control` edits the value.
    /// `None` when the row is not drawn this pass.
    pub fn value<T, R>(
        &mut self,
        setting: Setting,
        value: &mut T,
        default: &T,
        control: impl FnOnce(&mut Ui, &mut T) -> R,
    ) -> Option<R>
    where
        T: Clone + PartialEq + Send + Sync + 'static,
    {
        let setting = setting.modified(value != default);
        let (ui, view, first) = self.draw_target(&setting)?;
        let undo_id = view.panel.with(("undo", setting.key.as_str()));
        let last_id = view.panel.with("undo.last");
        let last: Option<String> = ui.data(|d| d.get_temp(last_id));
        let has_undo = last.as_deref() == Some(setting.key.as_str())
            && ui.data(|d| d.get_temp::<T>(undo_id)).is_some();
        let modified = setting.modified == Some(true);
        let can_undo = has_undo && !modified;
        let (inner, actions) = draw_row(ui, view, &setting, first, can_undo, |ui, name| {
            controlled(ui, &setting, name, |ui| control(ui, value))
        });
        if actions.reset {
            let before = value.clone();
            *value = default.clone();
            ui.data_mut(|d| {
                d.insert_temp(undo_id, before);
                d.insert_temp(last_id, setting.key.clone());
            });
        } else if actions.undo {
            if let Some(before) = ui.data(|d| d.get_temp::<T>(undo_id)) {
                *value = before;
            }
            ui.data_mut(|d| d.remove::<T>(undo_id));
        } else if has_undo && value != default {
            // changed by hand after the reset: that value is what Undo would now throw away
            ui.data_mut(|d| d.remove::<T>(undo_id));
        }
        Some(inner)
    }

    /// A row whose control the app draws; [`Setting::modified`] shows Reset, which the app handles through
    /// [`RowResponse::reset_clicked`]. `None` when the row is not drawn this pass.
    pub fn row<R>(
        &mut self,
        setting: Setting,
        control: impl FnOnce(&mut Ui) -> R,
    ) -> Option<RowResponse<R>> {
        self.row_with_below(setting, control, |_| ())
            .map(|(row, ())| row)
    }

    /// [`Self::row`] with `below` drawn under the control, above the row's problem: a second value of the same
    /// setting, say. It stays on while the row is off ([`Setting::disabled_because`]), and the row's label does not
    /// name its controls: give each a name of its own. What it draws nothing for looks as [`Self::row`] does.
    pub fn row_with_below<R, B>(
        &mut self,
        setting: Setting,
        control: impl FnOnce(&mut Ui) -> R,
        below: impl FnOnce(&mut Ui) -> B,
    ) -> Option<(RowResponse<R>, B)> {
        let (ui, view, first) = self.draw_target(&setting)?;
        let ((inner, below), actions) = draw_row(ui, view, &setting, first, false, |ui, name| {
            let inner = controlled(ui, &setting, name, control);
            (inner, below(ui))
        });
        let row = RowResponse {
            inner,
            reset_clicked: actions.reset,
        };
        Some((row, below))
    }

    /// Free content on the page (a status card), found by the search through `keywords` and its section's and
    /// category's names; not counted as a setting. `None` when it is not drawn this pass.
    pub fn custom<R>(
        &mut self,
        key: &str,
        keywords: &[&str],
        body: impl FnOnce(&mut Ui) -> R,
    ) -> Option<R> {
        let category = self.category?;
        match &mut self.pass {
            Pass::Collect(c) => {
                let cat = &c.categories[category];
                let fields = keywords
                    .iter()
                    .copied()
                    .chain([cat.title.as_str()])
                    .chain(self.section.as_deref());
                let matches = search::matches(&c.words, fields);
                c.categories[category].matches += usize::from(matches);
                if let Some(section) = &self.section {
                    *c.sections.entry((category, section.clone())).or_default() +=
                        usize::from(matches);
                }
                c.rows.insert(key.to_owned(), RowInfo { matches });
                None
            }
            Pass::Draw { ui, view } => {
                let shown = !view.collected.searching()
                    || view.collected.rows.get(key).is_some_and(|r| r.matches);
                if !shown {
                    return None;
                }
                self.rows_drawn += 1;
                Some(body(ui))
            }
        }
    }

    /// In the first pass records `setting` and gives `None`; in the second gives where to draw it when it shows,
    /// and whether it is the first row drawn in its group.
    fn draw_target(&mut self, setting: &Setting) -> Option<(&mut Ui, &View, bool)> {
        let category = self.category;
        debug_assert!(
            category.is_some(),
            "setting {} is declared outside a category",
            setting.key
        );
        let category = category?;
        match &mut self.pass {
            Pass::Collect(c) => {
                record(c, category, self.section.as_deref(), setting);
                None
            }
            Pass::Draw { ui, view } => {
                let view: &View = view;
                let shown = !view.collected.searching()
                    || view
                        .collected
                        .rows
                        .get(&setting.key)
                        .is_some_and(|r| r.matches);
                if !shown {
                    return None;
                }
                let first = self.rows_drawn == 0;
                self.rows_drawn += 1;
                Some((&mut **ui, view, first))
            }
        }
    }
}

/// Counts `setting` into its category and matches it against the search.
fn record(c: &mut Collected, category: usize, section: Option<&str>, setting: &Setting) {
    let cat = &c.categories[category];
    let fields = [
        setting.label.as_str(),
        setting.description.as_str(),
        cat.title.as_str(),
    ]
    .into_iter()
    .chain(setting.keywords.iter().map(String::as_str))
    .chain(section);
    let matches = search::matches(&c.words, fields);
    let cat = &mut c.categories[category];
    cat.changed += usize::from(setting.modified == Some(true));
    cat.problems += usize::from(setting.problem.is_some());
    cat.matches += usize::from(matches);
    if let Some(section) = section {
        *c.sections
            .entry((category, section.to_owned()))
            .or_default() += usize::from(matches);
    }
    if !matches {
        c.unmatched.push((category, setting.label.clone()));
    }
    let previous = c.rows.insert(setting.key.clone(), RowInfo { matches });
    debug_assert!(
        previous.is_none(),
        "setting key {} is used twice",
        setting.key
    );
}

/// Draws one row: the label line with "changed" and Reset or Undo, the description, what `content` draws (the
/// control, named by the label whose id it gets, and the reason it is off) and its problem; a changed row gets an
/// accent edge.
fn draw_row<R>(
    ui: &mut Ui,
    view: &View,
    s: &Setting,
    first: bool,
    can_undo: bool,
    content: impl FnOnce(&mut Ui, Id) -> R,
) -> (R, Actions) {
    let t = Tokens::of_ui(ui);
    let mut actions = Actions::default();
    if !first {
        ui.add_space(t.space.xs);
        ui.separator();
    }
    let wide = !view.narrow && ui.available_width() >= ROW_SPLIT_MIN;
    let r = ui.push_id(&s.key, |ui| {
        ui.vertical(|ui| {
            ui.set_min_width(ui.available_width());
            let inner = if wide {
                ui.horizontal_top(|ui| {
                    let left = ui.available_width() * ROW_LABEL_SHARE;
                    let name = ui
                        .allocate_ui_with_layout(
                            vec2(left, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(left);
                                let name = label_line(ui, &t, s, None);
                                describe(ui, s);
                                name
                            },
                        )
                        .inner;
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.horizontal_top(|ui| {
                                reset_buttons(ui, s, can_undo, &mut actions);
                                ui.vertical(|ui| content(ui, name)).inner
                            })
                            .inner
                        },
                    )
                    .inner
                })
                .inner
            } else {
                let name = label_line(ui, &t, s, Some((can_undo, &mut actions)));
                describe(ui, s);
                content(ui, name)
            };
            if let Some(problem) = &s.problem {
                notice(ui, Tone::Warn, problem);
            }
            inner
        })
        .inner
    });
    if s.modified == Some(true) {
        let rect = r.response.rect;
        let x = rect.left() - t.space.s;
        ui.painter().line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new(t.stroke.thick, t.colors.text_muted),
        );
    }
    (r.inner, actions)
}

/// The label, whose id it gives back, "changed" while modified, and (on a narrow row) Reset or Undo at the right.
fn label_line(ui: &mut Ui, t: &Tokens, s: &Setting, reset: Option<(bool, &mut Actions)>) -> Id {
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new(&s.label).color(t.colors.text).strong());
        let label = match &s.tooltip {
            Some(tip) => label.on_hover_text(tip),
            None => label,
        };
        let name = label.id;
        if s.modified == Some(true) {
            ui.label(
                RichText::new("changed")
                    .font(t.type_scale.caption.font_id())
                    .color(t.colors.text_muted),
            )
            .on_hover_text("This setting differs from its default");
        }
        if let Some((can_undo, actions)) = reset {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                reset_buttons(ui, s, can_undo, actions);
            });
        }
        name
    })
    .inner
}

/// The description, muted and wrapped.
fn describe(ui: &mut Ui, s: &Setting) {
    if !s.description.is_empty() {
        hint(ui, &s.description);
    }
}

/// The control, named by the label `name`, off with its reason under it while the setting is disabled.
fn controlled<R>(ui: &mut Ui, s: &Setting, name: Id, control: impl FnOnce(&mut Ui) -> R) -> R {
    let inner = named_row(ui, name, s.disabled_because.is_none(), control).inner;
    if let Some(why) = &s.disabled_because {
        hint(ui, format!("Off: {why}"));
    }
    inner
}

/// Undo after a reset, else Reset (off with "already the default" while unchanged); nothing for a row without
/// a default.
fn reset_buttons(ui: &mut Ui, s: &Setting, can_undo: bool, actions: &mut Actions) {
    let Some(modified) = s.modified else {
        return;
    };
    // named for the setting, so a screen reader tells one row's Reset from another's
    if can_undo {
        let undo = ui.button("Undo");
        let name = format!("Undo {}", s.label);
        undo.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
        actions.undo = crate::Tip::new(name)
            .text("Put back the value this setting had before Reset")
            .show(undo)
            .clicked();
        return;
    }
    let tip = match &s.default_text {
        Some(d) => format!("Back to its default: {d}"),
        None => "Back to its default".to_owned(),
    };
    let enabled = modified && s.disabled_because.is_none();
    let r = ui.add_enabled(enabled, Button::new("Reset"));
    let name = format!("Reset {}", s.label);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &name));
    let why = if modified {
        s.disabled_because.as_deref()
    } else {
        Some("it is the default already")
    };
    actions.reset = crate::Tip::new(name)
        .text(tip)
        .off_because(why)
        .show(r)
        .clicked();
}

/// The settings panel; see the [module docs](self).
pub struct SettingsPanel {
    id: Id,
    title: String,
    title_row: bool,
    narrow_below: f32,
    close_button: bool,
}

impl SettingsPanel {
    /// A panel keyed by `id_salt` (its scroll positions, the search field, Undo).
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self {
            id: Id::unique(("ve_theme::SettingsPanel", id_salt)),
            title: "Settings".to_owned(),
            title_row: true,
            narrow_below: NARROW_BELOW_DEFAULT,
            close_button: false,
        }
    }

    /// The header's title ("Settings").
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Whether the panel shows its title (default on). Off in a window whose own header names it
    /// ([`crate::window::Window`]): wide and without [`Self::close_button`], the search field heads the
    /// sidebar and the panel has no head row; narrow, the search field stands alone and the title stays on the
    /// back button.
    pub fn title_row(mut self, on: bool) -> Self {
        self.title_row = on;
        self
    }

    /// Below this width the phone layout ([`NARROW_BELOW_DEFAULT`]).
    pub fn narrow_below(mut self, width: f32) -> Self {
        self.narrow_below = width;
        self
    }

    /// A Close button in the header, reported by [`SettingsResponse::close_clicked`].
    pub fn close_button(mut self, on: bool) -> Self {
        self.close_button = on;
        self
    }

    /// Draws the panel in the space `ui` has; `build` declares the settings and runs twice (see the module docs).
    pub fn show(
        self,
        ui: &mut Ui,
        state: &mut SettingsState,
        mut build: impl FnMut(&mut SettingsUi<'_>),
    ) -> SettingsResponse {
        let mut collected = Collected {
            words: search::words(&state.query),
            categories: Vec::new(),
            rows: HashMap::new(),
            sections: HashMap::new(),
            unmatched: Vec::new(),
        };
        build(&mut SettingsUi::child(
            Pass::Collect(&mut collected),
            None,
            None,
        ));
        let known = |key: &str| collected.categories.iter().any(|c| c.key == key);
        if !state.category.as_deref().is_some_and(known) {
            state.category = collected.categories.first().map(|c| c.key.clone());
        }
        let view = View {
            headed: collected
                .categories
                .iter()
                .map(|_| std::cell::Cell::new(false))
                .collect(),
            selected: state.category.clone(),
            narrow: ui.available_width() < self.narrow_below,
            panel: self.id,
            collected,
        };
        let search_focus = self.id.with("search.focus");
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            state.page_open = false;
            ui.data_mut(|d| d.insert_temp(search_focus, true));
        }
        let mut response = SettingsResponse::default();
        if view.narrow {
            self.narrow(ui, state, &view, &mut build, &mut response);
        } else {
            self.wide(ui, state, &view, &mut build, &mut response);
        }
        response
    }

    fn wide(
        &self,
        ui: &mut Ui,
        state: &mut SettingsState,
        view: &View,
        build: &mut impl FnMut(&mut SettingsUi<'_>),
        response: &mut SettingsResponse,
    ) {
        let t = Tokens::of_ui(ui);
        // without a title or Close of its own the head is the window's: the search heads the sidebar
        let search_in_sidebar = !self.title_row && !self.close_button;
        if !search_in_sidebar {
            self.header(ui, state, response, true);
            ui.separator();
        }
        let side =
            (ui.available_width() * SIDEBAR_SHARE).clamp(t.space.xxl * 6.0, t.space.xxl * 10.0);
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(side, height), Layout::top_down(Align::Min), |ui| {
                ui.set_width(side);
                let mut list_height = height;
                if search_in_sidebar {
                    let top = ui.cursor().top();
                    self.search(ui, state);
                    ui.add_space(t.space.s);
                    list_height -= ui.cursor().top() - top;
                }
                self.sidebar(ui, state, view, list_height);
            });
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), height),
                Layout::top_down(Align::Min),
                |ui| self.page(ui, state, view, build),
            );
        });
    }

    fn narrow(
        &self,
        ui: &mut Ui,
        state: &mut SettingsState,
        view: &View,
        build: &mut impl FnMut(&mut SettingsUi<'_>),
        response: &mut SettingsResponse,
    ) {
        let searching = view.collected.searching();
        if state.page_open && !searching {
            let back_key =
                ui.input(|i| i.key_pressed(Key::Escape)) && ui.memory(|m| m.focused().is_none());
            let back = ui
                .horizontal(|ui| {
                    let back = ui
                        .button(format!("‹ {}", self.title))
                        .on_hover_text("Back to the list of categories (Esc)")
                        .clicked();
                    self.close(ui, response);
                    back
                })
                .inner;
            if back || back_key {
                state.page_open = false;
            }
            ui.separator();
            self.page(ui, state, view, build);
            return;
        }
        self.header(ui, state, response, false);
        ui.separator();
        if searching {
            self.page(ui, state, view, build);
            return;
        }
        ScrollArea::vertical()
            .id_salt(self.id.with("list"))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for cat in &view.collected.categories {
                    if category_card(ui, cat).clicked() {
                        state.category = Some(cat.key.clone());
                        state.page_open = true;
                    }
                }
            });
    }

    /// The title (unless [`Self::title_row`] is off), the search field and Close; `one_row` puts the field beside
    /// the title.
    fn header(
        &self,
        ui: &mut Ui,
        state: &mut SettingsState,
        response: &mut SettingsResponse,
        one_row: bool,
    ) {
        let t = Tokens::of_ui(ui);
        let title = |ui: &mut Ui| {
            ui.label(
                RichText::new(&self.title)
                    .font(t.type_scale.title.font_id())
                    .color(t.colors.title),
            );
        };
        if one_row {
            let height = ui.spacing().interact_size.y + t.space.s * 2.0;
            let size = vec2(ui.available_width(), height);
            ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_height(height);
                if self.title_row {
                    title(ui);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.close(ui, response);
                    let width = ui.available_width().min(t.space.xxl * 14.0);
                    ui.scope(|ui| {
                        ui.set_max_width(width);
                        self.search(ui, state);
                    });
                });
            });
        } else {
            if self.title_row || self.close_button {
                ui.horizontal(|ui| {
                    if self.title_row {
                        title(ui);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.close(ui, response);
                    });
                });
            }
            self.search(ui, state);
        }
    }

    fn close(&self, ui: &mut Ui, response: &mut SettingsResponse) {
        if self.close_button
            && ui
                .button("Close")
                .on_hover_text("Close the settings; every change is already applied and saved")
                .clicked()
        {
            response.close_clicked = true;
        }
    }

    /// The search field: Ctrl+F focuses it, Esc clears it.
    fn search(&self, ui: &mut Ui, state: &mut SettingsState) {
        let focus_id = self.id.with("search.focus");
        let r = ui
            .push_id(self.id.with("search"), |ui| {
                filter_field(ui, &mut state.query, "Search settings (Ctrl+F)")
            })
            .inner
            .on_hover_text(
                "Finds settings by name, description and other words in every category; Esc clears",
            );
        if ui
            .data_mut(|d| d.remove_temp::<bool>(focus_id))
            .unwrap_or(false)
        {
            r.request_focus();
        }
        let ours = r.has_focus() || r.lost_focus() || ui.memory(|m| m.focused().is_none());
        if ours && ui.input(|i| i.key_pressed(Key::Escape)) {
            state.query.clear();
        }
    }

    /// The categories: selected, changed and problem counts; with a search, the matches per category.
    fn sidebar(&self, ui: &mut Ui, state: &mut SettingsState, view: &View, height: f32) {
        let searching = view.collected.searching();
        let query = state.query.trim().to_owned();
        ListView::new(self.id.with("sidebar"))
            .max_height(height)
            .show(ui, |list| {
                for cat in &view.collected.categories {
                    let tip = match counts(cat) {
                        Some(c) => format!("{}\n{c}", cat.description),
                        None => cat.description.clone(),
                    };
                    let mut row = ListRow::new(&cat.title)
                        .selected(!searching && view.selected.as_deref() == Some(cat.key.as_str()))
                        .tooltip(tip);
                    if cat.problems > 0 {
                        row = row.lead("fix", Tone::Warn);
                    }
                    if searching {
                        row = row
                            .trail(format!("{} found", cat.matches))
                            .disabled_because(
                                (cat.matches == 0)
                                    .then(|| format!("No setting here matches “{query}”")),
                            );
                    } else if cat.changed > 0 {
                        row = row.trail(format!("{} changed", cat.changed));
                    }
                    if list.row(row).clicked() {
                        state.open(cat.key.clone());
                    }
                }
            });
    }

    /// The open category's page, or with a search the matches of every category and the fold of the rest.
    fn page(
        &self,
        ui: &mut Ui,
        state: &SettingsState,
        view: &View,
        build: &mut impl FnMut(&mut SettingsUi<'_>),
    ) {
        let t = Tokens::of_ui(ui);
        let searching = view.collected.searching();
        let page_key = if searching {
            "search".to_owned()
        } else {
            view.selected.clone().unwrap_or_default()
        };
        ScrollArea::vertical()
            .id_salt(self.id.with(("page", page_key)))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // room for a changed row's edge
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(t.space.m as i8, t.space.s as i8))
                    .show(ui, |ui| {
                        let width = ui.available_width().min(t.space.xxl * PAGE_WIDTH_MAX_XXL);
                        ui.set_width(width);
                        if !searching
                            && let Some(cat) = view
                                .collected
                                .categories
                                .iter()
                                .find(|c| Some(&c.key) == view.selected.as_ref())
                        {
                            ui.label(
                                RichText::new(&cat.title)
                                    .font(t.type_scale.heading.font_id())
                                    .color(t.colors.title),
                            );
                            hint(ui, &cat.description);
                            ui.add_space(t.space.s);
                        }
                        build(&mut SettingsUi::child(Pass::Draw { ui, view }, None, None));
                        if searching {
                            self.rest(ui, state, view);
                        }
                    });
            });
    }

    /// With a search: what was not found, and the settings it leaves out under a fold.
    fn rest(&self, ui: &mut Ui, state: &SettingsState, view: &View) {
        let query = state.query.trim();
        if view.collected.matches() == 0 {
            notice(
                ui,
                Tone::Accent,
                format!("No setting matches “{query}”. Esc clears the search."),
            );
        }
        let rest = &view.collected.unmatched;
        if rest.is_empty() {
            return;
        }
        let n = rest.len();
        let header = format!(
            "{n} setting{} not matching “{query}”",
            if n == 1 { "" } else { "s" }
        );
        let (r, _) = ve_basics::fold_rest(ui, self.id.with("rest"), header, |ui| {
            for (cat, label) in rest {
                let title = view
                    .collected
                    .categories
                    .get(*cat)
                    .map_or("", |c| c.title.as_str());
                ui.label(format!("{title} › {label}"));
            }
        });
        r.on_hover_text("The settings the search leaves out, by category; click to list them");
    }
}

/// How many rows of `cat` differ from their default and how many have a problem; `None` when neither.
fn counts(cat: &Category) -> Option<String> {
    match (cat.changed, cat.problems) {
        (0, 0) => None,
        (c, 0) => Some(format!("{c} changed")),
        (0, p) => Some(format!("{p} to fix")),
        (c, p) => Some(format!("{c} changed, {p} to fix")),
    }
}

/// A category on a phone's list: title, description, counts and a chevron; clicked to open its page.
fn category_card(ui: &mut Ui, cat: &Category) -> egui::Response {
    let t = Tokens::of_ui(ui);
    let pad = t.space.m;
    let title_h = t.type_scale.body.line_height;
    let desc_h = t.type_scale.caption.line_height;
    let height = pad * 2.0 + title_h + t.space.xs + desc_h;
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if r.hovered() {
            painter.rect_filled(rect, t.radius.m, t.colors.hover);
        }
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(t.stroke.thin, t.colors.line),
        );
        let chevron = painter.layout_no_wrap(
            "›".to_owned(),
            t.type_scale.title.font_id(),
            t.colors.text_muted,
        );
        let right = rect.right() - pad;
        painter.galley(
            pos2(
                right - chevron.size().x,
                rect.center().y - chevron.size().y * 0.5,
            ),
            chevron.clone(),
            t.colors.text_muted,
        );
        let mut text_right = right - chevron.size().x - pad;
        let counts = match (cat.changed, cat.problems) {
            (0, 0) => None,
            (c, 0) => Some((format!("{c} changed"), t.colors.text_muted)),
            (_, p) => Some((format!("{p} to fix"), Tone::Warn.ink(&t))),
        };
        if let Some((text, color)) = counts {
            let color = t.legible(color, ui.visuals().panel_fill);
            let g = painter.layout_no_wrap(text, t.type_scale.caption.font_id(), color);
            painter.galley(
                pos2(text_right - g.size().x, rect.center().y - g.size().y * 0.5),
                g.clone(),
                color,
            );
            text_right -= g.size().x + pad;
        }
        let width = (text_right - rect.left() - pad).max(0.0);
        let title = painter.layout(
            cat.title.clone(),
            t.type_scale.body.font_id(),
            t.colors.text,
            width,
        );
        let x = rect.left() + pad;
        painter.galley(pos2(x, rect.top() + pad), title, t.colors.text);
        let desc = egui::WidgetText::from(
            RichText::new(&cat.description)
                .font(t.type_scale.caption.font_id())
                .color(t.colors.text_muted),
        )
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            width,
            egui::TextStyle::Body,
        );
        ui.painter().galley(
            pos2(x, rect.top() + pad + title_h + t.space.xs),
            desc,
            t.colors.text_muted,
        );
    }
    let title = cat.title.clone();
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &title));
    let counts = counts(cat).map(|c| format!("\n{c}")).unwrap_or_default();
    r.on_hover_text(format!(
        "{}{counts}\n\nTap to open its settings",
        cat.description
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(query: &str, build: impl FnMut(&mut SettingsUi<'_>)) -> Collected {
        let mut build = build;
        let mut c = Collected {
            words: search::words(query),
            categories: Vec::new(),
            rows: HashMap::new(),
            sections: HashMap::new(),
            unmatched: Vec::new(),
        };
        build(&mut SettingsUi::child(Pass::Collect(&mut c), None, None));
        c
    }

    fn declare(s: &mut SettingsUi<'_>) {
        let mut a = 1;
        let mut b = String::from("x");
        s.category("tv", "TV", "Which TV", |s| {
            s.section("Addresses", |s| {
                s.value(
                    Setting::new("tv.addr", "Saved addresses").keywords(&["ip"]),
                    &mut b,
                    &String::from("y"),
                    |_, _| (),
                );
            });
            s.custom("tv.status", &["connected"], |_| ());
        });
        s.category("pad", "Touchpad", "Finger moves", |s| {
            s.value(
                Setting::new("pad.scale", "Move scale").problem(Some("too big")),
                &mut a,
                &1,
                |_, _| (),
            );
        });
    }

    #[test]
    fn the_first_pass_counts_changed_and_problems() {
        let c = collect("", declare);
        assert_eq!(c.categories.len(), 2);
        assert_eq!(
            c.categories[0].changed, 1,
            "the address differs from its default"
        );
        assert_eq!(c.categories[1].changed, 0);
        assert_eq!(c.categories[1].problems, 1);
        assert_eq!(
            c.matches(),
            3,
            "without a search every row and the card match"
        );
        assert!(c.unmatched.is_empty());
    }

    #[test]
    fn a_category_declared_twice_is_one_page() {
        let c = collect("", |s| {
            declare(s);
            let mut keys = String::from("j");
            s.category("pad", "Ignored title", "Ignored", |s| {
                s.section("Keys", |s| {
                    s.value(
                        Setting::new("pad.keys", "Keys"),
                        &mut keys,
                        &String::from("k"),
                        |_, _| (),
                    );
                });
            });
        });
        assert_eq!(c.categories.len(), 2, "no third category");
        let pad = &c.categories[1];
        assert_eq!(
            (pad.title.as_str(), pad.changed, pad.problems),
            ("Touchpad", 1, 1)
        );
        assert_eq!(
            c.sections[&(1, "Keys".to_owned())],
            1,
            "the section joins the page"
        );
    }

    #[test]
    fn the_search_matches_keywords_sections_and_category_titles() {
        let c = collect("ip", declare);
        assert_eq!(c.categories[0].matches, 1);
        assert_eq!(c.categories[1].matches, 0);
        assert_eq!(c.sections[&(0, "Addresses".to_owned())], 1);
        assert_eq!(c.unmatched, [(1, "Move scale".to_owned())]);
        let c = collect("touchpad", declare);
        assert_eq!(
            c.categories[1].matches, 1,
            "the category's title finds its rows"
        );
        let c = collect("connected", declare);
        assert!(
            c.rows["tv.status"].matches,
            "a card is found by its keywords"
        );
        assert_eq!(
            c.unmatched.len(),
            2,
            "cards are not listed among the settings left out"
        );
    }
}
