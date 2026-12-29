//! ve_report_ui: the window of a bug report on a made-up capture, and the saved file as a report from outside.
//! It saves, opens and sends nothing: "Save as a file…" reads the packed bytes back into the second view.

use std::io;

use egui::Ui;
use ve_i18n::t;
use ve_report_ui::{Draft, Off, Outside, PictureSwitch, PictureWanted, Request, Ways};
use ve_theme::Tone;
use ve_theme::props::{Segmented, notice};
use vhrd_report::{App, Body, Field, Kind, Packed, Part, UtcSeconds, read};

/// Size of the made-up picture, pixels.
const PICTURE: [u32; 2] = [960, 300];
/// Where its terminal starts, pixels from the top.
const TERMINAL_TOP: u32 = 200;
/// How many lines the made-up log has.
const LOG_LINES: usize = 200;

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Draft,
    Outside,
}

/// The page: a draft, and the last file it saved.
pub struct Page {
    view: View,
    draft: Draft,
    ways: Ways,
    outside: Option<Outside>,
    /// What the last request would have done.
    said: Option<String>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            view: View::Draft,
            draft: draft(),
            ways: Ways {
                issue: Ok("vhrdtech/vhrd_egui".to_owned()),
                private: Err(Off::NoInbox),
                file: Ok(()),
            },
            outside: None,
            said: None,
        }
    }
}

impl super::Page for Page {
    fn ui(&mut self, ui: &mut Ui) {
        self.views(ui);
        if let Some(said) = &self.said {
            notice(ui, Tone::Neutral, said.as_str());
        }
        match (self.view, &mut self.outside) {
            (View::Outside, Some(outside)) => outside.show(ui),
            _ => {
                if let Some(request) = self.draft.show(ui, &self.ways) {
                    self.carry_out(request);
                }
            }
        }
    }
}

impl Page {
    fn views(&mut self, ui: &mut Ui) {
        Segmented::new(&mut self.view)
            .id_salt("report-view")
            .item(View::Draft, t!("report-draft"), t!("report-draft.tooltip"))
            .item(
                View::Outside,
                t!("report-outside"),
                t!("report-outside.tooltip"),
            )
            .show(ui);
        if self.view == View::Outside && self.outside.is_none() {
            // nothing saved yet: the view shows the report as it stands
            self.outside = Some(Outside::new(self.draft.report()));
        }
    }

    fn carry_out(&mut self, request: Request) {
        match request {
            Request::Picture(wanted) => {
                let png = picture(&wanted).map_err(|e| e.to_string());
                self.draft.picture_drawn(&wanted, png);
            }
            Request::Issue { address, .. } => {
                self.said = Some(t!("report-issue", address = address));
            }
            Request::Send(_) => self.said = None,
            Request::Save(report) => self.open(&report),
        }
    }

    /// Reads the packed bytes back, as a second app would from the file.
    fn open(&mut self, report: &Packed) {
        match read(report.bytes()) {
            Ok(outside) => {
                self.outside = Some(Outside::new(outside));
                self.said = Some(t!("report-saved", name = report.file_name()));
            }
            Err(e) => self.draft.not_saved(e.to_string()),
        }
    }
}

fn draft() -> Draft {
    let app = App {
        id: "demo".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        commit: "a1b2c3d".to_owned(),
    };
    let versions = [
        ("demo", env!("CARGO_PKG_VERSION")),
        ("system", "Linux"),
        ("graphics", "wgpu, Vulkan"),
    ];
    let samples = Body::Text(
        "time      rail\n0.000 s   3.301 V\n0.001 s   2.874 V\n0.002 s   3.299 V".to_owned(),
    );
    let log = (0..LOG_LINES)
        .map(|n| format!("16:{:02}:{:02} capture: block {n} read", n / 60, n % 60))
        .collect();
    Draft::new(app, UtcSeconds(1_798_136_405))
        .with_picture(vec![
            PictureSwitch::new(
                "recorded",
                t!("report-recorded"),
                t!("report-recorded.tooltip"),
                Kind::Recorded,
            ),
            PictureSwitch::new(
                "terminal",
                t!("report-terminal"),
                t!("report-terminal.tooltip"),
                Kind::Terminal,
            ),
        ])
        .with_part(Part::new(
            "context",
            t!("report-context"),
            Kind::Plain,
            Body::Text("A capture of one rail was running.".to_owned()),
        ))
        .with_part(Part {
            on: false,
            ..Part::new("samples", t!("report-samples"), Kind::Recorded, samples)
        })
        .with_versions(
            versions
                .map(|(name, value)| Field {
                    name: name.to_owned(),
                    value: value.to_owned(),
                })
                .to_vec(),
        )
        .with_part(Part::new(
            "log",
            t!("report-log"),
            Kind::Plain,
            Body::Lines(log),
        ))
}

/// The made-up app: a square wave on top, lines of a terminal below, each blank unless `wanted` has it.
fn picture(wanted: &PictureWanted) -> io::Result<Vec<u8>> {
    let (has_wave, has_terminal) = (wanted.is_on("recorded"), wanted.is_on("terminal"));
    let [width, height] = PICTURE;
    let pixel = |x: u32, y: u32| -> [u8; 3] {
        if y < TERMINAL_TOP {
            let is_high = (x / 80).is_multiple_of(2);
            let level = if is_high { 50 } else { 150 };
            let is_edge = x % 80 < 3 && (50..=152).contains(&y);
            if has_wave && (is_edge || (level..level + 3).contains(&y)) {
                [90, 200, 140]
            } else {
                [24, 28, 34]
            }
        } else {
            let (row, column) = ((y - TERMINAL_TOP) / 16, x / 9);
            let is_ink = y % 16 < 9
                && x % 9 < 6
                && column < 30 + row * 11
                && !(column + row).is_multiple_of(7);
            if has_terminal && is_ink {
                [200, 200, 190]
            } else {
                [10, 12, 14]
            }
        }
    };
    let pixels: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).flat_map(move |x| pixel(x, y)))
        .collect();
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    Ok(png)
}
