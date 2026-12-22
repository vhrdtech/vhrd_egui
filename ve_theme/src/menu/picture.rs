//! [`Picture`]: the small drawing of a choice.

use std::fmt;
use std::rc::Rc;

use egui::{Color32, Painter, Rect, Vec2};

use crate::Tokens;

/// The drawing a segment, a tile, a row or a button shows: an icon, or anything painted. It takes the ink of the part
/// it stands on, so it follows the state of that part.
#[derive(Clone)]
pub struct Picture {
    size: Vec2,
    kind: Kind,
}

/// Draws into a rect, in an ink.
type PaintFn = dyn Fn(&Painter, Rect, Color32);

#[derive(Clone)]
enum Kind {
    #[cfg(feature = "phosphor")]
    Icon(crate::icons::Icon),
    Paint(Rc<PaintFn>),
}

impl Picture {
    /// An icon that takes `size` in the layout. The icon itself is square, its side the longer of the two: a drawing
    /// wider than high keeps empty bands above and below in its view box, which then take no room.
    #[cfg(feature = "phosphor")]
    pub fn icon(icon: impl Into<crate::icons::Icon>, size: Vec2) -> Self {
        Self {
            size,
            kind: Kind::Icon(icon.into()),
        }
    }

    /// Whatever `paint` draws into the rect it is given, `size` large, in the ink it is given.
    pub fn painted(size: Vec2, paint: impl Fn(&Painter, Rect, Color32) + 'static) -> Self {
        Self {
            size,
            kind: Kind::Paint(Rc::new(paint)),
        }
    }

    /// The room it takes, points.
    pub fn size(&self) -> Vec2 {
        self.size
    }

    /// Draws it centred in `rect`.
    #[cfg_attr(
        not(feature = "phosphor"),
        expect(unused_variables, reason = "only an icon's slots read the tokens")
    )]
    pub fn paint(&self, painter: &Painter, tokens: &Tokens, rect: Rect, ink: Color32) {
        match &self.kind {
            #[cfg(feature = "phosphor")]
            Kind::Icon(icon) => crate::icons::IconImage::new(*icon)
                .size(self.size.max_elem())
                .ink(ink)
                .color(crate::icons::Slot::Accent, tokens.colors.primary)
                .paint(painter, tokens, rect),
            Kind::Paint(paint) => {
                paint(
                    painter,
                    Rect::from_center_size(rect.center(), self.size),
                    ink,
                );
            }
        }
    }
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Picture")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}
