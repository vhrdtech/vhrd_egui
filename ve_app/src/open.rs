//! Every open widget with the desk it is on (WID-26).

use ve_frame::{FrameState, SlotId};
use ve_widget::Widget;

use crate::state::Page;
use crate::windows::MainShare;
use crate::{Grid, Hands, Shell, body, can_leave_main_window, grid};

/// An open widget: whose desk and page it is on, and where it sits.
#[derive(Clone, Copy)]
pub struct Open<'a> {
    /// The key of the owner whose desk it is on ([`Shell::show_owner`]); `""` for the desk of no owner.
    pub owner: &'a str,
    /// The page it is on ([`Shell::page`]).
    pub page: &'a str,
    /// What tells it from every other open widget.
    pub tile: TileKey,
    /// Its number on that page: a widget opened there later gets another.
    pub slot: SlotId,
    /// The widget.
    pub widget: &'a dyn Widget,
    /// Its frame, which says where it is on the screen now ([`FrameState::place`]).
    pub frame: &'a FrameState,
}

/// Which tile is meant, among those of every desk of the process: it stays the same while the widget is open, also when it
/// moves to another OS window of its desk (WID-27).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileKey {
    /// The desk. One laid out anew, whose slots count from the start again, is another.
    pub(crate) desk: u64,
    /// The widget's number there.
    pub slot: SlotId,
}

fn drawn_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::new(("ve_app::drawn", ctx.viewport_id()))
}

/// Notes whose tile is drawn now.
pub(crate) fn note_drawn(ctx: &egui::Context, tile: TileKey) {
    let id = drawn_id(ctx);
    ctx.data_mut(|data| data.insert_temp(id, tile));
}

/// The tile whose widget is being drawn in `ctx`, or was last: for a widget to ask in its `ui`.
pub fn drawn_tile(ctx: &egui::Context) -> Option<TileKey> {
    let id = drawn_id(ctx);
    ctx.data(|data| data.get_temp(id))
}

impl Shell {
    /// Every open widget of every owner and page, in the order of [`Self::widgets`]. One in an OS window that runs by itself
    /// is not among them: [`drawn_tile`] tells it there, and [`Self::grids`] has its number.
    pub fn open_widgets(&self) -> impl Iterator<Item = Open<'_>> {
        self.state.desks.0.iter().flat_map(|(owner, pages)| {
            pages.iter().flat_map(move |(page, desk)| {
                desk.widgets.iter().map(move |slot| Open {
                    owner,
                    page,
                    tile: TileKey {
                        desk: desk.serial,
                        slot: slot.id,
                    },
                    slot: slot.id,
                    widget: slot.widget.as_ref(),
                    frame: &slot.frame,
                })
            })
        })
    }

    /// The desks shown so far, each as its owner's key and its page, for [`Self::grids`].
    pub fn desks(&self) -> impl Iterator<Item = (&str, &str)> {
        let desks = self.state.desks.0.iter();
        desks.flat_map(|(owner, pages)| {
            pages
                .keys()
                .map(move |page| (owner.as_str(), page.as_str()))
        })
    }

    /// What tells the tile `slot` of the desk of `owner` on `page` from every other; `None` for a desk never shown.
    pub fn tile(&self, owner: &str, page: &str, slot: SlotId) -> Option<TileKey> {
        let desk = self.state.desks.get(owner, page)?.serial;
        Some(TileKey { desk, slot })
    }

    /// The tiles of the desk of `owner` on `page` as they are now, per OS window, the main one first (WID-27); none for a
    /// desk never shown. Change them and hand them to [`Self::set_grids`]. An OS window that runs by itself
    /// ([`Self::in_window`]) told its tiles at most a second ago, while it draws.
    pub fn grids(&self, owner: &str, page: &str) -> Vec<Grid> {
        self.state
            .desks
            .get(owner, page)
            .map_or_else(Vec::new, grid::read)
    }

    /// Gives the desk of `owner` on `page` the tiles of `grids` (from [`Self::grids`]) as one change: moved and resized
    /// tiles, other tabs, widgets in OS windows of their own and back. Every widget stays the one it was.
    ///
    /// One that `grids` does not name stays in its window, as a tab; one that closed since is left out, and of one named
    /// twice the first place counts. A window number nobody has opens that window; one left without widgets closes. OS
    /// windows that run by themselves follow in their next frame.
    ///
    /// # Errors
    ///
    /// Why a widget cannot leave the main window ([`can_leave_main_window`]). Nothing changed then.
    pub fn set_grids(&mut self, owner: &str, page: &str, grids: Vec<Grid>) -> Result<(), String> {
        let page = Page {
            owner: owner.to_owned(),
            id: page.to_owned(),
            title: String::new(),
        };
        let Some(desk) = self.state.desks.get_mut(&page) else {
            return Ok(());
        };
        let places = grid::places(&grids);
        let leaving = desk.slots().filter(|s| {
            places
                .get(&s.id)
                .is_some_and(|place| !place.viewport.is_main())
        });
        for slot in leaving {
            can_leave_main_window(slot.widget.as_ref())?;
        }
        if desk.share.is_none() {
            // Their trees, for the tiles they get now.
            for grid in grids
                .iter()
                .filter(|g| !g.window.is_main() && g.root.is_some())
            {
                body::tree_in(
                    &mut desk.extra,
                    &page,
                    self.layouts.scope.as_deref(),
                    grid.window,
                );
            }
        }
        MainShare::set(desk, grids);
        Ok(())
    }

    /// What the person does on the desk of `owner` on `page` now, in any of its windows: an app that moves tiles by itself
    /// waits meanwhile (WID-27).
    pub fn hands(&self, owner: &str, page: &str) -> Hands {
        let Some(desk) = self.state.desks.get(owner, page) else {
            return Hands::default();
        };
        let others = desk.share.as_ref().map(MainShare::hands);
        let is_shown = self.page.owner == owner && self.page.id == page;
        let main = if is_shown {
            self.hands
        } else {
            Hands::default()
        };
        main.or(others.unwrap_or_default())
    }
}
