//! The Debug window's Memory section (BAS-13): each part's bytes, a button per trim level, what the last trim
//! did. The trim itself runs after the windows ([`crate::Shell::trim_with`]), outside any window's closure.

use egui::{Grid, Ui};
use ve_basics::trim::{self, Owned, PartBytes, TrimLevel, TrimReport, bytes_text};
use ve_theme::UiExt;

use crate::Body;

/// The Memory section's state.
#[derive(Default)]
pub(crate) struct Memory {
    /// A trim its buttons asked for, run once the windows are drawn.
    pub(crate) request: Option<TrimLevel>,
    /// What the last trim did, from the buttons or the app.
    pub(crate) last: Option<TrimReport>,
}

/// Every part's bytes now: the context's registry, then the body's, then the app's own under its name.
pub(crate) fn parts(
    ctx: &egui::Context,
    body: &dyn Body,
    app: Option<(&str, &dyn Owned)>,
) -> Vec<PartBytes> {
    let mut parts = trim::parts(ctx);
    body.memory(&mut parts);
    if let Some((name, app)) = app {
        parts.push(PartBytes {
            name: name.to_owned(),
            bytes: app.bytes(),
        });
    }
    parts
}

fn bytes(n: usize) -> String {
    bytes_text(u64::try_from(n).unwrap_or(u64::MAX))
}

/// The section: `parts` is asked only while it is open.
pub(crate) fn section(ui: &mut Ui, memory: &mut Memory, parts: impl FnOnce() -> Vec<PartBytes>) {
    ui.collapsing("Memory", |ui| {
        let parts = parts();
        Grid::new("ve_shell_memory_parts")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for p in &parts {
                    ui.label(&p.name);
                    ui.label(bytes(p.bytes));
                    ui.end_row();
                }
                ui.strong("Total");
                ui.strong(bytes(parts.iter().map(|p| p.bytes).sum()));
                ui.end_row();
            });
        ui.horizontal(|ui| {
            for level in TrimLevel::ALL {
                if ui
                    .button(format!("Trim ({})", level.name()))
                    .on_hover_text(level.text())
                    .clicked()
                {
                    memory.request = Some(level);
                }
            }
        });
        let Some(report) = &memory.last else {
            ui.muted_label("Not trimmed yet");
            return;
        };
        ui.label(format!(
            "Last trim ({}): {} freed",
            report.level.name(),
            bytes(report.freed())
        ));
        Grid::new("ve_shell_memory_report")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for p in &report.parts {
                    ui.label(&p.name);
                    ui.label(format!("{} → {}", bytes(p.before), bytes(p.after)));
                    ui.end_row();
                }
            });
        if let Some(heap) = report.heap {
            ui.muted_label(format!("Heap: {}", heap.text()));
        }
        let rss = |r: Option<u64>| r.map_or_else(|| "unknown".to_owned(), bytes_text);
        ui.muted_label(format!(
            "Resident memory: {} → {}",
            rss(report.rss_before),
            rss(report.rss_after)
        ));
    });
}
