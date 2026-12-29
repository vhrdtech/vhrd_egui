//! The command palette (CHR-19, chrome piece K7, app-chrome.md section F1): one search over the app's commands
//! and its own lists (pages, tracks), shown in groups with icons, where each lives and its keys.
//!
//! It opens in place from the top bar's field: the field turns into the palette's input and the sheet drops
//! below it with a fade, over a scrim that leaves the bar clear. It goes through egui's modal layer, so nothing
//! under it takes the pointer or the keys while it is open.
//!
//! ```ignore
//! let top = TopBar::new(&brand, &settings).menus(&mut actions).show(ui);
//! for fired in actions.take_fired() {
//!     if fired.id == PALETTE_ACTION { palette.toggle(top.palette_anchor()); }
//! }
//! let out = CommandPalette::new()
//!     .actions(&mut actions) // Enter fires the action with `Source::Palette`
//!     .group(Group::new("Tracks", '#').item(Item::new("t1", "phase current").detail("dev0 · motor")))
//!     .show(ctx, &mut palette); // every frame; draws nothing while closed
//! if let Some(Picked::Item { group, id }) = out.picked { open(group, id); }
//! ```
//!
//! Typing filters and marks the matched letters (`ve_basics::actions::find`, `match_query`); a group's prefix
//! (`>` commands, then the app's, such as `@` pages and `#` tracks) narrows to that group. Up and Down move the
//! selection, Page Up and Page Down by a screen, Enter runs, Tab fills the selected title in, Escape closes and
//! gives the keyboard back to what opened it. A disabled entry stays in the list in `off`, with its reason
//! beside it and in the footer while selected. At most [`ROWS_SHOWN_MAX`] rows show; the rest scroll.

mod draw;
mod gallery;
mod results;

pub use gallery::PaletteGallery;

use egui::{Context, Id, Key, Modifiers, Rect, Response, Ui, pos2, vec2};
use ve_basics::actions::{Actions, Refused, Source};

use crate::Tokens;
use crate::icons::Icon;
use crate::topbar::TopBarOutput;
use results::{Row, Section, Target};

/// The commands' group heading.
pub const COMMANDS: &str = "Commands";
/// The prefix that narrows the list to the commands.
pub const COMMANDS_PREFIX: char = '>';
/// The sheet's width, points (app-chrome.md F1); narrower windows get the window's width less a margin.
pub const PALETTE_WIDTH: f32 = 640.0;
/// Rows shown at once; the rest scroll.
pub const ROWS_SHOWN_MAX: usize = 12;
/// Results kept per group.
pub const RESULTS_MAX: usize = 200;
/// The input's placeholder when no group of the app's own is given.
pub const INPUT_HINT: &str = "Search commands";
/// The input's accessible label: the top bar field's, whose place it takes.
pub const INPUT_LABEL: &str = crate::topbar::FIELD_LABEL;

/// Where the palette opens: the rectangle of what opened it, and where focus returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// What opened it: the top bar's field, a button.
    pub rect: Rect,
    /// Gets the keyboard focus back when the palette closes.
    pub focus: Option<Id>,
    /// The scrim covers the window from here down, so the top bar above stays clear.
    pub scrim_top: f32,
    /// The input takes `rect` itself (the top bar's field, form C); otherwise it heads the sheet below `rect`.
    pub in_place: bool,
}

impl Anchor {
    /// The palette under a button: the sheet below it, the scrim over the whole window.
    pub fn below(r: &Response) -> Self {
        Self {
            rect: r.rect,
            focus: Some(r.id),
            scrim_top: r.ctx.content_rect().top(),
            in_place: false,
        }
    }

    /// The palette in place of a field: its input over the field, the scrim from `scrim_top` down.
    pub fn field(r: &Response, scrim_top: f32) -> Self {
        Self {
            rect: r.rect,
            focus: Some(r.id),
            scrim_top,
            in_place: true,
        }
    }

    /// The palette at the top of the window, centred, when nothing on screen opened it.
    pub fn window(ctx: &Context) -> Self {
        let screen = ctx.content_rect();
        let top = screen.top() + Tokens::of(ctx, ctx.theme()).space.xxl;
        Self {
            rect: Rect::from_center_size(pos2(screen.center().x, top), vec2(0.0, 0.0)),
            focus: None,
            scrim_top: screen.top(),
            in_place: false,
        }
    }
}

