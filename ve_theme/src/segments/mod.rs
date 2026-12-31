//! The segmented control: everything about one subject in one piece, in sections of one kind each.
//!
//! A [`Segments`] holds sections side by side. Each says by its kind what a click does:
//!
//! - a choice ([`Segments::choice`]): one of its segments is picked; the mark slides to a new pick;
//! - toggles ([`Segments::toggles`]): each on or off by itself;
//! - actions ([`Segments::actions`]): do something and stay as they are;
//! - menus ([`Segments::menus`]): open a list, with a caret;
//! - a value ([`Segments::value`]): a number dragged or typed;
//! - a label ([`Segments::label`]): names what the rest is about.
//!
//! What is on is turned round: a light ground with dark content, the other way in the light theme. A short line parts the segments of a section, a full-height line
//! parts two sections. What cannot act now stays, hatched, and says why on hover.
//!
//! On its own the control has one outline. [`Segments::in_bar`] makes it a piece of a bar: no edge, no corners,
//! as high as the bar, parted from its neighbours by the bar's own lines.
//!
//! With too little room the segments first stand closer, then those that have a picture drop their text, then a
//! choice becomes one menu naming its pick.
//!
//! ```ignore
//! let out = Segments::new("head")
//!     .choice(&Ask::Turn(direction), [
//!         (Ask::Turn(Across), Segment::picture(picture::ACROSS, "time across", "Time runs across")),
//!         (Ask::Turn(Down), Segment::picture(picture::DOWN, "time down", "Time runs down")),
//!     ])
//!     .menus([(Ask::Settings, Segment::picture(picture::GEAR, "settings", "View settings"))])
//!     .show(ui);
//! if let Some(gear) = out.segment(&Ask::Settings) {
//!     egui::Popup::menu(gear).show(settings_ui);
//! }
//! ```

pub mod gallery;
mod layout;
mod look;
pub(crate) mod paint;
pub mod picture;

use std::hash::Hash;
use std::ops::RangeInclusive;

use egui::{
    Align, Color32, Id, InnerResponse, Layout, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    Ui, UiBuilder, Vec2, pos2, vec2,
};

pub use look::SegmentLook;
pub(crate) use look::wash;
pub use picture::{Picture, SegmentPicture};

/// How high a control is, with the fonts, pictures and room inside that fit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SegmentSize {
    /// 16 points: a ruler's head.
    Small,
    /// 20 points: panels, menus, bars.
    #[default]
    Medium,
    /// 24 points: settings.
    Large,
}

/// One segment: what it shows, what it does in words, and why it is off.
#[derive(Clone, Debug)]
pub struct Segment {
    text: String,
    picture: Option<SegmentPicture>,
    name: Option<String>,
    tip: String,
    key: String,
    off: Option<String>,
    holds: Vec<String>,
    open: bool,
    held_back: bool,
}

