pub mod context;
pub mod util;

pub use erased_serde;
pub use ve_basics::trim::TrimLevel;
pub use ve_frame;
pub use ve_macro::svt;

use egui::{Id, Ui, WidgetText};
use erased_serde::{Deserializer, Serialize};

pub use ve_frame::Owner;
use ve_frame::{Height, Size, SizeHints, Status, TitleIcon};

use crate::context::Context;

/// What the frame around a widget shows beside its title ([`Widget::frame_spec`]): everything is optional, and
/// a part that is not given is not drawn. The frame is `ve_frame::WidgetFrame`; the host (`ve_app::Shell`)
/// builds it and adds the menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameSpec {
    /// The LED left of the title and its state in words: the LED's tooltip, and the first line of the tab's.
    pub led: Option<(Status, String)>,
    /// The icon between the LED and the title. The app draws it.
    pub icon: Option<TitleIcon>,
    /// What the widget is, in a sentence: the first part of the ⓘ tooltip.
    pub about: String,
    /// The widget's own stats in the ⓘ tooltip, as label and value rows ("samples", "1204").
    pub stats: Vec<(String, String)>,
    /// The sizes the widget offers; turns the size switches on and makes [`Widget::ui_sized`] worth
    /// implementing. The height switch is live when they have a tall form ([`SizeHints::tall`]).
    pub sizes: Option<SizeHints>,
    /// Let the body scroll on these axes when it wants more than its place gives (a tile, a small window);
    /// off on both by default (`ve_frame::WidgetFrame::scroll`).
    pub scroll: egui::Vec2b,
    /// The body meets the frame's edges, with no padding around it, for a body that draws to its edges (a
    /// timeline, a plot); off by default (`ve_frame::WidgetFrame::flush`).
    pub flush: bool,
}

#[typetag::serde(tag = "type")]
pub trait Widget: Send {
    /// Initialize non-serializeable state for this widget.
    /// E.g., establish networks connections.
    /// Must be called after deserialization or creation using spawn_fn.
    fn init(&mut self, cx: &Context);

    /// Return the static part of the widget title.
    fn base_title(&self) -> &'static str;

    /// Actual tile or window header WidgetText.
    fn widget_text(&self) -> WidgetText {
        self.base_title().into()
    }

    /// Render the widget's UI.
    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id);

    /// Render the widget's UI arranged for the width step `size` (min: exactly [`FrameSpec::sizes`]' `min`
    /// wide; nom or wide) and the height step `height` (min: exactly `min` high; nom or tall). Hosts call this
    /// one; by default it ignores both and calls [`Self::ui`]. Implement it together with
    /// [`FrameSpec::sizes`].
    fn ui_sized(&mut self, ui: &mut Ui, cx: &Context, id: Id, size: Size, height: Height) {
        let _ = (size, height);
        self.ui(ui, cx, id);
    }

    /// What the frame around the widget shows: LED, ⓘ text and stats, sizes. Asked every frame; nothing by
    /// default.
    fn frame_spec(&self) -> FrameSpec {
        FrameSpec::default()
    }

    /// What the widget belongs to, such as the project it shows. While widgets of more than one owner are open,
    /// the host draws a band in the owner's colour on the widget's tab or header (CHR-64). Asked every frame;
    /// `None`, the default, for a widget of no owner.
    fn owner(&self) -> Option<Owner> {
        None
    }

    /// Return whether tile or window containing this widget is currently closeable.
    fn is_closeable(&self) -> bool {
        true
    }

    /// The person takes this widget away: with the close button of its tile, tab or OS window, its menu's Close or Send
    /// to another machine, or Reset layout. `true`: the widget takes that over. It stays open, its tab comes to the
    /// front, and it asks what it has to ask in its own [`Self::ui`]; the app closes it later, if at all
    /// (`ve_app::Shell::retain`). `false`, the default: it goes now.
    ///
    /// Called once per press, also while the last question still stands, and never on a widget that is not
    /// [closeable](Self::is_closeable), on quitting, on resetting the storage, or when the app itself closes it. `ctx`
    /// draws the widget's window.
    fn close_asked(&mut self, ctx: &egui::Context) -> bool {
        let _ = ctx;
        false
    }

    /// The widget to put in this one's place, once: the host asks after each [`Self::ui`], calls [`Self::init`] on it,
    /// and gives it the slot, the tile and the frame of this one, which goes. `None`, the default: this one stays.
    fn replacement(&mut self) -> Option<Box<dyn Widget>> {
        None
    }

    /// The key of the app view this widget stands for (`ve_app`'s views, WID-12): the host draws it from the
    /// app's own state each frame and never calls [`Self::ui`]. `None`, the default, for every other widget.
    fn app_view(&self) -> Option<&str> {
        None
    }

    /// The widget is in another OS window from now on, which may draw on another thread with an egui context of its own
    /// (WID-24): what belongs to the last context goes, such as textures and paint resources, and a thread that wakes
    /// the window gets a waker of `ctx`. Called before the first [`Self::logic`] there, also after a start that restores
    /// the window. Connections and caches need nothing.
    fn moved(&mut self, ctx: &egui::Context) {
        let _ = ctx;
    }

    /// Called once before each call to [`Self::ui`],
    /// and additionally also called when the UI is hidden, but [`egui::Context::request_repaint`] was called.
    fn logic(&mut self, cx: &Context) {
        let _ = cx;
    }

    /// Bytes of transient state the widget can rebuild (caches, decoded data) that [`Self::trim`] at
    /// [`TrimLevel::Pressure`] would drop; listed in the shell's Debug window. 0 by default.
    fn trim_bytes(&self) -> usize {
        0
    }

    /// Drops rebuildable transient state as `level` allows (BAS-13): on [`TrimLevel::Hidden`] what the first
    /// frame back does not need, on [`TrimLevel::Pressure`] everything [`Self::ui`] can rebuild. Never seed or
    /// visual state. Returns the bytes freed; does nothing by default.
    fn trim(&mut self, level: TrimLevel) -> usize {
        let _ = level;
        0
    }

    fn seed(&self) -> Box<dyn Serialize> {
        Box::new(())
    }

    fn set_seed(&mut self, seed: Box<dyn Deserializer>) {
        let _ = seed;
        let _ = self;
    }
}

/// Information about a widget, used to generate menus, filter widgets and spawn actual widgets.
pub struct WidgetInfo {
    /// Static part of the widget title. Actual title can also also contain dynamic information.
    pub base_title: &'static str,
    /// Group this widgets belongs to, e.g., "display/analog".
    /// Used to create hierarchical menus to open tiles or windows with widgets.
    /// Leave empty to show at root.
    pub group_path: &'static str,
    /// Tags associated with this widget, used for filtering and searching.
    /// Can be empty.
    pub tags: &'static [&'static str],
    /// Create a new instance of this widget.
    pub spawn_fn: fn() -> Box<dyn Widget>,
}

inventory::collect!(WidgetInfo);