impl TopBarOutput {
    /// Where the palette opens from this bar: in place of its field, under its search button when the field is
    /// folded, else at the top of the window with the bar left clear.
    pub fn palette_anchor(&self) -> Anchor {
        let bottom = self.response.rect.bottom();
        match &self.palette_from {
            Some((r, true)) => Anchor::field(r, bottom),
            Some((r, false)) => Anchor {
                scrim_top: bottom,
                ..Anchor::below(r)
            },
            None => Anchor {
                scrim_top: bottom,
                ..Anchor::window(&self.response.ctx)
            },
        }
    }
}

/// One entry of an app's group.
#[derive(Clone, Debug)]
pub struct Item<'a> {
    id: &'a str,
    title: &'a str,
    detail: &'a str,
    also: &'a str,
    icon: Option<Icon>,
    keys: &'a [&'a str],
    disabled: Option<&'a str>,
    help: &'a str,
}

impl<'a> Item<'a> {
    /// An entry the app knows by `id`, listed and searched by `title`.
    pub fn new(id: &'a str, title: &'a str) -> Self {
        Self {
            id,
            title,
            detail: "",
            also: "",
            icon: None,
            keys: &[],
            disabled: None,
            help: "",
        }
    }

    /// Where it lives, after the title in muted text (`dev0 · motor`).
    pub fn detail(mut self, detail: &'a str) -> Self {
        self.detail = detail;
        self
    }

    /// What else finds the item, though the row does not mark it: an id or a date. Unlike the title, a word of the query
    /// has to stand in it as a whole (`0c56` in `run-0c56751e`); such items come after those the title alone finds.
    pub fn also(mut self, also: &'a str) -> Self {
        self.also = also;
        self
    }

    /// The icon in the row's icon column.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Key chips at the row's right end, one per key (`["Ctrl", "1"]`).
    pub fn keys(mut self, keys: &'a [&'a str]) -> Self {
        self.keys = keys;
        self
    }

    /// It cannot be opened now: the reason says why and what would allow it.
    pub fn disabled_because(mut self, reason: &'a str) -> Self {
        self.disabled = Some(reason);
        self
    }

    /// The row's tooltip.
    pub fn help(mut self, help: &'a str) -> Self {
        self.help = help;
        self
    }
}

/// A group of the app's own entries beside the commands: pages, tracks, files.
#[derive(Clone, Debug)]
pub struct Group<'a> {
    title: &'a str,
    prefix: Option<char>,
    items: Vec<Item<'a>>,
}

impl<'a> Group<'a> {
    /// A group headed `title` that `prefix` narrows to (`@` pages, `#` tracks).
    pub fn new(title: &'a str, prefix: char) -> Self {
        Self {
            title,
            prefix: Some(prefix),
            items: Vec::new(),
        }
    }

    /// A group with no prefix of its own.
    pub fn unprefixed(title: &'a str) -> Self {
        Self {
            title,
            prefix: None,
            items: Vec::new(),
        }
    }

    /// Adds an entry; entries that score the same keep this order.
    pub fn item(mut self, item: Item<'a>) -> Self {
        self.items.push(item);
        self
    }

    /// Adds entries.
    pub fn items(mut self, items: impl IntoIterator<Item = Item<'a>>) -> Self {
        self.items.extend(items);
        self
    }
}

/// What the palette ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// This action fired (with `Source::Palette`); the app takes it with `Actions::take_fired` as any other.
    Action(&'static str),
    /// An entry of an app's group: the group's title and the entry's id.
    Item {
        /// The group's title.
        group: String,
        /// The entry's id.
        id: String,
    },
}

/// What happened in the palette this frame.
#[derive(Debug, Default)]
pub struct PaletteOutput {
    /// What ran; the palette closed after it (the inline sheet stays).
    pub picked: Option<Picked>,
    /// Actions picked but refused (disabled); the palette stays open with the reason in its footer.
    pub refused: Vec<Refused>,
    /// It closed this frame: Escape, a click outside, or a pick.
    pub closed: bool,
}

/// The palette's state, kept by the app between frames.
#[derive(Clone, Debug, Default)]
pub struct PaletteState {
    open: bool,
    query: String,
    selected: usize,
    anchor: Option<Anchor>,
    focus_input: bool,
    scroll: bool,
    /// Gets the focus once the palette's modal layer is gone, the frame after it closed from the keyboard.
    focus_back: Option<Id>,
}