impl Segment {
    /// A segment showing `text`; `tip` says on hover what a click does.
    pub fn text(text: impl Into<String>, tip: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            picture: None,
            name: None,
            tip: tip.into(),
            key: String::new(),
            off: None,
            holds: Vec::new(),
            open: false,
            held_back: false,
        }
    }

    /// A segment showing `picture` alone, named `name` for assistive technology and tests.
    pub fn picture(
        picture: impl Into<SegmentPicture>,
        name: impl Into<String>,
        tip: impl Into<String>,
    ) -> Self {
        Self {
            picture: Some(picture.into()),
            name: Some(name.into()),
            ..Self::text("", tip)
        }
    }

    /// `picture` before the text; with too little room the text goes and the picture stays.
    #[must_use]
    pub fn with_picture(mut self, picture: impl Into<SegmentPicture>) -> Self {
        self.picture = Some(picture.into());
        self
    }

    /// The name for assistive technology and tests, where the text alone does not say it.
    #[must_use]
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The key that does the same, as [`egui::Context::format_shortcut`] writes it; shown on hover.
    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// Off while `why` is `Some`: what stops it and what would turn it on, shown on hover.
    #[must_use]
    pub fn off_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.off = why.map(Into::into);
        self
    }

    /// Keep room for `text` too, a text this segment shows at other times, so the control holds still.
    #[must_use]
    pub fn holding(mut self, text: impl Into<String>) -> Self {
        self.holds.push(text.into());
        self
    }

    /// Drawn pressed while what it opened is open. A menu opened with [`egui::Popup::menu`] on its response
    /// shows this by itself.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Its content muted while it is set (its ground stays) but something else holds it back; the hover says what.
    #[must_use]
    pub fn held_back(mut self, held_back: bool) -> Self {
        self.held_back = held_back;
        self
    }

    /// The name shown to assistive technology.
    fn label(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.text)
    }

    /// Whether the card on hover says more than the segment shows by itself.
    fn has_more(&self, text_dropped: bool) -> bool {
        text_dropped || self.off.is_some() || !self.tip.is_empty() || !self.key.is_empty()
    }

    /// The card on hover.
    fn card(&self) -> crate::Tip<'_> {
        crate::Tip::new(self.label())
            .key(&self.key)
            .text(&self.tip)
            .off_because(self.off.as_deref())
    }
}

/// The number of a value segment and how it moves.
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentValue {
    /// The number now.
    pub value: f64,
    /// What it stays within.
    pub range: RangeInclusive<f64>,
    /// How far it moves per point dragged.
    pub per_point: f64,
    /// Digits after the point.
    pub decimals: usize,
    /// What stands behind the digits, its space included: `" bins"`.
    pub suffix: String,
}

impl SegmentValue {
    /// A whole number within `range`, one step for each 6 points dragged.
    pub fn whole(value: f64, range: RangeInclusive<f64>, suffix: impl Into<String>) -> Self {
        Self {
            value,
            range,
            per_point: 1.0 / 6.0,
            decimals: 0,
            suffix: suffix.into(),
        }
    }

    /// `value` as the segment writes it.
    fn write(&self, value: f64) -> String {
        format!("{value:.*}{}", self.decimals, self.suffix)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Choice,
    Toggle,
    Action,
    Menu,
    Value,
    Label,
}

struct Item<K> {
    key: K,
    segment: Segment,
    on: bool,
    value: Option<SegmentValue>,
}

struct Section<K> {
    kind: Kind,
    items: Vec<Item<K>>,
}

/// Where a control sits.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// On its own: an outline and corners.
    Own,
    /// A piece of a bar this high.
    Bar { height: f32, left_line: bool },
}

/// A toolbar of pieces placed [in a bar](Segments::in_bar), each `height` points high: its ground `fill` over the
/// whole width, a `line` at its foot, the pieces edge to edge and wrapped to the width.
pub fn strip<R>(
    ui: &mut Ui,
    height: f32,
    (fill, line): (Color32, Stroke),
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let ground = ui.painter().add(Shape::Noop);
    let whole = ui.available_rect_before_wrap();
    let row = Rect::from_min_size(whole.min, vec2(whole.width(), height));
    let layout = Layout::left_to_right(Align::Min).with_main_wrap(true);
    let mut child = ui.new_child(UiBuilder::new().max_rect(whole).layout(layout));
    child.spacing_mut().item_spacing = Vec2::ZERO;
    let inner = add(&mut child);
    let rect = Rect::from_min_max(
        row.min,
        pos2(row.right(), child.min_rect().bottom().max(row.bottom())),
    );
    ui.painter()
        .set(ground, Shape::rect_filled(rect, 0.0, fill));
    ui.painter()
        .line_segment([rect.left_bottom(), rect.right_bottom()], line);
    InnerResponse::new(inner, ui.allocate_rect(rect, Sense::hover()))
}

