//! ve_basics calls (BAS-17): a simulated device behind promises. Its reading refreshes on a timer through a
//! `Feed`, commands go out beside it, a download tells its progress, and each call draws through
//! `calls::status`: a spinner once it takes long, its retries, a failure with Retry. The shell's Debug window
//! lists the calls in flight.
//!
//! Run: `cargo run -p ve_demo -- --page calls`

use std::fmt;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ve_basics::Repainter;
use ve_basics::calls::im_promise::{self, Progress, Promise, Runtime, Spec, Transient, Unit};
use ve_basics::calls::{Feed, status};
use ve_i18n::t;
use ve_theme::{ActionButton, UiExt as _};

/// The download's size.
const DOWNLOAD_BYTES: u64 = 48 << 20;
/// The download's steps, one progress report each.
const DOWNLOAD_STEPS: u32 = 24;
/// The longest answer time the page's slider sets.
const ANSWER_AFTER_MAX: Duration = Duration::from_secs(4);

/// What the simulated device answers.
pub enum Done {
    /// A reading, in tenths of a degree.
    Reading(u32),
    /// A command ran.
    Sent,
}

/// Why the simulated device failed a call.
#[derive(Debug, Clone, Copy)]
pub enum DeviceError {
    /// Busy: another try may get through.
    Busy,
    /// It refused the call: another try fails the same.
    Refused,
}

impl fmt::Display for DeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&match self {
            Self::Busy => t!("calls-busy"),
            Self::Refused => t!("calls-refused"),
        })
    }
}

impl std::error::Error for DeviceError {}

impl Transient for DeviceError {
    fn is_transient(&self) -> bool {
        matches!(self, Self::Busy)
    }
}

/// How the simulated device behaves, set by the page's controls.
#[derive(Clone, Copy)]
struct Behaviour {
    /// Every call waits this long before it answers.
    answer_after: Duration,
    /// Each call fails this many tries as busy, then answers.
    busy_tries: u8,
    /// Every call is refused.
    refuse: bool,
}

/// The simulated device: answers after its delay, busy for its first tries, refusing when told. Each try reads
/// the behaviour the page shows at that moment, so a Retry after clearing Refuse gets through.
#[derive(Clone)]
struct Device {
    runtime: Runtime,
    temperature: Arc<AtomicU32>,
    behaviour: Arc<Mutex<Behaviour>>,
}

impl Device {
    /// How the device behaves now.
    fn behaviour(&self) -> Behaviour {
        *self
            .behaviour
            .lock()
            .expect("no try panics while it holds the behaviour")
    }

    /// One try of a call: waits, then fails as `behaviour` says or answers with `answer`.
    fn attempt<T: Send + 'static, F: FnOnce() -> T + Send + 'static>(
        &self,
        tries: &Arc<AtomicU8>,
        answer: F,
    ) -> impl Future<Output = Result<T, DeviceError>> + Send + use<T, F> {
        let behaviour = self.behaviour();
        let tried = tries.fetch_add(1, Ordering::Relaxed);
        async move {
            wait(behaviour.answer_after).await;
            if behaviour.refuse {
                Err(DeviceError::Refused)
            } else if tried < behaviour.busy_tries {
                Err(DeviceError::Busy)
            } else {
                Ok(answer())
            }
        }
    }

    /// Reads the temperature: retried while the device is busy.
    fn read(&self) -> Promise<Done, DeviceError> {
        let tries = Arc::new(AtomicU8::new(0));
        let device = self.clone();
        Promise::call(&self.runtime, Spec::read("device.temperature"), move || {
            let temperature = Arc::clone(&device.temperature);
            device.attempt(&tries, move || {
                Done::Reading(temperature.load(Ordering::Relaxed))
            })
        })
    }

    /// Warms the device by half a degree: a command, run once.
    fn warm(&self) -> Promise<Done, DeviceError> {
        let tries = Arc::new(AtomicU8::new(0));
        let device = self.clone();
        Promise::call(&self.runtime, Spec::command("device.warm"), move || {
            let temperature = Arc::clone(&device.temperature);
            device.attempt(&tries, move || {
                temperature.fetch_add(5, Ordering::Relaxed);
                Done::Sent
            })
        })
    }

