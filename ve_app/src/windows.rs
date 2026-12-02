//! The shell's own windows: Settings (CHR-10's panel), About (the app menu, BAS-4), Debug (WID-8).

use egui::{Ui, Window};
use egui_tiles::Behavior as _;
use ve_dash::ProgressStrip;
use ve_frame::{SlotId, ViewportSlot};
use ve_theme::props::Segmented;
use ve_theme::settings::{Setting, SettingsPanel, SettingsUi};
use ve_theme::topbar::{BadgePlace, FieldMode, MenuButton, MenuStyle, WindowControls};
use ve_theme::{Density, LightStyle};
use ve_widget::context::Context;

use crate::state::{State, Widgets};
use crate::tiles::{Behavior, Pass};
use crate::{PALETTE_NOT_BUILT, Shell, ShellOptions};

/// The Settings window's size when it first opens, points.
const SETTINGS_SIZE: [f32; 2] = [720.0, 480.0];

/// Draw whichever windows are open.
pub(crate) fn show(ctx: &egui::Context, shell: &mut Shell) {
    let about = shell.state.windows.about;
    if about {
        let mut open = true;
        Window::new("About")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(320.0);
                shell.app_menu().contents(ui);
            });
        shell.state.windows.about = open;
    }
    let Shell {
        state,
        behavior,
        options,
        cx,
        look,
        ..
    } = shell;
    let mut open = state.windows.settings;
    Window::new("Settings")
        .open(&mut open)
        .collapsible(true)
        .default_size(SETTINGS_SIZE)
        .show(ctx, |ui| settings(ui, state, options, cx, look));
    state.windows.settings = open;
    let windows = &mut state.windows;
    Window::new("Debug")
        .open(&mut windows.debug)
        .collapsible(true)
        .scroll([true, true])
        .show(ctx, |ui| {
            debug(ui, &mut state.tree, &mut state.widgets, behavior)
        });
}

