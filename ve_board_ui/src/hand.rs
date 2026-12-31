//! A block in the hand: from the press to the drop.

use egui::{CursorIcon, Pos2, Rect, Vec2};
use ve_board::{
    Area, BlockId, Board, Cell, Change, Editor, End, Frame, Geometry, Guide, Note, Place, Pt,
    Refusal, Sides, Snapped, Spot,
};

/// A block being dragged or stretched.
#[derive(Clone, Debug)]
pub(crate) struct Drag {
    pub(crate) id: BlockId,
    /// The sides pulled; `None` while the block moves as a whole.
    pub(crate) sides: Option<Sides>,
    /// Where the pointer took hold, from the top left of the board.
    from: Vec2,
    /// Where the block was then.
    base: Place,
    /// How far the pointer is from there.
    pub(crate) by: Vec2,
    /// The board as it was: a drag does not outlive another change.
    revision: u64,
    asked: Option<Place>,
    pub(crate) preview: Option<Preview>,
}

/// What letting go would do now.
#[derive(Clone, Debug)]
pub(crate) struct Preview {
    /// The place of every block, in the board's order.
    pub(crate) places: Vec<Place>,
    pub(crate) notes: Vec<Note>,
    pub(crate) guides: Vec<Guide>,
    pub(crate) refused: Option<Refusal>,
}

impl Drag {
    pub(crate) fn new(
        id: BlockId,
        sides: Option<Sides>,
        from: Vec2,
        base: Place,
        revision: u64,
    ) -> Self {
        Self {
            id,
            sides,
            from,
            base,
            by: Vec2::ZERO,
            revision,
            asked: None,
            preview: None,
        }
    }

    /// Whether the board is still the one it began on.
    pub(crate) fn is_on(&self, revision: u64) -> bool {
        self.revision == revision
    }

    /// Follows the pointer to `at`, from the top left of the board. `reach` is how near lines pull, `None` for not at all.
    pub(crate) fn follow<D: Clone + PartialEq>(
        &mut self,
        editor: &Editor<D>,
        geometry: &Geometry,
        at: Vec2,
        reach: Option<Pt>,
    ) {
        self.by = at - self.from;
        let (place, guides) = match (self.base, editor.board()) {
            (Place::Cells(base), _) => {
                let (dx, dy) = geometry.cells_in(self.by.x, self.by.y);
                let place = match self.sides {
                    None => Area {
                        x: base.x.saturating_add_signed(dx),
                        y: base.y.saturating_add_signed(dy),
                        ..base
                    },
                    Some(sides) => base.pulled(sides, dx, dy),
                };
                (Place::Cells(place), Vec::new())
            }
            (Place::Points(base), board) => {
                let (dx, dy) = (Pt::nearest(self.by.x), Pt::nearest(self.by.y));
                let frame = match self.sides {
                    None => Frame {
                        x: base.x + dx,
                        y: base.y + dy,
                        ..base
                    },
                    Some(sides) => base.pulled(sides, dx, dy),
                };
                let Snapped { frame, guides } = match (board, reach, self.sides) {
                    (Board::Free(page), Some(reach), None) => {
                        page.snap_move(Some(&self.id), frame, reach)
                    }
                    (Board::Free(page), Some(reach), Some(sides)) => {
                        page.snap_stretch(&self.id, frame, sides, reach)
                    }
                    _ => Snapped {
                        frame,
                        guides: Vec::new(),
                    },
                };
                (Place::Points(frame), guides)
            }
        };
        if self.asked == Some(place) && self.preview.is_some() {
            return;
        }
        self.asked = Some(place);
        let Some(change) = self.change() else { return };
        self.preview = Some(match editor.preview(&change) {
            Ok(outcome) => {
                let places: Vec<Place> = outcome.board.blocks().map(|b| b.at).collect();
                // At the edge of the page a block may not stand where it snapped to.
                let guides = if places.contains(&place) {
                    guides
                } else {
                    Vec::new()
                };
                Preview {
                    places,
                    notes: outcome.notes,
                    guides,
                    refused: None,
                }
            }
            Err(refused) => {
                let places = editor.board().blocks().map(|b| b.at).collect();
                Preview {
                    places,
                    notes: Vec::new(),
                    guides: Vec::new(),
                    refused: Some(refused),
                }
            }
        });
    }

    /// What letting go does.
    pub(crate) fn change<D>(&self) -> Option<Change<D>> {
        let id = self.id.clone();
        Some(match (self.sides, self.asked?) {
            (Some(_), to) => Change::Stretch { id, to },
            (None, Place::Cells(area)) => Change::Move {
                id,
                to: Spot::Cell(Cell::new(area.x, area.y)),
            },
            (None, Place::Points(frame)) => Change::Move {
                id,
                to: Spot::Point(frame.point()),
            },
        })
    }
}

/// The sides of `rect` the pointer holds at `at`: those within `grip`, and both of a corner within twice of it.
pub(crate) fn sides_at(rect: Rect, at: Pos2, grip: f32) -> Option<Sides> {
    // On a small block the middle half still moves it.
    let end = |at: f32, low: f32, high: f32, grip: f32| {
        let grip = grip.min((high - low) / 4.0);
        if at < low + grip {
            Some(End::Low)
        } else if at > high - grip {
            Some(End::High)
        } else {
            None
        }
    };
    let across = |grip| end(at.x, rect.left(), rect.right(), grip);
    let down = |grip| end(at.y, rect.top(), rect.bottom(), grip);
    let sides = Sides {
        x: across(grip),
        y: down(grip),
    };
    match (sides.x, sides.y) {
        (None, None) => None,
        _ => Some(Sides {
            x: across(2.0 * grip).filter(|_| sides.y.is_some()).or(sides.x),
            y: down(2.0 * grip).filter(|_| sides.x.is_some()).or(sides.y),
        }),
    }
}

/// The pointer over `sides`, or over the middle.
pub(crate) fn cursor(sides: Option<Sides>) -> CursorIcon {
    let Some(sides) = sides else {
        return CursorIcon::Grab;
    };
    match (sides.x, sides.y) {
        (Some(a), Some(b)) if a == b => CursorIcon::ResizeNwSe,
        (Some(_), Some(_)) => CursorIcon::ResizeNeSw,
        (Some(_), None) => CursorIcon::ResizeHorizontal,
        _ => CursorIcon::ResizeVertical,
    }
}
