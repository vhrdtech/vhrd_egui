//! The command palette's gallery sheet: the sheet in the layout with a query typed, and a button that opens it
//! over the window as an app does.

use egui::{Margin, Theme, Ui};
use ve_basics::actions::{Action, Actions};

use super::{Anchor, CommandPalette, Group, Item, PaletteState, Picked};
use crate::icons::ph;
use crate::{Tokens, UiExt};

/// The query the inline sheet starts with.
const QUERY: &str = "spec";

/// State of the palette's gallery sheet, one palette per theme.
pub struct PaletteGallery {
    inline: [PaletteState; 2],
    modal: [PaletteState; 2],
    actions: [Actions; 2],
    last: String,
}

impl Default for PaletteGallery {
    fn default() -> Self {
        let mut inline = [PaletteState::default(), PaletteState::default()];
        for s in &mut inline {
            s.set_query(QUERY);
        }
        Self {
            inline,
            modal: Default::default(),
            actions: [sample_actions(), sample_actions()],
            last: String::new(),
        }
    }
}

/// The commands of a sample signal viewer, one of them disabled.
pub(crate) fn sample_actions() -> Actions {
    let list = [
        Action::new("track.spectrogram", "Show spectrogram")
            .group("Track")
            .icon("waveform")
            .keys(&["Ctrl+Alt+S"])
            .help("Adds the spectrogram lane under the selected track"),
        Action::new("run.levels", "Rebuild spectrogram levels")
            .group("Run")
            .icon("arrows-clockwise")
            .help("Recomputes the zoom levels of every spectrogram from the samples"),
        Action::new("app.spectrum_settings", "Spectrogram settings…")
            .group("Settings")
            .icon("gear-six"),
        Action::new("file.save", "Save")
            .group("File")
            .icon("floppy-disk")
            .keys(&["Ctrl+S"]),
        Action::new("edit.undo", "Undo")
            .group("Edit")
            .icon("arrow-u-up-left")
            .keys(&["Ctrl+Z"]),
        Action::new("edit.redo", "Redo")
            .group("Edit")
            .icon("arrow-u-up-right")
            .keys(&["Ctrl+Shift+Z"]),
        crate::topbar::palette_action(),
    ];
    let mut a = Actions::from_list(list);
    // spirit-level: allow(ui-disabled-without-reason) the Err is the reason the palette shows in the row
    a.set_enabled(
        "edit.redo",
        Err("Nothing to redo: the last step was undone already".into()),
    );
    a
}

/// The sample viewer's tracks and pages.
pub(crate) fn sample_groups() -> [Group<'static>; 2] {
    [
        Group::new("Tracks", '#')
            .item(
                Item::new("phase-current", "phase current")
                    .detail("dev0 · motor")
                    .icon(ph::PULSE),
            )
            .item(
                Item::new("rf-spectrum", "rf · spectrum")
                    .detail("sdr0")
                    .icon(ph::WAVEFORM),
            )
            .item(
                Item::new("bus-voltage", "bus voltage")
                    .detail("dev0 · supply")
                    .icon(ph::PULSE),
            ),
        Group::new("Pages", '@')
            .item(
                Item::new("waterfall", "Waterfall")
                    .detail("rf · spectrum")
                    .icon(ph::BROWSER)
                    .keys(&["Ctrl", "3"]),
            )
            .item(
                Item::new("overview", "Spectra overview")
                    .detail("all tracks")
                    .icon(ph::BROWSER),
            )
            .item(
                Item::new("export", "Export")
                    .icon(ph::BROWSER)
                    .disabled_because("No capture open: open or record one first"),
            ),
    ]
}

impl PaletteGallery {
    /// The sheet dark and light side by side.
    pub fn side_by_side(&mut self, ui: &mut Ui) {
        ui.columns(2, |cols| {
            for (col, theme) in cols.iter_mut().zip([Theme::Dark, Theme::Light]) {
                col.push_id(theme, |ui| self.themed(ui, theme));
            }
        });
    }

    /// The sheet in one theme, on that theme's background.
    pub fn themed(&mut self, ui: &mut Ui, theme: Theme) {
        ui.set_style(ui.ctx().style_of(theme));
        let t = Tokens::of(ui.ctx(), theme);
        let i = usize::from(theme == Theme::Light);
        egui::Frame::new()
            .fill(t.colors.bg)
            .inner_margin(Margin::same(t.space.l as i8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                self.sheet(ui, i);
            });
    }

    /// The sheet in the `Ui`'s current theme.
    pub fn ui(&mut self, ui: &mut Ui) {
        let i = usize::from(!ui.visuals().dark_mode);
        self.sheet(ui, i);
    }

    fn sheet(&mut self, ui: &mut Ui, i: usize) {
        ui.section_header(
            "Command palette",
            "One search over the commands, tracks and pages (CHR-19): Ctrl K or the top bar's field opens it",
        );
        let open = ui
            .button("Open the palette…")
            .on_hover_text("Opens it over the window under this button, as Ctrl K does in an app");
        if open.clicked() {
            self.modal[i].open(Anchor::below(&open));
        }
        let picked = CommandPalette::new()
            .id_salt(i)
            .actions(&mut self.actions[i])
            .groups(sample_groups())
            .show(ui.ctx(), &mut self.modal[i])
            .picked;
        self.note(picked);
        let gap = ui.tokens().space.m;
        ui.add_space(gap);
        let picked = CommandPalette::new()
            .id_salt(i)
            .actions(&mut self.actions[i])
            .groups(sample_groups())
            .show_inline(ui, &mut self.inline[i])
            .picked;
        self.note(picked);
        self.actions[i].take_fired();
        if !self.last.is_empty() {
            ui.muted_label(format!("Last: {}", self.last));
        }
    }

    fn note(&mut self, picked: Option<Picked>) {
        match picked {
            Some(Picked::Action(id)) => self.last = format!("ran {id}"),
            Some(Picked::Item { group, id }) => self.last = format!("opened {id} in {group}"),
            None => {}
        }
    }
}
