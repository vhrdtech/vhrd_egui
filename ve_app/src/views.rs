//! The app's own views as tiles (WID-12): each one a tab like a widget's, drawn every frame by the app from its
//! own state through [`Views`]. That state need not be `Send` and never goes into the widgets' `Context`.
//!
//! The app names its views in [`crate::ShellOptions::views`]. Each shows up in *View → Open widget* and the ➕ of
//! every tab bar. There is at most one tab of each: opening one that is open brings its tab forward. A closed
//! view keeps its state, since the app holds it; opened again, it shows as it was.

use egui::{Ui, WidgetText};
use serde::{Deserialize, Serialize};
use ve_widget::context::Context;
use ve_widget::{FrameSpec, Owner, Widget};

/// One of the app's views, named in [`crate::ShellOptions::views`].
#[derive(Debug)]
pub struct ViewInfo {
    /// The stable key the layout saves it by and [`Views::ui`] is asked with, such as `maze` or `timeline`.
    pub key: &'static str,
    /// Its tab title and menu entry.
    pub title: &'static str,
    /// What it is, in a sentence: the menu entry's tooltip and the frame's ⓘ.
    pub about: &'static str,
    /// The submenu of *View → Open widget* it sits in, a path like a widget's group path; empty for the top.
    pub group_path: &'static str,
}

/// Why an app view stays in the main window.
pub(crate) const VIEW_STAYS: &str =
    "This view shows the main window's own state, so it stays in the main window";

impl ViewInfo {
    /// Whether the view can leave the main window for another OS window, and why not: no view can, since the app draws
    /// it from the state its main window owns. For an app's own menus, as [`can_leave_main_window`] for a widget.
    pub fn can_leave_main_window(&self) -> Result<(), String> {
        Err(VIEW_STAYS.to_owned())
    }
}

/// Whether the tile of `widget` can leave the main window for another OS window, and why not: a widget can, one that
/// stands for an app view ([`Widget::app_view`]) stays. The frames' menus ask the same.
pub fn can_leave_main_window(widget: &dyn Widget) -> Result<(), String> {
    match widget.app_view() {
        Some(_) => Err(VIEW_STAYS.to_owned()),
        None => Ok(()),
    }
}

/// Draws the app's views from the app's state, handed to [`crate::Shell::show_views`] each frame.
pub trait Views {
    /// Draw the view `key` into `ui`, the place its tile or window gives it.
    fn ui(&mut self, key: &str, ui: &mut Ui);

    /// What the frame around the view shows. The ⓘ says [`ViewInfo::about`] when this leaves `about` empty.
    fn frame_spec(&self, key: &str) -> FrameSpec {
        let _ = key;
        FrameSpec::default()
    }

    /// What the view `key` belongs to, as [`Widget::owner`] says it for a widget (CHR-64); `None` by default.
    fn owner(&self, key: &str) -> Option<Owner> {
        let _ = key;
        None
    }
}

/// The views of an app without any.
pub(crate) struct NoViews;

impl Views for NoViews {
    fn ui(&mut self, key: &str, ui: &mut Ui) {
        ui.weak(format!("This app draws no view {key}"));
    }
}

/// A view as the tiles hold it: a widget that names the view, drawn by the app's [`Views`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct View {
    pub(crate) key: String,
}

impl View {
    pub(crate) fn boxed(key: &str) -> Box<dyn Widget> {
        Box::new(Self {
            key: key.to_owned(),
        })
    }
}

#[typetag::serde(name = "ve_app::View")]
impl Widget for View {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "View"
    }

    fn widget_text(&self) -> WidgetText {
        self.key.clone().into()
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, _id: egui::Id) {
        ui.weak(format!("The app draws no view {}", self.key));
    }

    fn app_view(&self) -> Option<&str> {
        Some(&self.key)
    }
}

/// The views the app named, looked up by key.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ViewTable(pub(crate) &'static [ViewInfo]);

impl ViewTable {
    pub(crate) fn get(self, key: &str) -> Option<&'static ViewInfo> {
        self.0.iter().find(|v| v.key == key)
    }

    /// The tab title of `widget`: a view's title, a view the app no longer has marked as gone, or the widget's
    /// own text.
    pub(crate) fn title(self, widget: &dyn Widget) -> WidgetText {
        match widget.app_view() {
            Some(key) => match self.get(key) {
                Some(v) => v.title.into(),
                None => format!("{key} (gone)").into(),
            },
            None => widget.widget_text(),
        }
    }

    /// The name of `widget` for the recorder's rows.
    pub(crate) fn base_title(self, widget: &dyn Widget) -> &'static str {
        widget
            .app_view()
            .and_then(|key| self.get(key))
            .map_or_else(|| widget.base_title(), |v| v.title)
    }
}
