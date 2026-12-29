//! [`Segmented`]: the segmented control's short form for one choice.

use egui::{Id, Response, Ui};

use super::field_height;
use crate::Tokens;
use crate::segments::{Segment, SegmentPicture, SegmentSize, Segments};

/// Height in a menu's row, points: the row's other controls'.
const MENU_HEIGHT: f32 = 23.0;

/// One choice out of a few: a [`Segments`] control of one section that writes the pick itself.
///
/// Each segment has its tooltip, and one that can't be chosen now stays, hatched, with the reason on hover.
///
/// ```ignore
/// Segmented::new(&mut mode)
///     .item(Blend::Normal, "Normal", "The footprint over the page")
///     .item_if(Blend::Multiply, "Multiply", "Dark where both are", gpu.then_some(()).map_or(Some("needs wgpu"), |_| None))
///     .show(ui);
/// ```
///
/// In a menu ([`crate::menu`]) it takes the row's height and width ([`in_menu`](Self::in_menu)):
///
/// ```ignore
/// Segmented::new(&mut form)
///     .in_menu()
///     .picture_item(Form::Line, line, "Line", "The value over time")
///     .picture_item(Form::Icons, icons, "Icons", "Small icons at regular times")
///     .show(ui);
/// ```
#[must_use = "a control does nothing until shown"]
pub struct Segmented<'a, T> {
    value: &'a mut T,
    items: Vec<(T, Segment)>,
    fill_width: bool,
    in_menu: bool,
    digits: bool,
    id_salt: Option<Id>,
}

impl<'a, T: PartialEq + Clone> Segmented<'a, T> {
    /// A choice on `value`.
    pub fn new(value: &'a mut T) -> Self {
        Self {
            value,
            items: Vec::new(),
            fill_width: false,
            in_menu: false,
            digits: false,
            id_salt: None,
        }
    }

    /// A segment choosing `value`.
    pub fn item(self, value: T, label: impl Into<String>, tooltip: impl Into<String>) -> Self {
        self.item_if(value, label, tooltip, None::<String>)
    }

    /// A segment that is off when `disabled_because` is `Some`, saying why on hover.
    pub fn item_if(
        mut self,
        value: T,
        label: impl Into<String>,
        tooltip: impl Into<String>,
        disabled_because: Option<impl Into<String>>,
    ) -> Self {
        let segment = Segment::text(label, tooltip).off_because(disabled_because);
        self.items.push((value, segment));
        self
    }

    /// A segment choosing `value` with a picture before its label; with an empty label the picture stands alone, and
    /// assistive tools read the tooltip.
    pub fn picture_item(
        mut self,
        value: T,
        picture: impl Into<SegmentPicture>,
        label: impl Into<String>,
        tooltip: impl Into<String>,
    ) -> Self {
        let (label, tooltip) = (label.into(), tooltip.into());
        let segment = if label.is_empty() {
            Segment::picture(picture, tooltip.clone(), tooltip)
        } else {
            Segment::text(label, tooltip).with_picture(picture)
        };
        self.items.push((value, segment));
        self
    }

    /// As high as a menu row's other controls, over the row's whole width.
    pub fn in_menu(mut self) -> Self {
        self.in_menu = true;
        self.fill_width()
    }

    /// Labels in the number font, for choices that show a number's form.
    pub fn digits(mut self) -> Self {
        self.digits = true;
        self
    }

    /// Stretch the segments evenly over the width on offer.
    pub fn fill_width(mut self) -> Self {
        self.fill_width = true;
        self
    }

    /// Key the segments' ids by this.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = Some(Id::unique(salt));
        self
    }

    /// Draw it; the response is the control's, `changed()` when a segment was picked.
    pub fn show(self, ui: &mut Ui) -> Response {
        let (size, height) = if self.in_menu {
            (SegmentSize::Medium, MENU_HEIGHT)
        } else {
            (SegmentSize::Large, field_height(ui, &Tokens::of_ui(ui)))
        };
        let picked = self.items.iter().position(|(v, _)| v == self.value);
        let (values, segments): (Vec<T>, Vec<Segment>) = self.items.into_iter().unzip();
        let segments = segments.into_iter().enumerate().map(|(i, s)| (Some(i), s));
        let mut control = Segments::new("segmented")
            .keyed(self.id_salt)
            .size(size)
            .height(height)
            .choice(&picked, segments);
        if self.fill_width {
            control = control.fill_width();
        }
        if self.digits {
            control = control.digits();
        }
        let mut out = control.show(ui);
        if let Some(value) = out.picked.flatten().and_then(|i| values.into_iter().nth(i)) {
            *self.value = value;
            out.response.mark_changed();
        }
        out.response
    }
}
