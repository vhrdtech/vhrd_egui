//! What a board says to a person.

use ve_board::{BlockId, Deed, Did, Editor, Extent, KindId, Note, Place, Refusal, Repair};
use ve_i18n::t;

/// The name of a kind: its title, or what the file calls it.
pub(crate) fn kind_name<D: Clone + PartialEq>(editor: &Editor<D>, kind: &KindId) -> String {
    editor
        .kinds()
        .get(kind)
        .map_or_else(|| kind.to_string(), |k| k.title().to_owned())
}

/// The name of a block: that of its kind.
pub(crate) fn block_name<D: Clone + PartialEq>(editor: &Editor<D>, id: &BlockId) -> String {
    editor
        .board()
        .block(id)
        .map_or_else(|| id.to_string(), |b| kind_name(editor, b.kind))
}

pub(crate) fn extent(extent: Extent) -> String {
    match extent {
        Extent::Cells(s) => t!("size-cells", w = s.w, h = s.h),
        Extent::Points(s) => t!("size-points", w = s.w.0, h = s.h.0),
    }
}

/// A block for a screen reader: what, where, how large.
pub(crate) fn block(name: &str, at: Place, locked: bool) -> String {
    let place = match at {
        Place::Cells(a) => {
            t!(
                "place-cells",
                name = name,
                x = a.x + 1,
                y = a.y + 1,
                size = extent(Extent::Cells(a.span()))
            )
        }
        Place::Points(f) => {
            t!(
                "place-points",
                name = name,
                x = f.x.0,
                y = f.y.0,
                size = extent(Extent::Points(f.size()))
            )
        }
    };
    if locked {
        t!("place-locked", place = place)
    } else {
        place
    }
}

pub(crate) fn note<D: Clone + PartialEq>(editor: &Editor<D>, note: &Note) -> String {
    let name = |id: &BlockId| block_name(editor, id);
    match note {
        Note::Traded(id) => t!("note-traded", name = name(id)),
        Note::Shrunk(id) => t!("note-shrunk", name = name(id)),
        Note::GaveWay(id) => t!("note-gave-way", name = name(id)),
        Note::HeldBy(id) => t!("note-held", name = name(id)),
        Note::Elsewhere => t!("note-elsewhere"),
        Note::Least(least) => t!("note-least", size = extent(*least)),
        Note::AtEdge => t!("note-edge"),
    }
}

/// The notes in one line, the ones that stop the hand first.
pub(crate) fn notes<D: Clone + PartialEq>(editor: &Editor<D>, notes: &[Note]) -> Option<String> {
    let is_stop = |n: &&Note| matches!(n, Note::HeldBy(_) | Note::Least(_) | Note::AtEdge);
    notes
        .iter()
        .find(is_stop)
        .or(notes.first())
        .map(|n| note(editor, n))
}

pub(crate) fn refusal<D: Clone + PartialEq>(editor: &Editor<D>, refusal: &Refusal) -> String {
    match refusal {
        Refusal::NoBlock(id) => t!("refused-no-block", id = id.as_str()),
        Refusal::UnknownKind(kind) => t!("refused-unknown", kind = kind.as_str()),
        Refusal::IdTaken(id) => t!("refused-taken", id = id.as_str()),
        Refusal::Locked(id) => t!("refused-locked", name = block_name(editor, id)),
        Refusal::OtherBoard => t!("refused-other-board"),
        Refusal::Full { max } => t!("refused-full", max = *max),
        Refusal::NoFurther => t!("note-edge"),
    }
}

/// What an undo step takes back, in a few words.
pub(crate) fn deed<D: Clone + PartialEq>(editor: &Editor<D>, deed: &Deed) -> String {
    let name = deed
        .kind
        .as_ref()
        .map_or_else(String::new, |k| kind_name(editor, k));
    match deed.did {
        Did::Add => t!("did-add", name = name),
        Did::Remove => t!("did-remove", name = name),
        Did::Move => t!("did-move", name = name),
        Did::Stretch => t!("did-stretch", name = name),
        Did::SetData => t!("did-set", name = name),
        Did::Lock => t!("did-lock", name = name),
        Did::Unlock => t!("did-unlock", name = name),
        Did::SetLayer => t!("did-layer", name = name),
        Did::FillGaps => t!("did-fill"),
        Did::SetPage => t!("did-page"),
        Did::Revert => t!("did-revert"),
    }
}

/// What was put right in a board when it was opened, as a sentence for the person: an app shows one for each of the
/// repairs [`Editor::open`] gives back.
pub fn repair_text(repair: &Repair) -> String {
    match repair {
        Repair::Renamed { was, id } => t!("repair-renamed", was = was.as_str(), id = id.as_str()),
        Repair::Placed { id, .. } => t!("repair-placed", id = id.as_str()),
        Repair::Columns { from, to } => t!("repair-columns", from = *from, to = *to),
        Repair::Row { from, to } => t!("repair-row", from = from.0, to = to.0),
        Repair::Page { to, .. } => t!("repair-page", size = extent(Extent::Points(*to))),
    }
}