impl PaletteState {
    /// Opens the palette at `anchor` with an empty query.
    pub fn open(&mut self, anchor: Anchor) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.anchor = Some(anchor);
        self.focus_input = true;
        self.scroll = true;
    }

    /// Closes it; [`CommandPalette::show`] gives the focus back to the anchor's widget.
    pub fn close(&mut self) {
        if self.open {
            // egui keeps the modal layer through the next frame, which would take the focus away again.
            self.focus_back = self.anchor.and_then(|a| a.focus);
        }
        self.open = false;
    }

    /// Opens it at `anchor`, or closes it when open: what the palette's action (Ctrl K) does.
    pub fn toggle(&mut self, anchor: Anchor) {
        if self.open {
            self.close();
        } else {
            self.open(anchor);
        }
    }

    /// Whether it is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The query as typed, prefix included.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Puts `query` in the input and selects the first result.
    pub fn set_query(&mut self, query: &str) {
        query.clone_into(&mut self.query);
        self.selected = 0;
        self.scroll = true;
    }
}

/// The palette, built each frame and shown with [`CommandPalette::show`] (over the window) or
/// [`CommandPalette::show_inline`] (in the layout, for galleries and pictures).
pub struct CommandPalette<'a> {
    id: Id,
    actions: Option<&'a mut Actions>,
    groups: Vec<Group<'a>>,
}

impl Default for CommandPalette<'_> {
    fn default() -> Self {
        Self {
            id: Id::unique("ve_theme::command_palette"),
            actions: None,
            groups: Vec::new(),
        }
    }
}

impl<'a> CommandPalette<'a> {
    /// A palette with nothing to list yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Tells this palette apart from another one the app shows (each keeps its own fade, input and scroll).
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id = Id::unique("ve_theme::command_palette").with(salt);
        self
    }

    /// The commands: the registry's actions, searched by title and id; Enter fires the selected one.
    pub fn actions(mut self, actions: &'a mut Actions) -> Self {
        self.actions = Some(actions);
        self
    }

    /// A group of the app's own after the commands; groups list in the order added.
    pub fn group(mut self, group: Group<'a>) -> Self {
        self.groups.push(group);
        self
    }

    /// Groups of the app's own, in this order after those added before.
    pub fn groups(mut self, groups: impl IntoIterator<Item = Group<'a>>) -> Self {
        self.groups.extend(groups);
        self
    }

    /// Shows the palette over the window when `state` is open, through egui's modal layer; call it every frame
    /// (closed, it only keeps its fade in step).
    pub fn show(mut self, ctx: &Context, state: &mut PaletteState) -> PaletteOutput {
        let id = self.id;
        // the sheet comes in over the panel time (THM-23), slowed in slow motion
        let m = crate::motion::Motion::of_ctx(ctx);
        let fade = ctx.animate_bool_with_time_and_easing(
            id.with("fade"),
            state.open,
            m.panel_secs,
            m.easing.function(),
        );
        let mut out = PaletteOutput::default();
        if !state.open {
            if let Some(focus) = state.focus_back.take() {
                ctx.memory_mut(|m| m.request_focus(focus));
            }
            return out;
        }
        let anchor = *state.anchor.get_or_insert_with(|| Anchor::window(ctx));
        let tokens = Tokens::of(ctx, ctx.theme());
        let area = egui::Area::new(id)
            .kind(egui::UiKind::Modal)
            .order(egui::Order::Foreground)
            .fixed_pos(ctx.content_rect().min)
            .interactable(true);
        let layer = area.layer();
        ctx.memory_mut(|m| m.set_modal_layer(layer));
        let start = ctx.graphics_mut(|g| g.entry(layer).next_idx());
        area.show(ctx, |ui| {
            ui.multiply_opacity(fade);
            let mut sheet = Sheet::new(ui, &tokens, id, &self, state, Some(anchor), fade);
            sheet.backdrop(ui, &mut out);
            sheet.run(ui, &mut self, state, &mut out);
        });
        if out.closed {
            // The frame it closes in shows the window as it is under the palette. What the palette painted
            // before it knew is taken back: the scrim without its sheet flashed over the whole window.
            ctx.graphics_mut(|g| {
                let list = g.entry(layer);
                for i in start.0..list.next_idx().0 {
                    list.reset_shape(egui::layers::ShapeIdx(i));
                }
            });
            state.close();
            // A click closed it: the pointer is the user's tool, and the focus back would ring the field.
            if ctx.input(|i| i.pointer.any_click()) {
                state.focus_back = None;
            }
            ctx.request_repaint();
        }
        out
    }

    /// Shows the sheet in the layout, at the `Ui`'s width up to [`PALETTE_WIDTH`]: the input at its top, always
    /// open, keys only while the input has the focus. For galleries and pictures; apps use
    /// [`CommandPalette::show`].
    pub fn show_inline(mut self, ui: &mut Ui, state: &mut PaletteState) -> PaletteOutput {
        let id = ui.make_persistent_id(self.id.with("inline"));
        let tokens = Tokens::of_ui(ui);
        let mut out = PaletteOutput::default();
        let mut sheet = Sheet::new(ui, &tokens, id, &self, state, None, 1.0);
        ui.allocate_rect(sheet.rect, egui::Sense::hover());
        sheet.run(ui, &mut self, state, &mut out);
        out
    }
}

