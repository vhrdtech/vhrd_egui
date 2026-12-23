//! The open-widget menu, built from the `WidgetInfo` registry (WID-3) and the app's views (WID-12).

use egui::Ui;
use ve_frame::ViewportSlot;
use ve_widget::WidgetInfo;

use crate::views::{ViewInfo, ViewTable};

/// Every widget registered with `inventory::submit!(WidgetInfo { .. })` in the binary, sorted by group path
/// and title.
pub fn registered_widgets() -> Vec<&'static WidgetInfo> {
    let mut all: Vec<_> = inventory::iter::<WidgetInfo>().collect();
    all.sort_by_key(|w| (w.group_path, w.base_title));
    all
}

/// An entry of the open-widget menu: a registered widget or one of the app's views.
#[derive(Clone, Copy)]
pub(crate) enum Pick {
    Widget(&'static WidgetInfo),
    View(&'static ViewInfo),
}

impl Pick {
    fn group_path(self) -> &'static str {
        match self {
            Self::Widget(w) => w.group_path,
            Self::View(v) => v.group_path,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Widget(w) => w.base_title,
            Self::View(v) => v.title,
        }
    }

    fn tooltip(self) -> String {
        match self {
            Self::Widget(w) if w.tags.is_empty() => format!("Open a new {} as a tab", w.base_title),
            Self::Widget(w) => format!(
                "Open a new {} as a tab\nTags: {}",
                w.base_title,
                w.tags.join(", ")
            ),
            Self::View(v) => format!(
                "{}\nOpens its tab, or brings it forward when it is open",
                v.about
            ),
        }
    }
}

/// Draw the registered widgets passing `filter` and the app's views as nested menus, one submenu per group
/// path segment (`"display/analog"` → *display → analog → …*); entries with an empty path come last, at the
/// top level. Returns the entry clicked this frame.
pub(crate) fn ui(
    ui: &mut Ui,
    filter: fn(&WidgetInfo) -> bool,
    views: ViewTable,
    viewport: ViewportSlot,
) -> Option<Pick> {
    let mut picks: Vec<Pick> = registered_widgets()
        .into_iter()
        .filter(|w| filter(w))
        .map(Pick::Widget)
        .chain(views.0.iter().map(Pick::View))
        .collect();
    if picks.is_empty() {
        ui.weak("No widgets registered")
            .on_hover_text("Register widgets with inventory::submit!(WidgetInfo { .. })");
        return None;
    }
    picks.sort_by_key(|p| (p.group_path(), p.title()));
    let entries: Vec<_> = picks
        .iter()
        .map(|p| (segments(p.group_path()), *p))
        .collect();
    level(ui, &entries, viewport)
}

fn segments(path: &str) -> Vec<&str> {
    path.split('/').filter(|s| !s.is_empty()).collect()
}

/// One menu level: submenus for the first path segment, then the entries that end here.
fn level(ui: &mut Ui, entries: &[(Vec<&str>, Pick)], viewport: ViewportSlot) -> Option<Pick> {
    let mut picked = None;
    let mut groups: Vec<&str> = entries
        .iter()
        .filter_map(|(path, _)| path.first().copied())
        .collect();
    groups.dedup();
    for group in groups {
        let inner: Vec<_> = entries
            .iter()
            .filter(|(path, _)| path.first() == Some(&group))
            .map(|(path, p)| (path[1..].to_vec(), *p))
            .collect();
        ui.menu_button(group, |ui| {
            if let Some(p) = level(ui, &inner, viewport) {
                picked = Some(p);
            }
        });
    }
    for (_, p) in entries.iter().filter(|(path, _)| path.is_empty()) {
        // A view opens in the main window only.
        let stays = match p {
            Pick::View(view) if !viewport.is_main() => view.can_leave_main_window().err(),
            _ => None,
        };
        let entry = ui.add_enabled(stays.is_none(), egui::Button::new(p.title()));
        let entry = entry.on_hover_text(p.tooltip());
        if entry
            .on_disabled_hover_text(stays.unwrap_or_default())
            .clicked()
        {
            picked = Some(*p);
            ui.close();
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::segments;

    #[test]
    fn group_path_segments() {
        assert!(segments("").is_empty());
        assert_eq!(segments("display/analog"), ["display", "analog"]);
        assert_eq!(segments("/display//"), ["display"]);
    }
}