    /// Downloads the device's log, telling its progress: a read, retried while busy.
    fn download(&self) -> Promise<u64, DeviceError> {
        let tries = Arc::new(AtomicU8::new(0));
        let device = self.clone();
        Promise::call_with(
            &self.runtime,
            Spec::read("device.download"),
            move |progress: &Progress| {
                let progress = progress.clone();
                let behaviour = device.behaviour();
                let tried = tries.fetch_add(1, Ordering::Relaxed);
                async move {
                    let step = behaviour.answer_after / DOWNLOAD_STEPS;
                    for done in 1..=DOWNLOAD_STEPS {
                        wait(step).await;
                        let bytes = u64::from(done) * DOWNLOAD_BYTES / u64::from(DOWNLOAD_STEPS);
                        progress.set(bytes, Some(DOWNLOAD_BYTES), Unit::Bytes);
                        if behaviour.refuse && done == DOWNLOAD_STEPS / 2 {
                            return Err(DeviceError::Refused);
                        }
                    }
                    if tried < behaviour.busy_tries {
                        return Err(DeviceError::Busy);
                    }
                    Ok(DOWNLOAD_BYTES)
                }
            },
        )
    }
}

/// Waits `after` on the tokio runtime the calls run on; no wait at all for zero, so a test's manual runtime
/// needs no timer.
async fn wait(after: Duration) {
    if !after.is_zero() {
        tokio::time::sleep(after).await;
    }
}

/// The page's state: the device, how it behaves, the feed of its reading, the download.
pub struct Page {
    device: Device,
    behaviour: Behaviour,
    feed: Feed<Done, DeviceError>,
    reading: Option<u32>,
    /// Why the last command failed, until the next one is sent.
    warm_failed: Option<String>,
    download: Option<Promise<u64, DeviceError>>,
    downloaded: Option<u64>,
}