/// One frame of the palette: its rows for the query and where each part goes.
struct Sheet {
    tokens: std::sync::Arc<Tokens>,
    id: Id,
    sections: Vec<Section>,
    /// The whole sheet.
    rect: Rect,
    /// The input: the anchor's field in place, or the sheet's top row.
    input: Rect,
    in_place: bool,
    scrim: Option<Rect>,
    /// The prefixes the prefix line names, with the group each narrows to.
    prefixes: Vec<(char, String)>,
}

impl Sheet {
    fn new(
        ui: &Ui,
        tokens: &std::sync::Arc<Tokens>,
        id: Id,
        palette: &CommandPalette<'_>,
        state: &mut PaletteState,
        anchor: Option<Anchor>,
        fade: f32,
    ) -> Self {
        let t = tokens;
        let sections = results::sections(
            ui.ctx(),
            palette.actions.as_deref(),
            &palette.groups,
            &state.query,
        );
        let in_place = anchor.is_some_and(|a| a.in_place);
        let prefixes = draw::prefixes(palette.actions.is_some(), &palette.groups);
        let height = draw::sheet_height(t, &sections, !in_place, prefixes.len() >= 2);
        let (rect, input, scrim) = match anchor {
            Some(a) => {
                let screen = ui.ctx().content_rect();
                let margin = t.space.l;
                let w = PALETTE_WIDTH.min(screen.width() - 2.0 * margin).max(0.0);
                let x = (a.rect.center().x - w / 2.0).clamp(
                    screen.left() + margin,
                    (screen.right() - margin - w).max(0.0),
                );
                // The sheet drops into place as it fades in.
                let top = a.rect.bottom() + t.space.s - (1.0 - fade) * t.space.m;
                let rect = Rect::from_min_size(pos2(x, top), vec2(w, height));
                let input = if in_place {
                    a.rect
                } else {
                    draw::input_row(t, rect)
                };
                let scrim = Rect::from_min_max(pos2(screen.left(), a.scrim_top), screen.max);
                (rect, input, Some(scrim))
            }
            None => {
                let w = ui.available_width().min(PALETTE_WIDTH);
                let rect = Rect::from_min_size(ui.cursor().min, vec2(w, height));
                (rect, draw::input_row(t, rect), None)
            }
        };
        Self {
            tokens: tokens.clone(),
            id,
            sections,
            rect,
            input,
            in_place,
            scrim,
            prefixes,
        }
    }

    fn rows(&self) -> impl Iterator<Item = &Row> {
        self.sections.iter().flat_map(|s| &s.rows)
    }

    fn row_count(&self) -> usize {
        self.sections.iter().map(|s| s.rows.len()).sum()
    }

    /// The scrim and the click outside that closes; a click on the sheet itself does not.
    fn backdrop(&self, ui: &mut Ui, out: &mut PaletteOutput) {
        let screen = ui.ctx().content_rect();
        if let Some(scrim) = self.scrim {
            ui.painter()
                .rect_filled(scrim, 0.0, self.tokens.colors.scrim);
        }
        let r = ui.interact(screen, self.id.with("backdrop"), egui::Sense::click());
        ui.interact(self.rect, self.id.with("sheet"), egui::Sense::click());
        ui.interact(
            self.input,
            self.id.with("input-ground"),
            egui::Sense::click(),
        );
        if r.clicked() {
            out.closed = true;
        }
    }