/// The segmented control: one piece for one subject, in sections of one kind each. `K` names its segments, what
/// [`SegmentsResponse::picked`] answers with.
#[must_use = "a control does nothing until shown"]
pub struct Segments<K> {
    id_salt: Option<Id>,
    size: SegmentSize,
    height: Option<f32>,
    place: Place,
    look: Option<SegmentLook>,
    fill_width: bool,
    digits: bool,
    room: Option<f32>,
    sections: Vec<Section<K>>,
}

impl<K: Clone + PartialEq> Segments<K> {
    /// An empty control whose segments' ids come from `id_salt`.
    pub fn new(id_salt: impl Hash + std::fmt::Debug) -> Self {
        Self {
            id_salt: Some(Id::unique(id_salt)),
            size: SegmentSize::default(),
            height: None,
            place: Place::Own,
            look: None,
            fill_width: false,
            digits: false,
            room: None,
            sections: Vec::new(),
        }
    }

    /// A section where one of `items` is picked: the one named `picked`, or none where none has that name.
    pub fn choice(self, picked: &K, items: impl IntoIterator<Item = (K, Segment)>) -> Self {
        let items = items.into_iter().map(|(key, segment)| {
            let on = key == *picked;
            (key, segment, on)
        });
        self.section(Kind::Choice, items)
    }

    /// A section of toggles, each with whether it is on.
    pub fn toggles(self, items: impl IntoIterator<Item = (K, Segment, bool)>) -> Self {
        self.section(Kind::Toggle, items)
    }

    /// A section of actions.
    pub fn actions(self, items: impl IntoIterator<Item = (K, Segment)>) -> Self {
        self.section(Kind::Action, items.into_iter().map(|(k, s)| (k, s, false)))
    }

    /// A section of menus; the caller shows each list with [`egui::Popup::menu`] on the segment's response.
    pub fn menus(self, items: impl IntoIterator<Item = (K, Segment)>) -> Self {
        self.section(Kind::Menu, items.into_iter().map(|(k, s)| (k, s, false)))
    }

    /// A section of one number, dragged or typed; `segment`'s text is not shown.
    pub fn value(mut self, key: K, segment: Segment, value: SegmentValue) -> Self {
        self.sections.push(Section {
            kind: Kind::Value,
            items: vec![Item {
                key,
                segment,
                on: false,
                value: Some(value),
            }],
        });
        self
    }

    /// A section naming what the rest is about. It takes no click; a secondary click shows in its response.
    pub fn label(self, key: K, segment: Segment) -> Self {
        self.section(Kind::Label, [(key, segment, false)])
    }

    fn section(mut self, kind: Kind, items: impl IntoIterator<Item = (K, Segment, bool)>) -> Self {
        let items: Vec<_> = items
            .into_iter()
            .map(|(key, segment, on)| Item {
                key,
                segment,
                on,
                value: None,
            })
            .collect();
        if !items.is_empty() {
            self.sections.push(Section { kind, items });
        }
        self
    }

    /// Take the segments' ids from `salt`, or from the control's place in its `Ui`.
    pub(crate) fn keyed(mut self, salt: Option<Id>) -> Self {
        self.id_salt = salt;
        self
    }

    /// The control's size; [`SegmentSize::Medium`] unless set.
    pub fn size(mut self, size: SegmentSize) -> Self {
        self.size = size;
        self
    }

    /// Exactly `height` points high, as the fields beside it.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// A piece of a bar `height` points high: no edge and no corners, a line at its right end.
    pub fn in_bar(mut self, height: f32) -> Self {
        self.place = Place::Bar {
            height,
            left_line: false,
        };
        self
    }

    /// In a bar, a line at the left end too: for a control that follows a text or a gap, not another control.
    pub fn left_line(mut self) -> Self {
        if let Place::Bar { left_line, .. } = &mut self.place {
            *left_line = true;
        }
        self
    }

    /// These colours and fonts instead of the tokens'.
    pub fn look(mut self, look: SegmentLook) -> Self {
        self.look = Some(look);
        self
    }

