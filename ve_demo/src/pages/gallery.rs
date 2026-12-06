//! The ve_theme gallery: every egui widget and every `UiExt` helper, dark and light side by side, and pages
//! with the property-panel widgets, the icons (CHR-7), the side panel (CHR-6) and the settings panel
//! (CHR-10). The tool for tuning tokens (THM-5, THM-17).
//!
//! Run: `cargo run -p ve_demo -- --page gallery`

use ve_theme::gallery::{Gallery, PanelGallery, PropsGallery, SettingsGallery};
use ve_theme::icons::gallery::IconsGallery;

/// The gallery's sheets.
#[derive(Default, PartialEq)]
enum Sheet {
    #[default]
    Widgets,
    Props,
    Icons,
    Panel,
    Settings,
    TopBar,
}

/// The gallery's pages and the one shown.
#[derive(Default)]
pub struct Page {
    page: Sheet,
    gallery: Gallery,
    props: PropsGallery,
    icons: IconsGallery,
    panel: PanelGallery,
    settings: SettingsGallery,
    top_bar: ve_theme::topbar::TopBarGallery,
}

impl super::Page for Page {
    fn ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.page, Sheet::Widgets, "Widgets")
                .on_hover_text("Every egui widget and UiExt helper");
            ui.selectable_value(&mut self.page, Sheet::Props, "Property panel")
                .on_hover_text(
                    "Pane, sub-pane, group, property rows, number and axis fields, list (THM-17)",
                );
            ui.selectable_value(&mut self.page, Sheet::Icons, "Icons")
                .on_hover_text("Phosphor and SVG icons with colour slots (CHR-7)");
            ui.selectable_value(&mut self.page, Sheet::Panel, "Side panel")
                .on_hover_text(
                    "Side panel and rail: filter, fold, resize, dock, float, hide, reveal (CHR-6)",
                );
            ui.selectable_value(&mut self.page, Sheet::Settings, "Settings")
                .on_hover_text(
                    "Settings panel: categories, search, reset with undo, problems (CHR-10)",
                );
            ui.selectable_value(&mut self.page, Sheet::TopBar, "Top bar")
                .on_hover_text("The top bar with its settings and the collapse ladder (CHR-8)");
        });
        if self.page == Sheet::Settings {
            let theme = ui.ctx().theme();
            self.settings.themed(ui, theme);
            return;
        }
        if self.page == Sheet::Panel {
            let theme = ui.ctx().theme();
            let height = ui.available_height() - 60.0;
            self.panel.themed(ui, theme, height);
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| match self.page {
            Sheet::Widgets => self.gallery.side_by_side(ui),
            Sheet::Props => self.props.side_by_side(ui),
            Sheet::Icons => self.icons.side_by_side(ui),
            Sheet::Panel | Sheet::Settings => {}
            Sheet::TopBar => self.top_bar.ui(ui),
        });
    }
}
