//! The Debug window's sections of the tiles (WID-8): tab bar settings, the active tiles, the tile tree.

use egui::Ui;
use egui_tiles::Behavior as _;
use ve_frame::{SlotId, ViewportSlot};
use ve_theme::UiExt;

use crate::state::{Tree, Widgets};
use crate::tiles::{Behavior, Pass};

/// The tiles' sections, above egui's own.
pub(crate) fn debug(ui: &mut Ui, tree: &mut Tree, widgets: &mut Widgets, behavior: &mut Behavior) {
    ui.collapsing("Tab bars", |ui| behavior.settings_ui(ui));
    // Only the titles are asked of this pass; nothing is drawn or picked through it.
    let (moves, mut picked) = (ve_frame::Moves::default(), Vec::new());
    let mut pass = Pass {
        behavior,
        views: &mut crate::views::NoViews,
        widgets,
        moves: &moves,
        picked: &mut picked,
        viewport: ViewportSlot::MAIN,
        desk: 0,
        bar: crate::tab::BarLook::of(ui),
        bar_tabs: 0,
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
        ui.scope_id().with((tile_id, "tree")),
        true,
    )
    .show_header(ui, |ui| {
        ui.label(text);
        let mut visible = tiles.is_visible(tile_id);
        ui.check(&mut visible, "Visible")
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