    /// Keys, input, rows and footer.
    fn run(
        &mut self,
        ui: &mut Ui,
        palette: &mut CommandPalette<'_>,
        state: &mut PaletteState,
        out: &mut PaletteOutput,
    ) {
        let modal = self.scrim.is_some();
        let input_id = self.id.with("query");
        let keys_ours = modal || ui.memory(|m| m.has_focus(input_id));
        if keys_ours {
            self.keys(ui, palette, state, out, modal);
        }
        if out.closed {
            return;
        }
        draw::ground(ui, &self.tokens, self.rect);
        let before = state.query.clone();
        let input = draw::input(ui, &self.tokens, self, input_id, &palette.groups, state);
        // Only when the input lacks the focus: each request interrupts the input method, whose answer on
        // Wayland is input that paints the next frame, so asking every frame repaints without end (CHR-26).
        let wants_focus = (modal && !out.closed) || std::mem::take(&mut state.focus_input);
        if wants_focus && !input.has_focus() {
            input.request_focus();
        }
        if state.query != before {
            // The sheet's height follows the new rows from the next frame on.
            ui.ctx().request_repaint();
            state.selected = 0;
            state.scroll = true;
            self.sections = results::sections(
                ui.ctx(),
                palette.actions.as_deref(),
                &palette.groups,
                &state.query,
            );
        }
        state.selected = state.selected.min(self.row_count().saturating_sub(1));
        let clicked = draw::list(ui, &self.tokens, self, state);
        if let Some(at) = clicked {
            state.selected = at;
            self.run_selected(palette, state, out, modal);
        }
        let selected = self.rows().nth(state.selected);
        draw::footer(ui, &self.tokens, self, selected);
    }

    /// The palette's keys, taken before the input sees them.
    fn keys(
        &self,
        ui: &mut Ui,
        palette: &mut CommandPalette<'_>,
        state: &mut PaletteState,
        out: &mut PaletteOutput,
        modal: bool,
    ) {
        let n = self.row_count();
        let take = |ui: &mut Ui, key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let last = n.saturating_sub(1);
        let mut moved = true;
        if take(ui, Key::ArrowDown) {
            state.selected = (state.selected + 1).min(last);
        } else if take(ui, Key::ArrowUp) {
            state.selected = state.selected.saturating_sub(1);
        } else if take(ui, Key::PageDown) {
            state.selected = (state.selected + ROWS_SHOWN_MAX).min(last);
        } else if take(ui, Key::PageUp) {
            state.selected = state.selected.saturating_sub(ROWS_SHOWN_MAX);
        } else {
            moved = false;
        }
        state.scroll |= moved;
        if take(ui, Key::Tab)
            && let Some(row) = self.rows().nth(state.selected)
        {
            let (only, _) =
                results::split_prefix(&state.query, palette.actions.is_some(), &palette.groups);
            let prefix: String = only.map_or(String::new(), |_| {
                state.query.chars().take(1).chain([' ']).collect()
            });
            state.query = format!("{prefix}{}", row.title);
            state.scroll = true;
            set_cursor_end(ui, self.id.with("query"), &state.query);
        }
        if take(ui, Key::Enter) {
            self.run_selected(palette, state, out, modal);
        }
        if modal && take(ui, Key::Escape) {
            out.closed = true;
        }
    }

    /// Runs the selected row: fires its action or reports its item; a disabled one is refused.
    fn run_selected(
        &self,
        palette: &mut CommandPalette<'_>,
        state: &PaletteState,
        out: &mut PaletteOutput,
        modal: bool,
    ) {
        let Some(row) = self.rows().nth(state.selected) else {
            return;
        };
        match row.target {
            Target::Action(id) => {
                let Some(actions) = palette.actions.as_deref_mut() else {
                    return;
                };
                match actions.trigger(id, Source::Palette) {
                    Ok(()) => out.picked = Some(Picked::Action(id)),
                    Err(e) => out.refused.push(e),
                }
            }
            Target::Item(gi, ii) => {
                if row.disabled.is_some() {
                    return;
                }
                let (Some(g), Some(item)) = (
                    palette.groups.get(gi),
                    palette.groups.get(gi).and_then(|g| g.items.get(ii)),
                ) else {
                    return;
                };
                out.picked = Some(Picked::Item {
                    group: g.title.to_owned(),
                    id: item.id.to_owned(),
                });
            }
        }
        if out.picked.is_some() && modal {
            out.closed = true;
        }
    }
}

/// Puts the input's text cursor after `text`, as after typing it.
fn set_cursor_end(ui: &Ui, id: Id, text: &str) {
    let end = egui::text::CCursor::new(text.chars().count());
    let mut st = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    st.cursor
        .set_char_range(Some(egui::text::CCursorRange::one(end)));
    st.store(ui.ctx(), id);
}