impl Page {
    /// The page on `runtime`, the device answering after `answer_after`.
    pub fn new(runtime: Runtime, answer_after: Duration) -> Self {
        let behaviour = Behaviour {
            answer_after,
            busy_tries: 0,
            refuse: false,
        };
        Self {
            device: Device {
                runtime,
                temperature: Arc::new(AtomicU32::new(234)),
                behaviour: Arc::new(Mutex::new(behaviour)),
            },
            behaviour,
            feed: Feed::new(Duration::from_secs(3)).with_commands_max(2),
            reading: None,
            warm_failed: None,
            download: None,
            downloaded: None,
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("calls-controls")
            .num_columns(2)
            .show(ui, |ui| {
                let name = ui
                    .label(t!("calls-answer-after"))
                    .on_hover_text(t!("calls-answer-after.tooltip"));
                let mut seconds = self.behaviour.answer_after.as_secs_f64();
                let max = ANSWER_AFTER_MAX.as_secs_f64();
                if ui
                    .add(egui::Slider::new(&mut seconds, 0.0..=max).suffix(" s"))
                    .labelled_by(name.id)
                    .changed()
                {
                    self.behaviour.answer_after = Duration::try_from_secs_f64(seconds)
                        .map_or(ANSWER_AFTER_MAX, |d| d.min(ANSWER_AFTER_MAX));
                }
                ui.end_row();
                let name = ui
                    .label(t!("calls-busy-tries"))
                    .on_hover_text(t!("calls-busy-tries.tooltip"));
                ui.add(egui::Slider::new(&mut self.behaviour.busy_tries, 0..=6))
                    .labelled_by(name.id);
                ui.end_row();
            });
        ui.switch(&mut self.behaviour.refuse, t!("calls-refuse"))
            .on_hover_text(t!("calls-refuse.tooltip"));
    }

    fn reading(&mut self, ui: &mut egui::Ui) {
        ui.section_header(t!("calls-reading"), t!("calls-reading.tooltip"));
        let device = self.device.clone();
        for done in self.feed.poll(ui.ctx(), || device.read()) {
            match done {
                Ok(Done::Reading(tenths)) => self.reading = Some(tenths),
                Ok(Done::Sent) => {}
                Err(failure) => self.warm_failed = Some(failure.to_string()),
            }
        }
        match self.reading {
            Some(tenths) => ui.label(t!("calls-temperature", degrees = f64::from(tenths) / 10.0)),
            None => ui.weak(t!("calls-no-reading")),
        };
        if let Some(reading) = self.feed.reading_mut() {
            status(ui, reading, &t!("calls-reading-label"));
        }
        let why = self.feed.is_full().then(|| t!("calls-warm.full"));
        let warm = ui.add(
            ActionButton::new(t!("calls-warm"), t!("calls-warm.tooltip")).disabled_because(why),
        );
        if warm.clicked() {
            let device = self.device.clone();
            self.warm_failed = self
                .feed
                .send(move || device.warm())
                .err()
                .map(|full| full.to_string());
        }
        for command in self.feed.commands_mut() {
            status(ui, command, &t!("calls-warm-label"));
        }
        if let Some(reason) = &self.warm_failed {
            let error = ui.visuals().error_fg_color;
            ui.colored_label(error, t!("calls-warm-failed", reason = reason.as_str()));
        }
    }

    fn download(&mut self, ui: &mut egui::Ui) {
        ui.section_header(t!("calls-download"), t!("calls-download.tooltip"));
        if let Some(download) = &mut self.download
            && let Some(bytes) = download.take_ready()
        {
            self.downloaded = Some(bytes);
            self.download = None;
        }
        ui.horizontal(|ui| {
            let running = self.download.as_mut().is_some_and(Promise::is_waiting);
            let why = running.then(|| t!("calls-download-start.running"));
            let start = ActionButton::new(
                t!("calls-download-start"),
                t!("calls-download-start.tooltip"),
            )
            .disabled_because(why);
            if ui.add(start).clicked() {
                self.download = Some(self.device.download());
            }
            let why = (!running).then(|| t!("calls-download-cancel.idle"));
            let cancel = ActionButton::new(
                t!("calls-download-cancel"),
                t!("calls-download-cancel.tooltip"),
            )
            .disabled_because(why);
            if ui.add(cancel).clicked() {
                self.download = None;
            }
        });
        if let Some(download) = &mut self.download {
            status(ui, download, &t!("calls-download-label"));
        } else if let Some(bytes) = self.downloaded {
            ui.label(t!("calls-downloaded", mib = bytes >> 20));
        }
    }
}

impl super::Page for Page {
    fn ui(&mut self, ui: &mut egui::Ui) {
        ui.muted_label(t!("calls-intro"));
        ui.add_space(8.0);
        self.controls(ui);
        *self
            .device
            .behaviour
            .lock()
            .expect("no try panics while it holds the behaviour") = self.behaviour;
        self.reading(ui);
        self.download(ui);
    }
}

/// The page in place of [`Page`] when the demo has no runtime for calls: it says why.
pub struct Unavailable(pub String);

impl super::Page for Unavailable {
    fn ui(&mut self, ui: &mut egui::Ui) {
        ui.weak(t!("calls-unavailable", reason = self.0.as_str()));
    }
}

/// The demo's runtime for calls: a tokio runtime of one worker, and the promise runtime on it that wakes the
/// window.
pub struct Session {
    tokio: tokio::runtime::Runtime,
    runtime: Runtime,
}

impl Session {
    /// Starts the worker; answers wake `ctx` while the app's shell lives.
    ///
    /// # Errors
    ///
    /// The OS refused the worker thread.
    pub fn start(ctx: &egui::Context) -> std::io::Result<Self> {
        let tokio = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("ve_demo-calls")
            .enable_time()
            .build()?;
        let repainter = Repainter::new(ctx.clone());
        let runtime = Runtime::tokio(
            tokio.handle().clone(),
            im_promise::Wake::from_fn(move || repainter.repaint()),
            im_promise::Settings::default(),
        );
        Ok(Self { tokio, runtime })
    }

    /// The promise runtime, for the page and the shell's Debug window.
    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }

    /// The tokio runtime the calls run on.
    pub fn tokio(&self) -> &tokio::runtime::Runtime {
        &self.tokio
    }
}
