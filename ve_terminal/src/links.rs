//! Links in the text: web addresses, hyperlinks the program marked (OSC 8), and the app's own, drawn as chips (TERM-4).

use std::ops::Range;

use alacritty_terminal::grid::Row as GridRow;
use alacritty_terminal::term::cell;

use crate::model::Access;
use crate::snapshot::Row;

/// Most bytes of a link's address; a longer one stays plain text.
pub const URI_MAX: usize = 2048;
/// Most characters of a name inside a link's text (`sw:12/a-name`); a longer one ends the link there.
pub const NAME_MAX: usize = 64;

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// A whole `http` or `https` address, shown before it is opened.
    Web(String),
    /// Something of the app: `12` for `sw:12`, `sw:12/a-name` and `scopewright:12`.
    App(String),
}

/// A link in a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkSpan {
    /// The columns it covers.
    pub columns: Range<u16>,
    /// Where it leads.
    pub target: Target,
}

/// What the app says about one of its own links.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    /// The target's name now, drawn over the link's cells and cut to them.
    pub name: String,
    /// What the target is and what a click does.
    pub tooltip: String,
    /// The target no longer exists: the chip is grey and a click does nothing.
    pub is_gone: bool,
    /// The target is highlighted elsewhere in the app: the chip lights up with it.
    pub is_lit: bool,
}

/// The app's names for its own links.
pub trait Links {
    /// The chip for `target`, the part after the scheme; `None` leaves plain text.
    fn chip(&self, target: &str) -> Option<Chip>;
}

/// No links of the app's own.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLinks;

impl Links for NoLinks {
    fn chip(&self, _target: &str) -> Option<Chip> {
        None
    }
}

/// What the pointer does on a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkUse {
    /// The link.
    pub target: Target,
    /// Whether it was clicked; otherwise the pointer is over it.
    pub is_clicked: bool,
}

/// The links of `row`, from left to right, none over another. `cells` holds the program's own hyperlinks, which go
/// before links found in the text.
// TODO(TERM-4): http and https addresses, `short:` links in the text, and OSC 8 with an allowed scheme.
pub(crate) fn find(row: &Row, cells: &GridRow<cell::Cell>, access: Access) -> Vec<LinkSpan> {
    let _ = (row, cells, access);
    Vec::new()
}
