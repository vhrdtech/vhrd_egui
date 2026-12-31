//! The page: an eframe app on the canvas `page`.

use wasm_bindgen::{JsCast as _, JsValue};

/// Start the app on the page's canvas; what goes wrong is posted to the server.
pub fn start() {
    wasm_bindgen_futures::spawn_local(async {
        if let Err(e) = run().await {
            post("failed", format!("{e:?}").as_bytes());
        }
    });
}

async fn run() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let canvas = window
        .document()
        .and_then(|d| d.get_element_by_id("page"))
        .ok_or("no canvas")?
        .dyn_into::<web_sys::HtmlCanvasElement>()?;
    let query = window.location().search()?;
    let choice = ve_gpu::web::Choice::from_query(&query).unwrap_or_default();
    let options = eframe::WebOptions {
        wgpu_options: ve_gpu::web::configuration(choice),
        ..eframe::WebOptions::default()
    };
    eframe::WebRunner::new()
        .start(canvas, options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
        .await
}

/// Send `bytes` to the server the page came from.
fn post(to: &str, bytes: &[u8]) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    init.set_body(&js_sys::Uint8Array::from(bytes));
    // an answer that never comes is the runner's to notice
    drop(window.fetch_with_str_and_init(to, &init));
}

struct App {
    #[cfg(feature = "view3d")]
    shown: Shown,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ve_theme::setup(&cc.egui_ctx);
        Self {
            #[cfg(feature = "view3d")]
            shown: Shown::new(cc.wgpu_render_state.as_ref()),
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let Some(rs) = frame.wgpu_render_state() else {
            ui.label("no wgpu");
            return;
        };
        ui.label(ve_gpu::web::in_use(rs));
        #[cfg(feature = "view3d")]
        self.shown.ui(ui, rs);
    }
}

#[cfg(feature = "view3d")]
use shown::Shown;

#[cfg(feature = "view3d")]
mod shown {
    use egui::{Color32, Rect, Ui, pos2, vec2};
    use egui_wgpu::{RenderState, wgpu};
    use ve_view3d::{CellPage, View3d};

    use super::post;
    use crate::pictures::{self, Picture};
    use crate::read::Reading;

    /// Frames the time of a moving view is taken over.
    const TIMED: u32 = 120;

    /// The view that moves, the page of cells, and the pictures on their way to the server.
    pub(super) struct Shown {
        view: View3d,
        page: Option<CellPage>,
        reading: Option<Reading>,
        sent: usize,
        frames: u32,
        spent: web_time::Duration,
    }

    impl Shown {
        pub(super) fn new(rs: Option<&RenderState>) -> Self {
            Self {
                view: rs.map_or_else(View3d::without_gpu, pictures::view),
                page: rs.map(|rs| pictures::cells(rs, 1.0)),
                reading: None,
                sent: 0,
                frames: 0,
                spent: web_time::Duration::ZERO,
            }
        }

        pub(super) fn ui(&mut self, ui: &mut Ui, rs: &RenderState) {
            let time = ui.input(|i| i.time) as f32 * 0.2;
            let size = ui.available_size();
            ui.horizontal(|ui| {
                let start = web_time::Instant::now();
                self.view.parts = Some(pictures::parts(time));
                self.view.show_sized(ui, vec2(size.x * 0.5, size.y));
                self.spent += start.elapsed();
                self.frames += 1;
                if let Some(id) = self.page.as_mut().and_then(|p| p.texture_in(rs)) {
                    let side = ui.available_width().min(size.y);
                    let (rect, _) = ui.allocate_exact_size(vec2(side, side), egui::Sense::hover());
                    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    ui.painter().image(id, rect, whole, Color32::WHITE);
                }
            });
            self.send(rs);
            ui.ctx().request_repaint();
        }

        /// One picture after another, then the word that all are sent.
        fn send(&mut self, rs: &RenderState) {
            if let Some(reading) = &self.reading {
                if let Err(e) = rs.device.poll(wgpu::PollType::Poll) {
                    post("failed", format!("{e}").as_bytes());
                }
                let Some(pixels) = reading.take() else { return };
                let [w, h] = reading.size;
                let name = Picture::ALL[self.sent].name();
                post(&format!("picture/{name}/{w}/{h}"), &pixels);
                self.reading = None;
                self.sent += 1;
            } else if let Some(picture) = Picture::ALL.get(self.sent) {
                let texture = picture.draw(rs);
                self.reading = Some(Reading::start(rs, &texture));
            } else if self.frames == TIMED {
                let stats = self.view.stats();
                let mean = self.spent.as_secs_f64() * 1e3 / f64::from(self.frames);
                let words = format!(
                    "{}: {mean:.2} ms of a frame's CPU for {} moving parts, {} upload(s)",
                    ve_gpu::web::in_use(rs),
                    pictures::COUNT,
                    stats.uploads
                );
                post("done", words.as_bytes());
            }
        }
    }
}