/// The settings: appearance (theme, colours, density, lights), the top bar, the bottom bar, the app's own.
fn settings(
    ui: &mut Ui,
    state: &mut State,
    options: &mut ShellOptions,
    cx: &Context,
    look: &ve_theme::Look,
) {
    let State {
        settings_page,
        colors,
        density,
        lights,
        top_bar,
        bottom_bar,
        ..
    } = state;
    let app_name = options.app_name.clone();
    let app_settings = &mut options.settings;
    let _ =
        SettingsPanel::new("ve_app.settings").show(ui, settings_page, |s| {
            s.category(
                "appearance",
                "Appearance",
                "Theme, colours, density and status lights",
                |s| {
                    s.section("Look", |s| {
                        s.row(
                            Setting::new("appearance.theme", "Theme")
                                .description("Follow the system, or force dark or light")
                                .keywords(&["dark", "light"]),
                            egui::widgets::global_theme_preference_buttons,
                        );
                        s.row(
                            Setting::new("appearance.colours", "Colours")
                                .description(
                                    "Where the accent, background and text colours come from",
                                )
                                .keywords(&["accent", "desktop", "brand", "omarchy"]),
                            |ui| {
                                if let Some(source) = look.ui(ui) {
                                    *colors = source;
                                }
                            },
                        );
                        choice(
                            s,
                            Setting::new("appearance.density", "Density")
                                .description("How much room the bars, rows and panels take (S3)")
                                .default_text("Comfortable"),
                            density,
                            &Density::default(),
                            &[
                                (
                                    Density::Comfortable,
                                    "Comfortable",
                                    "The roomy sizes (the pick)",
                                ),
                                (
                                    Density::Compact,
                                    "Compact",
                                    "Every size 4 px smaller, text 12",
                                ),
                            ],
                        );
                        choice(
                            s,
                            Setting::new("appearance.lights", "Status lights")
                                .description("How status lights are drawn (S29)")
                                .default_text("Perforated"),
                            lights,
                            &LightStyle::default(),
                            &[
                                (
                                    LightStyle::Perforated,
                                    "Perforated",
                                    "Holes lit from behind (the pick)",
                                ),
                                (LightStyle::Dot, "Dot", "A plain filled dot"),
                            ],
                        );
                    });
                },
            );
            s.category(
                "top_bar",
                "Top bar",
                "Menus, command field, badge, window controls",
                |s| {
                    s.section("Top bar", |s| {
                        let d = ve_theme::topbar::TopBarSettings::default();
                        choice(
                            s,
                            Setting::new("top_bar.menus", "Menus")
                                .description("How the menus show (S1)")
                                .default_text("Row and field"),
                            &mut top_bar.menu_style,
                            &d.menu_style,
                            &[
                                (
                                    MenuStyle::RowAndField,
                                    "Row and field",
                                    "The menu row and the command field",
                                ),
                                (
                                    MenuStyle::Classic,
                                    "Classic",
                                    "A menu row; the document as a title",
                                ),
                                (
                                    MenuStyle::Button,
                                    "One button",
                                    "Every menu behind one button",
                                ),
                            ],
                        );
                        choice(
                            s,
                            Setting::new("top_bar.field", "Command field")
                                .description(format!(
                                    "The field in the centre (S13, S24). {PALETTE_NOT_BUILT}."
                                ))
                                .default_text("None"),
                            &mut top_bar.field,
                            &FieldMode::None,
                            &[
                                (FieldMode::None, "None", "No field; the centre stays free"),
                                (
                                    FieldMode::Document,
                                    "Document",
                                    "The document's name and its unsaved dot",
                                ),
                                (
                                    FieldMode::Search,
                                    "Search",
                                    "Always \"Search or run a command\"",
                                ),
                            ],
                        );
                        choice(
                            s,
                            Setting::new("top_bar.menu_button", "Collapsed menu button")
                                .description("What the menu button is when the menus fold (S23)")
                                .default_text("The name"),
                            &mut top_bar.menu_button,
                            &d.menu_button,
                            &[
                                (MenuButton::Name, "Name", "The app's name"),
                                (MenuButton::Mark, "Mark", "The logo"),
                                (MenuButton::Dots, "Dots", "A grid of dots"),
                                (MenuButton::Word, "Word", "The word Menu"),
                                (MenuButton::Lines, "Lines", "Three lines"),
                            ],
                        );
                        choice(
                            s,
                            Setting::new("top_bar.badge", "Build badge")
                                .description("Where the build badge sits (S5)")
                                .default_text("Right end"),
                            &mut top_bar.badge,
                            &d.badge,
                            &[
                                (
                                    BadgePlace::Right,
                                    "Right end",
                                    "Before the theme and settings buttons",
                                ),
                                (
                                    BadgePlace::ByName,
                                    "By the name",
                                    "Right after the app's name",
                                ),
                            ],
                        );
                        choice(
                            s,
                            Setting::new("top_bar.window_controls", "Window controls")
                                .description("Minimise, maximise and close drawn by the app (S4)")
                                .default_text("Automatic"),
                            &mut top_bar.window_controls,
                            &d.window_controls,
                            &[
                                (
                                    WindowControls::Auto,
                                    "Automatic",
                                    "None under a tiling window manager",
                                ),
                                (WindowControls::Ours, "Ours", "The app's own buttons"),
                                (WindowControls::System, "System", "The system's title bar"),
                                (WindowControls::None, "None", "No controls at all"),
                            ],
                        );
                    });
                },
            );
            s.category(
                "bottom_bar",
                "Bottom bar",
                "Progress strip and readouts",
                |s| {
                    s.section("Bottom bar", |s| {
                        choice(
                            s,
                            Setting::new("bottom_bar.strip", "Progress strip")
                                .description("Along the bar's top edge while jobs run (S8)")
                                .default_text("Vernier"),
                            &mut bottom_bar.strip,
                            &ProgressStrip::default(),
                            &[
                                (
                                    ProgressStrip::Vernier,
                                    "Vernier",
                                    "Ticks with a vernier at the progress point",
                                ),
                                (ProgressStrip::Plain, "Plain", "A plain line"),
                                (
                                    ProgressStrip::Off,
                                    "Off",
                                    "No strip; the job item still shows progress",
                                ),
                            ],
                        );
                        s.custom("bottom_bar.readouts", &["readouts", "frame", "hide"], |ui| {
                    ui.weak("Readouts: right click the bottom bar to show or hide each (S10).");
                });
                    });
                },
            );
            if let Some(app) = app_settings {
                s.category("app", &app_name, "Settings of this app", |s| {
                    s.custom("app.settings", &[], |ui| app(ui, cx));
                });
            }
        });
}

