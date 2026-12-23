//! Every open widget with the desk it is on (WID-26).

use ve_frame::{FrameState, SlotId};
use ve_widget::Widget;

use crate::Shell;

/// An open widget: whose desk and page it is on, and where it sits.
#[derive(Clone, Copy)]
pub struct Open<'a> {
    /// The key of the owner whose desk it is on ([`Shell::show_owner`]); `""` for the desk of no owner.
    pub owner: &'a str,
    /// The page it is on ([`Shell::page`]).
    pub page: &'a str,
    /// Its number on that page: a widget opened there later gets another.
    pub slot: SlotId,
    /// The widget.
    pub widget: &'a dyn Widget,
    /// Its frame, which says where it is on the screen now ([`FrameState::place`]).
    pub frame: &'a FrameState,
}

impl Shell {
    /// Every open widget of every owner and page, in the order of [`Self::widgets`].
    pub fn open_widgets(&self) -> impl Iterator<Item = Open<'_>> {
        self.state.desks.0.iter().flat_map(|(owner, pages)| {
            pages.iter().flat_map(move |(page, desk)| {
                desk.widgets.iter().map(move |slot| Open {
                    owner,
                    page,
                    slot: slot.id,
                    widget: slot.widget.as_ref(),
                    frame: &slot.frame,
                })
            })
        })
    }
}
