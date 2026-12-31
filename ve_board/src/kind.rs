//! What an app offers to put on a board.

use crate::{BLOCK_MIN, KindId, Pt, Size, Span};

/// The points a cell is taken for where a kind names its size in cells only.
const CELL: Pt = Pt(40);

/// A kind of block: its name, its least size, the sizes it offers and what a new one holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Kind<D> {
    pub(crate) id: KindId,
    title: String,
    about: String,
    pub(crate) least: Span,
    pub(crate) sizes: Vec<Span>,
    least_points: Option<Size>,
    points: Option<Size>,
    has_settings: bool,
    pub(crate) data: D,
}

impl<D> Kind<D> {
    /// The kind `id`, called `title` in a menu; a new block of it holds `data`. It may be one cell small and starts with
    /// 6 by 4.
    pub fn new(id: impl Into<KindId>, title: impl Into<String>, data: D) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            about: String::new(),
            least: Span::new(1, 1),
            sizes: Vec::new(),
            least_points: None,
            points: None,
            has_settings: true,
            data,
        }
    }

    /// What it shows, for a tooltip.
    #[must_use]
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// Its least size, in cells of 24 columns.
    #[must_use]
    pub fn least(mut self, w: u32, h: u32) -> Self {
        self.least = Span::new(w.max(1), h.max(1));
        self
    }

    /// Offers a size; the first one is what a new block gets. Below the least size it is the least size.
    #[must_use]
    pub fn size(mut self, w: u32, h: u32) -> Self {
        self.sizes.push(Span::new(w, h));
        self
    }

    /// Its least size and the size of a new block on a free page. Without it they come from the sizes in cells, 40 points
    /// a cell.
    #[must_use]
    pub fn points(mut self, least: Size, new: Size) -> Self {
        self.least_points = Some(least);
        self.points = Some(new);
        self
    }

    /// It has nothing to set.
    #[must_use]
    pub fn without_settings(mut self) -> Self {
        self.has_settings = false;
        self
    }

    /// Its name in files and commands.
    pub fn id(&self) -> &KindId {
        &self.id
    }

    /// Its name for a person.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// What it shows.
    pub fn about_text(&self) -> &str {
        &self.about
    }

    /// Whether a block of it has something to set.
    pub fn has_settings(&self) -> bool {
        self.has_settings
    }

    /// Its least size on a grid of `columns`.
    pub fn least_in(&self, columns: u32) -> Span {
        Span::new(self.least.w.min(columns), self.least.h)
    }

    /// The sizes it offers on a grid of `columns`, the one of a new block first.
    pub fn sizes_in(&self, columns: u32) -> Vec<Span> {
        let least = self.least_in(columns);
        let whole = [Span::new(6, 4)];
        let offered = if self.sizes.is_empty() {
            &whole[..]
        } else {
            &self.sizes
        };
        let mut sizes: Vec<Span> = Vec::new();
        for s in offered {
            let s = Span::new(s.w.clamp(least.w, columns), s.h.max(least.h));
            if !sizes.contains(&s) {
                sizes.push(s);
            }
        }
        sizes
    }

    /// Its least size on a free page.
    pub fn least_points(&self) -> Size {
        let named = self.least_points.unwrap_or_else(|| in_points(self.least));
        named.union(Size {
            w: BLOCK_MIN,
            h: BLOCK_MIN,
        })
    }

    /// The size of a new block on a free page.
    pub fn new_points(&self) -> Size {
        let new = self
            .points
            .unwrap_or_else(|| in_points(*self.sizes.first().unwrap_or(&Span::new(6, 4))));
        new.union(self.least_points())
    }
}

fn in_points(span: Span) -> Size {
    let points = |cells: u32| {
        Pt(i32::try_from(cells)
            .unwrap_or(i32::MAX)
            .saturating_mul(CELL.0))
    };
    Size {
        w: points(span.w),
        h: points(span.h),
    }
}

/// The kinds an app knows, in the order of its menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Kinds<D>(Vec<Kind<D>>);

impl<D> Kinds<D> {
    /// These kinds. Of two with the same name the first counts.
    pub fn new(kinds: impl IntoIterator<Item = Kind<D>>) -> Self {
        Self(kinds.into_iter().collect())
    }

    /// The kind called `id`, or `None` for one this version does not know.
    pub fn get(&self, id: &KindId) -> Option<&Kind<D>> {
        self.0.iter().find(|k| k.id == *id)
    }

    /// Every kind, in the order given.
    pub fn iter(&self) -> impl Iterator<Item = &Kind<D>> {
        self.0.iter()
    }
}