/// A row of a segmented choice bound to its default.
fn choice<T: Clone + PartialEq + Send + Sync + 'static>(
    s: &mut SettingsUi<'_>,
    setting: Setting,
    value: &mut T,
    default: &T,
    items: &[(T, &str, &str)],
) {
    s.value(setting, value, default, |ui, v| {
        let mut seg = Segmented::new(v);
        for (item, label, tip) in items {
            seg = seg.item(item.clone(), *label, *tip);
        }
        seg.show(ui)
    });
}

fn debug(
    ui: &mut Ui,
    tree: &mut crate::state::Tree,
    widgets: &mut Widgets,
    behavior: &mut Behavior,
) {
    ui.collapsing("Tab bars", |ui| behavior.settings_ui(ui));
    // Only the titles are asked of this pass; nothing is drawn or picked through it.
    let (moves, mut picked) = (ve_frame::Moves::default(), Vec::new());
    let mut pass = Pass {
        behavior,
        widgets,
        moves: &moves,
        picked: &mut picked,
        viewport: ViewportSlot::MAIN,
    };
    ui.collapsing("Active tiles", |ui| {
        for tile_id in tree.active_tiles() {
            let name = pass.tab_title_for_tile(&tree.tiles, tile_id);
            ui.label(format!("{} - {tile_id:?}", name.text()));
        }
    });
    ui.collapsing("Tile tree", |ui| {
        if let Some(root) = tree.root() {
            tree_ui(ui, &mut pass, &mut tree.tiles, root);
        }
    });
    ui.collapsing("egui", |ui| ui.ctx().clone().inspection_ui(ui));
}

/// One tile with its visibility and container kind, then its children.
fn tree_ui(
    ui: &mut Ui,
    behavior: &mut Pass<'_>,
    tiles: &mut egui_tiles::Tiles<SlotId>,
    tile_id: egui_tiles::TileId,
) {
    // The title before the tile is taken out below.
    let text = format!(
        "{} - {tile_id:?}",
        behavior.tab_title_for_tile(tiles, tile_id).text()
    );
    // Take the tile out to borrow the rest of `tiles` for the children.
    let Some(mut tile) = tiles.remove(tile_id) else {
        log::debug!("ve_app: missing tile {tile_id:?}");
        return;
    };
    egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        ui.id().with((tile_id, "tree")),
        true,
    )
    .show_header(ui, |ui| {
        ui.label(text);
        let mut visible = tiles.is_visible(tile_id);
        ui.checkbox(&mut visible, "Visible")
            .on_hover_text("Hide the tile without closing it");
        tiles.set_visible(tile_id, visible);
    })
    .body(|ui| {
        if let egui_tiles::Tile::Container(container) = &mut tile {
            let mut kind = container.kind();
            egui::ComboBox::from_label("Kind")
                .selected_text(format!("{kind:?}"))
                .show_ui(ui, |ui| {
                    for k in egui_tiles::ContainerKind::ALL {
                        ui.selectable_value(&mut kind, k, format!("{k:?}"));
                    }
                })
                .response
                .on_hover_text("Tabs, horizontal or vertical split, or grid");
            if kind != container.kind() {
                container.set_kind(kind);
            }
            for child in container.children_vec() {
                tree_ui(ui, behavior, tiles, child);
            }
        }
    });
    tiles.insert(tile_id, tile);
}