    /// Texts in the number font, for segments that show a number's form.
    pub fn digits(mut self) -> Self {
        self.digits = true;
        self
    }

    /// Stretch the segments over the width on offer, all to one width; one whose words need more keeps them whole.
    pub fn fill_width(mut self) -> Self {
        self.fill_width = true;
        self
    }

    /// The width the control may take; what is left of the `Ui`'s row unless set.
    pub fn room(mut self, room: f32) -> Self {
        self.room = Some(room);
        self
    }

    /// The size the control takes within the room set, for a caller that places it with [`Segments::show_at`].
    pub fn measure(&self, painter: &Painter) -> Vec2 {
        let look = self.look.clone().unwrap_or_else(|| {
            let theme = painter.ctx().theme();
            SegmentLook::of(
                &crate::Tokens::of(painter.ctx(), theme),
                theme == egui::Theme::Dark,
            )
        });
        self.lay_out(painter, &look, self.room.unwrap_or(f32::INFINITY))
            .size
    }

    /// Show it at the next place of `ui`.
    pub fn show(self, ui: &mut Ui) -> SegmentsResponse<K> {
        let look = self.look.clone().unwrap_or_else(|| SegmentLook::of_ui(ui));
        let room = self.room.unwrap_or_else(|| room_of(ui));
        let mut layout = self.lay_out(ui.painter(), &look, room);
        if self.fill_width {
            layout.stretch(ui.available_width());
        }
        let (auto_id, rect) = ui.allocate_space(layout.size);
        let painter = ui.painter().clone();
        self.show_laid_out(ui, &painter, (rect.min, auto_id), (&layout, &look))
    }

    /// Show it with its top left corner at `min`, painted with `painter`, taking no place in `ui`.
    pub fn show_at(self, ui: &Ui, painter: &Painter, min: Pos2) -> SegmentsResponse<K> {
        let look = self.look.clone().unwrap_or_else(|| SegmentLook::of_ui(ui));
        let layout = self.lay_out(painter, &look, self.room.unwrap_or(f32::INFINITY));
        self.show_laid_out(ui, painter, (min, ui.scope_id()), (&layout, &look))
    }
}

/// The room left in the row `ui` lays out; without a limit while `ui` only measures itself.
fn room_of(ui: &Ui) -> f32 {
    if ui.is_sizing_pass() {
        return f32::INFINITY;
    }
    let (all, at) = (ui.max_rect(), ui.cursor());
    let layout = ui.layout();
    if layout.main_wrap() || layout.is_vertical() {
        all.width()
    } else if layout.prefer_right_to_left() {
        at.right() - all.left()
    } else {
        all.right() - at.left()
    }
}

/// What a [`Segments`] control answered.
pub struct SegmentsResponse<K> {
    /// The segment clicked: a new pick of a choice, a toggle to flip, an action to do, a menu to open.
    pub picked: Option<K>,
    /// The value segment changed by a drag or by typing, and its new number.
    pub value: Option<(K, f64)>,
    /// The whole control; it senses hover only.
    pub response: Response,
    segments: Vec<(K, Response)>,
}

impl<K: PartialEq> SegmentsResponse<K> {
    /// The response of the segment named `key`; none for a segment inside a choice that became a menu.
    pub fn segment(&self, key: &K) -> Option<&Response> {
        self.segments.iter().find(|(k, _)| k == key).map(|(_, r)| r)
    }

    /// Where the control was drawn.
    pub fn rect(&self) -> Rect {
        self.response.rect
    }
}

/// What a segment of `kind` senses while it can act.
fn sense_of(kind: Kind) -> Sense {
    match kind {
        Kind::Label => Sense::HOVER | Sense::CLICK,
        Kind::Value => Sense::hover(),
        Kind::Choice | Kind::Toggle | Kind::Action | Kind::Menu => Sense::click(),
    }
}
