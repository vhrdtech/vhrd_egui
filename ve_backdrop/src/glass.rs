//! Emulated transparency (BACK-2): where the compositor does not blur what is behind the window, a blurred
//! copy of the desktop wallpaper is drawn under the grid instead, dimmed by the theme's background colour.
//!
//! The wallpaper is found and decoded on a worker thread ([`crate::wallpaper`]); the UI thread only polls,
//! blurs the small copy (about a millisecond, when the blur setting changes) and draws one textured
//! rectangle, which works on every backend.
//!
//! The copy and the texture are a part of the trim registry (`ve_basics::trim`, BAS-13), named [`TRIM_NAME`]: a
//! hidden trim drops the decoded copy and keeps the texture (a blur change then decodes again), a pressure trim
//! drops both and the next frame decodes again.
//!
//! All of it belongs to the window, that is to its context. A backdrop drawn in another one takes the decoded copy
//! along and leaves the texture, the trim registry and the wake of the old one.

use std::path::PathBuf;

use egui::{Color32, Context, Rect, Shape, Vec2, pos2};

use crate::Settings;
use crate::position::{Placement, PositionProvider};

/// The wallpaper's name in the trim registry's report.
pub const TRIM_NAME: &str = "ve_backdrop wallpaper";

/// What the emulated transparency is doing, for a settings window to show (`text` says it in words).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GlassStatus {
    /// [`crate::Settings::glass`] is off.
    Off,
    /// Built without the `glass` feature, or a platform without files (wasm).
    Unsupported,
    /// Looking for the wallpaper and decoding it.
    Loading,
    /// The blurred wallpaper is drawn.
    Shown {
        /// The wallpaper file.
        path: PathBuf,
        /// Whether the window's position on the screen is known, so the copy lines up with the real one.
        aligned: bool,
        /// Width and height the wallpaper was decoded at: the working resolution chosen for the current
        /// blur and monitor (sharp and full size at no blur, smaller as the blur grows).
        working: [usize; 2],
    },
    /// No wallpaper was found on this desktop; name one with `Backdrop::set_wallpaper` or `VE_WALLPAPER`.
    NoWallpaper,
    /// The wallpaper could not be read.
    Failed {
        /// The file that was tried.
        path: PathBuf,
        /// What went wrong.
        error: String,
    },
}

impl GlassStatus {
    /// The status as a sentence.
    pub fn text(&self) -> String {
        match self {
            Self::Off => "off".to_owned(),
            Self::Unsupported => {
                "not available: built without wallpaper support, or the platform has no files"
                    .to_owned()
            }
            Self::Loading => "reading the wallpaper…".to_owned(),
            Self::Shown {
                path,
                aligned,
                working,
            } => format!(
                "showing {} at {}×{} ({})",
                path.display(),
                working[0],
                working[1],
                if *aligned {
                    "lined up with the desktop"
                } else {
                    "fitted to the window: this window system does not tell where the window is"
                }
            ),
            Self::NoWallpaper => {
                "no wallpaper found on this desktop: name one with VE_WALLPAPER".to_owned()
            }
            Self::Failed { path, error } => format!("could not read {}: {error}", path.display()),
        }
    }
}

/// The part of a wallpaper (UV, 0-1) that belongs under `rect`.
///
/// The wallpaper covers the monitor the way desktops show it (scaled to fill, centred, the overflow cut
/// off). With the monitor's size and the window's place on it known, `rect` (in window coordinates) gets the
/// piece that is really behind it; otherwise the wallpaper covers `rect` itself.
pub(crate) fn wallpaper_uv(aspect: f32, placed: Option<(Vec2, Rect)>, rect: Rect) -> Rect {
    let (screen, area) = match placed {
        Some((monitor, window)) if monitor.x > 0.0 && monitor.y > 0.0 => {
            // On a second monitor of the same size the picture repeats.
            let origin = pos2(
                window.min.x.rem_euclid(monitor.x),
                window.min.y.rem_euclid(monitor.y),
            );
            (monitor, rect.translate(origin.to_vec2()))
        }
        _ => (
            rect.size(),
            Rect::from_min_size(pos2(0.0, 0.0), rect.size()),
        ),
    };
    let image = Vec2::new(aspect.max(1e-3), 1.0);
    let scale = (screen.x / image.x).max(screen.y / image.y);
    let shown = image * scale;
    let offset = (screen - shown) * 0.5;
    let uv = |p: egui::Pos2| pos2((p.x - offset.x) / shown.x, (p.y - offset.y) / shown.y);
    Rect::from_min_max(uv(area.min), uv(area.max))
}

#[cfg(all(feature = "glass", not(target_arch = "wasm32")))]
mod imp {
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, TryRecvError, channel};

    use egui::mutex::Mutex;
    use egui::{ColorImage, Mesh, TextureHandle, TextureOptions};
    use ve_basics::RepaintOwner;
    use ve_basics::trim::{self, TrimLevel, Trimmer};

    use super::*;
    use crate::wallpaper::{self, Small};

    type Loaded = Result<(PathBuf, Small), GlassStatus>;

    /// Blur values closer than this share a texture.
    const BLUR_STEP: f32 = 0.02;
    /// Working widths closer than this (pixels) share a decode: redecoding is comparatively expensive (a
    /// worker thread, a full image decode), so a monitor estimate or a blur slider that only moved a little
    /// does not restart it.
    const WIDTH_STEP: u32 = 64;

    /// `w` rounded to the nearest [`WIDTH_STEP`], so small changes in the desired working width do not
    /// restart the decode.
    fn quantize_width(w: u32) -> u32 {
        ((w + WIDTH_STEP / 2) / WIDTH_STEP).max(1) * WIDTH_STEP
    }

    /// What a loaded wallpaper is, kept when a trim drops its pixels.
    struct Meta {
        path: PathBuf,
        size: [usize; 2],
        aspect: f32,
    }

    /// The memory a trim may drop: the decoded copy and the blurred texture made from it.
    #[derive(Default)]
    struct Pixels {
        small: Option<Small>,
        texture: Option<(TextureHandle, f32, [usize; 2])>,
    }

    impl Pixels {
        fn bytes(&self) -> usize {
            let small = self.small.as_ref().map_or(0, Small::bytes);
            let texture = self.texture.as_ref().map_or(0, |(_, _, [w, h])| w * h * 4);
            small + texture
        }
    }

    /// The pixels of one backdrop, also its part in the trim registry.
    #[derive(Default)]
    struct Shared(Mutex<Pixels>);

    impl Trimmer for Shared {
        fn name(&self) -> &str {
            TRIM_NAME
        }

        fn bytes(&self, _ctx: &Context) -> usize {
            self.0.lock().bytes()
        }

        fn trim(&self, _ctx: &Context, level: TrimLevel) -> usize {
            let mut pixels = self.0.lock();
            let before = pixels.bytes();
            pixels.small = None;
            if level == TrimLevel::Pressure {
                pixels.texture = None;
            }
            before - pixels.bytes()
        }
    }

    /// Who knows where the window is.
    #[derive(Default)]
    enum Locator {
        /// The compositor was not looked for yet.
        #[default]
        Unasked,
        /// The app said who.
        Given(Box<dyn PositionProvider>),
        #[cfg(unix)]
        Hyprland(ve_os::hyprland::OwnWindow),
        /// No compositor that tells: what the window system reports is all there is.
        Nobody,
    }

    impl Locator {
        /// The compositor `ctx`'s window is on, if it tells.
        fn of(ctx: &Context) -> Self {
            #[cfg(unix)]
            if let Some(hyprland) = ve_os::hyprland::for_context(ctx) {
                return Self::Hyprland(hyprland.own_window());
            }
            let _ = ctx;
            Self::Nobody
        }

        fn placement(&mut self, ctx: &Context) -> Option<Placement> {
            if matches!(self, Self::Unasked) {
                *self = Self::of(ctx);
            }
            match self {
                Self::Given(provider) => provider.placement(),
                #[cfg(unix)]
                Self::Hyprland(own) => crate::position::own_place(ctx, own),
                Self::Unasked | Self::Nobody => None,
            }
        }
    }

    /// The mark of `ctx`, the same for as long as the context lives. A context itself is not kept to compare with:
    /// that would keep a closed window's.
    fn mark(ctx: &Context) -> Arc<()> {
        let id = egui::Id::unique("ve_backdrop glass context");
        ctx.data_mut(|d| Arc::clone(d.get_temp_mut_or_insert_with(id, || Arc::new(()))))
    }

    /// The wallpaper behind the backdrop: lookup, the worker thread, the texture.
    #[derive(Default)]
    pub(crate) struct Glass {
        wallpaper: Option<PathBuf>,
        locator: Locator,
        /// The window's place as of the last frame, `None` when only the window system may know.
        placement: Option<Placement>,
        /// The [`mark`] of the context the rest belongs to, `None` before the first frame.
        home: Option<Arc<()>>,
        /// The monitor the wallpaper was looked up for.
        output: Option<String>,
        /// The working width ([`quantize_width`]-ed) of the job in flight or last loaded.
        requested_width: Option<u32>,
        job: Option<Receiver<Loaded>>,
        loaded: Option<Meta>,
        failure: Option<GlassStatus>,
        pixels: Arc<Shared>,
        /// Owns the context the decoding thread wakes: that thread cannot be woken, so it never keeps it.
        owner: Option<RepaintOwner>,
    }

    impl Glass {
        pub(crate) fn set_wallpaper(&mut self, path: Option<PathBuf>) {
            if self.wallpaper != path {
                self.wallpaper = path;
                self.reload();
            }
        }

        pub(crate) fn set_position_provider(
            &mut self,
            provider: Option<Box<dyn PositionProvider>>,
        ) {
            // `None` looks for the compositor again.
            self.locator = provider.map_or(Locator::Unasked, Locator::Given);
        }

        /// Forget what was loaded: the next frame looks for the wallpaper again.
        pub(crate) fn reload(&mut self) {
            self.job = None;
            self.loaded = None;
            self.failure = None;
            *self.pixels.0.lock() = Pixels::default();
            self.requested_width = None;
        }

        /// Whether a decode is in flight.
        #[cfg(test)]
        pub(crate) fn decoding(&self) -> bool {
            self.job.is_some()
        }

        /// Makes `ctx`'s window the one everything here belongs to.
        fn enter(&mut self, ctx: &Context) {
            let here = mark(ctx);
            if self.home.as_ref().is_some_and(|h| Arc::ptr_eq(h, &here)) {
                return;
            }
            if self.home.replace(here).is_some() {
                self.leave();
            }
            trim::register(ctx, &self.pixels);
        }

        /// Lets go of what is of the window drawn in before; the decoded copy comes along.
        fn leave(&mut self) {
            let small = self.pixels.0.lock().small.take();
            let texture = None;
            // the old registry holds the old one weakly: it is gone from there
            self.pixels = Arc::new(Shared(Mutex::new(Pixels { small, texture })));
            self.owner = None;
            if self.job.take().is_some() {
                // it would wake the old window: decode again for this one
                self.requested_width = None;
            }
            if !matches!(self.locator, Locator::Given(_)) {
                self.locator = Locator::Unasked;
            }
        }

        /// The monitor's size and the window's content rectangle on it, in points, when known: from the
        /// provider (in its unit, brought to points by the content's width), else from the window system.
        fn placed(&self, ctx: &Context) -> Option<(Vec2, Rect)> {
            if let Some(p) = &self.placement {
                let scale = ctx.content_rect().width() / p.window.width();
                if scale.is_finite() && scale > 0.0 {
                    let window = Rect::from_min_size(
                        (p.window.min.to_vec2() * scale).to_pos2(),
                        p.window.size() * scale,
                    );
                    return Some((p.monitor * scale, window));
                }
            }
            ctx.input(|i| Some((i.viewport().monitor_size?, i.viewport().inner_rect?)))
        }

        /// The monitor's width in physical pixels, when known (the provider's or the window system's
        /// monitor size, in points, times `ctx.pixels_per_point()`), capped by `max_side`. Unknown (no
        /// provider, no window-system report) falls back to `max_side`: [`wallpaper::load`] then clamps to
        /// the image's own size, so the wallpaper decodes at its native resolution instead.
        fn full_width_hint(&self, ctx: &Context, max_side: u32) -> u32 {
            let physical = self
                .placed(ctx)
                .map(|(monitor, _)| monitor.x * ctx.pixels_per_point())
                .filter(|px| px.is_finite() && *px >= 1.0)
                .map(|px| px.round() as u32);
            physical.unwrap_or(max_side).min(max_side)
        }

        pub(crate) fn status(&self, ctx: &Context) -> GlassStatus {
            if let Some(failure) = &self.failure {
                return failure.clone();
            }
            match &self.loaded {
                Some(meta) => GlassStatus::Shown {
                    path: meta.path.clone(),
                    aligned: self.placed(ctx).is_some(),
                    working: meta.size,
                },
                None => GlassStatus::Loading,
            }
        }

        /// Start decoding the wallpaper at `width`, without disturbing what is already shown (if any):
        /// callers keep drawing the current texture, if there is one, until this job replaces it.
        pub(super) fn start(&mut self, ctx: &Context, width: u32, max_side: u32, max_alloc: u64) {
            let (tx, rx) = channel();
            let explicit = self.wallpaper.clone();
            let output = self.output.clone();
            let dark = ctx.theme() == egui::Theme::Dark;
            let repainter = self
                .owner
                .get_or_insert_with(|| RepaintOwner::new(ctx))
                .repainter();
            let work = move || {
                let found = explicit.or_else(|| wallpaper::find(dark, output.as_deref()));
                let loaded = match found {
                    None => Err(GlassStatus::NoWallpaper),
                    Some(path) => match wallpaper::load(&path, width, max_side, max_alloc) {
                        Ok(small) => Ok((path, small)),
                        Err(error) => Err(GlassStatus::Failed { path, error }),
                    },
                };
                // The backdrop may be gone by now; then nobody is listening and that is fine.
                let _ = tx.send(loaded);
                repainter.repaint();
            };
            match std::thread::Builder::new()
                .name("ve_backdrop wallpaper".to_owned())
                .spawn(work)
            {
                Ok(_) => {
                    self.job = Some(rx);
                    self.requested_width = Some(width);
                }
                Err(e) => self.failure = Some(self.failed(format!("no worker thread: {e}"))),
            }
        }

        fn failed(&self, error: String) -> GlassStatus {
            GlassStatus::Failed {
                path: self.wallpaper.clone().unwrap_or_default(),
                error,
            }
        }

        /// Take the worker's answer when it is there; does nothing without a job in flight.
        fn poll(&mut self) {
            let Some(rx) = &self.job else { return };
            match rx.try_recv() {
                Ok(Ok((path, small))) => {
                    self.loaded = Some(Meta {
                        path,
                        size: small.size,
                        aspect: small.aspect,
                    });
                    self.pixels.0.lock().small = Some(small);
                }
                Ok(Err(failure)) => self.failure = Some(failure),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.failure = Some(self.failed("the wallpaper reader stopped".to_owned()));
                }
            }
            self.job = None;
        }

        /// Poll the worker, ask for a rescale if the blur or the monitor moved enough, and return the
        /// blurred wallpaper for `rect`, once there is one.
        pub(crate) fn shape(
            &mut self,
            ctx: &Context,
            rect: Rect,
            settings: &Settings,
        ) -> Option<Shape> {
            self.enter(ctx);
            self.placement = self.locator.placement(ctx);
            // Another monitor may have another wallpaper: look again when the window changes monitors.
            let output = self.placement.as_ref().and_then(|p| p.output.as_ref());
            if output.is_some() && output != self.output.as_ref() {
                self.output = output.cloned();
                if self.wallpaper.is_none() && (self.loaded.is_some() || self.job.is_some()) {
                    self.reload();
                }
            }
            self.poll();
            let blur = (settings.glass_blur / BLUR_STEP).round() * BLUR_STEP;
            if let Some(meta) = &self.loaded
                && self.job.is_none()
            {
                let pixels = self.pixels.0.lock();
                let fits = |(_, b, size): &(TextureHandle, f32, [usize; 2])| {
                    *b == blur && *size == meta.size
                };
                if pixels.small.is_none() && !pixels.texture.as_ref().is_some_and(fits) {
                    // A trim dropped the decoded copy and the texture no longer fits: decode again.
                    drop(pixels);
                    self.requested_width = None;
                }
            }
            if self.failure.is_none() && self.job.is_none() {
                let full = self.full_width_hint(ctx, settings.glass_max_side);
                let target = quantize_width(wallpaper::working_width(
                    settings.glass_blur,
                    full,
                    settings.glass_min_width,
                ));
                if self.requested_width != Some(target) {
                    self.start(
                        ctx,
                        target,
                        settings.glass_max_side,
                        settings.glass_max_alloc,
                    );
                }
            }
            let meta = self.loaded.as_ref()?;
            let mut pixels = self.pixels.0.lock();
            if pixels
                .texture
                .as_ref()
                .is_none_or(|(_, b, size)| *b != blur || *size != meta.size)
            {
                // Without the copy (trimmed) the old texture is drawn until the new decode arrives.
                if let Some(small) = &pixels.small {
                    let frosted = small.frosted(blur);
                    let image = ColorImage::from_rgba_unmultiplied(frosted.size, &frosted.rgba);
                    let texture =
                        ctx.load_texture("ve_backdrop_glass", image, TextureOptions::LINEAR);
                    pixels.texture = Some((texture, blur, small.size));
                }
            }
            let texture = pixels.texture.as_ref()?.0.id();
            drop(pixels);
            // `rect` is in window coordinates; the placement is that of the whole content.
            let area = rect.translate(-ctx.content_rect().min.to_vec2());
            let uv = wallpaper_uv(meta.aspect, self.placed(ctx), area);
            let mut mesh = Mesh::with_texture(texture);
            mesh.add_rect_with_uv(rect, uv, Color32::WHITE);
            Some(Shape::mesh(mesh))
        }
    }
}

#[cfg(not(all(feature = "glass", not(target_arch = "wasm32"))))]
mod imp {
    use super::*;

    /// No wallpaper support in this build: nothing is ever drawn.
    #[derive(Default)]
    pub(crate) struct Glass {
        _nothing: (),
    }

    impl Glass {
        pub(crate) fn set_wallpaper(&mut self, _path: Option<PathBuf>) {}

        pub(crate) fn set_position_provider(
            &mut self,
            _provider: Option<Box<dyn PositionProvider>>,
        ) {
        }

        pub(crate) fn reload(&mut self) {}

        pub(crate) fn status(&self, _ctx: &Context) -> GlassStatus {
            GlassStatus::Unsupported
        }

        pub(crate) fn shape(
            &mut self,
            _ctx: &Context,
            _rect: Rect,
            _settings: &Settings,
        ) -> Option<Shape> {
            let _ = (wallpaper_uv, Color32::WHITE, Placement::placement);
            None
        }
    }
}

pub(crate) use imp::Glass;

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    fn close(a: Rect, b: Rect) -> bool {
        (a.min - b.min).length() < 1e-4 && (a.max - b.max).length() < 1e-4
    }

    #[test]
    fn without_a_position_the_wallpaper_covers_the_rect() {
        let rect = Rect::from_min_size(pos2(50.0, 20.0), vec2(400.0, 400.0));
        // A 2:1 picture on a square: full height, the middle half of the width.
        let uv = wallpaper_uv(2.0, None, rect);
        assert!(
            close(uv, Rect::from_min_max(pos2(0.25, 0.0), pos2(0.75, 1.0))),
            "{uv:?}"
        );
    }

    #[test]
    fn with_a_position_the_piece_behind_the_window_is_shown() {
        let monitor = vec2(1600.0, 800.0);
        let window = Rect::from_min_size(pos2(400.0, 200.0), vec2(800.0, 400.0));
        let rect = Rect::from_min_size(pos2(0.0, 0.0), window.size());
        let uv = wallpaper_uv(2.0, Some((monitor, window)), rect);
        assert!(
            close(uv, Rect::from_min_max(pos2(0.25, 0.25), pos2(0.75, 0.75))),
            "{uv:?}"
        );
        // Moving the window moves the piece.
        let moved = wallpaper_uv(
            2.0,
            Some((monitor, window.translate(vec2(160.0, 0.0)))),
            rect,
        );
        assert!((moved.min.x - 0.35).abs() < 1e-4);
        // The same place on a second monitor shows the same piece.
        let second = wallpaper_uv(
            2.0,
            Some((monitor, window.translate(vec2(1600.0, 0.0)))),
            rect,
        );
        assert!(close(uv, second));
    }

    #[test]
    fn a_wider_monitor_cuts_the_picture_top_and_bottom() {
        let monitor = vec2(2000.0, 500.0);
        let window = Rect::from_min_size(pos2(0.0, 0.0), monitor);
        let uv = wallpaper_uv(2.0, Some((monitor, window)), window);
        assert!(
            close(uv, Rect::from_min_max(pos2(0.0, 0.25), pos2(1.0, 0.75))),
            "{uv:?}"
        );
    }

    #[test]
    fn every_status_says_something() {
        let path = PathBuf::from("/a/w.jpg");
        for status in [
            GlassStatus::Off,
            GlassStatus::Unsupported,
            GlassStatus::Loading,
            GlassStatus::Shown {
                path: path.clone(),
                aligned: false,
                working: [320, 180],
            },
            GlassStatus::Shown {
                path: path.clone(),
                aligned: true,
                working: [1920, 1080],
            },
            GlassStatus::NoWallpaper,
            GlassStatus::Failed {
                path,
                error: "broken".to_owned(),
            },
        ] {
            assert!(!status.text().is_empty());
        }
    }

    /// BAS-20: a decode that is still reading its file never keeps the context.
    #[cfg(all(feature = "glass", unix))]
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a native test: the decoder waits on a named pipe"
    )]
    fn a_running_decode_never_keeps_the_context() {
        use std::sync::Arc;

        let dir = std::env::temp_dir().join(format!("ve_backdrop_pipe_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let pipe = dir.join("wall.png");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.expect("mkfifo runs").success());

        let ctx = Context::default();
        let kept = Arc::new(());
        let context = Arc::downgrade(&kept);
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, kept));
        let mut glass = Glass::default();
        glass.set_wallpaper(Some(pipe.clone()));
        glass.start(&ctx, 320, 4096, 1 << 20);
        // Opening the pipe waits for its reader: from here the thread is in the decode.
        let writer = std::fs::File::options()
            .write(true)
            .open(&pipe)
            .expect("the decoder opens it");
        drop((ctx, glass));
        assert!(context.upgrade().is_none());
        drop(writer);
        std::fs::remove_dir_all(&dir).expect("clean up");
    }
}

/// Whole frames of the glass with a wallpaper file of the test's own.
#[cfg(all(test, feature = "glass", not(target_arch = "wasm32")))]
#[expect(
    clippy::disallowed_methods,
    reason = "native tests: they write wallpaper files and wait for the decoder thread"
)]
mod frame_tests {
    use std::path::Path;
    use std::time::Duration;

    use egui::vec2;
    use ve_basics::trim::{self, TrimLevel};

    use super::*;

    struct Nowhere;

    impl PositionProvider for Nowhere {
        fn placement(&self) -> Option<Placement> {
            None
        }
    }

    /// A folder of the test `name`, and a wallpaper in it.
    fn wallpaper_in(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ve_backdrop_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("wall.png");
        write_wallpaper(&path);
        (dir, path)
    }

    fn write_wallpaper(path: &Path) {
        image::RgbImage::from_pixel(640, 360, image::Rgb([40, 90, 160]))
            .save(path)
            .expect("write the test wallpaper");
    }

    fn glass(wallpaper: &Path) -> Glass {
        let mut glass = Glass::default();
        glass.set_position_provider(Some(Box::new(Nowhere)));
        glass.set_wallpaper(Some(wallpaper.to_owned()));
        glass
    }

    fn frame(ctx: &Context, glass: &mut Glass) -> Option<Shape> {
        let settings = Settings::default();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 180.0));
        let mut shape = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            shape = glass.shape(ui.ctx(), rect, &settings);
        });
        out.textures_delta.clear();
        shape
    }

    /// Frames until the wallpaper is drawn; `false`: it never was.
    fn shown(ctx: &Context, glass: &mut Glass) -> bool {
        for _ in 0..500 {
            if frame(ctx, glass).is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    /// The bytes `ctx`'s trim registry lists for the wallpaper, `None` when it is not in it.
    fn listed(ctx: &Context) -> Option<usize> {
        let part = trim::parts(ctx).into_iter().find(|p| p.name == TRIM_NAME);
        part.map(|p| p.bytes)
    }

    /// Whether `ctx` holds the blurred wallpaper's texture.
    fn has_texture(ctx: &Context) -> bool {
        let textures = ctx.tex_manager();
        let textures = textures.read();
        textures
            .allocated()
            .any(|(_, meta)| meta.name == "ve_backdrop_glass")
    }

    /// A trim drops the decoded copy (hidden: the texture stays drawn) or both (pressure: decoded again).
    #[test]
    fn a_trim_drops_the_pixels_and_the_wallpaper_comes_back() {
        let (dir, path) = wallpaper_in("trim");
        let ctx = Context::default();
        let mut glass = glass(&path);
        assert!(shown(&ctx, &mut glass), "the wallpaper loads");
        assert!(listed(&ctx).expect("listed") > 0);

        let hidden = trim::run(&ctx, TrimLevel::Hidden);
        let part = hidden.part(TRIM_NAME).expect("in the report");
        assert!(
            part.freed > 0 && part.after > 0,
            "the copy goes, the texture stays: {part:?}"
        );
        assert!(
            frame(&ctx, &mut glass).is_some(),
            "drawn from the kept texture"
        );
        assert!(!glass.decoding(), "no decode while the texture fits");

        let pressure = trim::run(&ctx, TrimLevel::Pressure);
        assert_eq!(pressure.part(TRIM_NAME).expect("in the report").after, 0);
        assert!(shown(&ctx, &mut glass), "decoded again");
        std::fs::remove_dir_all(&dir).expect("clean up");
    }

    /// PLT-25: the decoded copy comes along, the texture and the place in the trim registry change windows.
    #[test]
    fn a_backdrop_in_another_window_leaves_nothing_in_the_old_one() {
        let (dir, path) = wallpaper_in("moved");
        let (old, new) = (Context::default(), Context::default());
        let mut glass = glass(&path);
        assert!(shown(&old, &mut glass), "the wallpaper loads");
        assert!(has_texture(&old) && listed(&old).is_some());

        assert!(
            frame(&new, &mut glass).is_some(),
            "drawn at once in the new window"
        );
        assert!(!glass.decoding(), "from the copy it had");
        assert!(has_texture(&new), "by a texture of the new window");
        assert!(!has_texture(&old), "the old window's is freed");
        assert!(listed(&new).is_some_and(|bytes| bytes > 0));
        assert_eq!(listed(&old), None, "the old window lists it no more");
        std::fs::remove_dir_all(&dir).expect("clean up");
    }

    /// PLT-25: of two windows on Hyprland each glass gets its own one's place.
    #[cfg(unix)]
    #[test]
    fn each_window_finds_its_own_place() {
        use std::io::{Read as _, Write as _};
        use std::os::unix::net::UnixListener;

        const CLIENTS: &str = r#"[
            {"address": "0xa", "title": "App", "pid": 42, "at": [10, 0], "size": [400, 300], "monitor": 0,
             "focusHistoryID": 1},
            {"address": "0xb", "title": "Scope", "pid": 42, "at": [900, 0], "size": [400, 300], "monitor": 0,
             "focusHistoryID": 0}]"#;
        const MONITORS: &str =
            r#"[{"id": 0, "width": 1920, "height": 1080, "x": 0, "y": 0, "scale": 1.0}]"#;

        let dir = std::env::temp_dir().join(format!("ve_backdrop_own_{}", std::process::id()));
        // one left by a run that was killed
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let (request, event) = (dir.join("requests"), dir.join("events"));
        let requests = UnixListener::bind(&request).expect("request socket");
        let _events = UnixListener::bind(&event).expect("event socket");
        std::thread::spawn(move || {
            for mut stream in requests.incoming().flatten() {
                let mut command = [0; 64];
                let n = stream.read(&mut command).unwrap_or(0);
                let is_clients = command[..n] == *b"j/clients";
                let answer = if is_clients { CLIENTS } else { MONITORS };
                // the listener may have hung up
                drop(stream.write_all(answer.as_bytes()));
            }
        });
        let (woken, wakes) = std::sync::mpsc::sync_channel(8);
        let hyprland = ve_os::hyprland::Hyprland::with_sockets(request, &event, 42, move || {
            // full: it was woken already
            woken.try_send(()).ok();
        });
        let hyprland = hyprland.expect("connects");
        assert_eq!(wakes.recv_timeout(Duration::from_secs(5)), Ok(()));

        let place = |title: Option<&str>| {
            let ctx = Context::default();
            let mut input = egui::RawInput::default();
            input.viewports.entry(input.viewport_id).or_default().title = title.map(str::to_owned);
            let own = hyprland.own_window();
            let mut placement = None;
            let mut output = ctx.run_ui(input, |ui| {
                placement = crate::position::own_place(ui.ctx(), &own);
            });
            output.textures_delta.clear();
            placement.map(|p| p.window.min.x)
        };
        assert_eq!(place(Some("App")), Some(10.0), "not the one focused last");
        assert_eq!(place(Some("Scope")), Some(900.0));
        assert_eq!(place(None), Some(900.0), "no title: the one focused last");
        std::fs::remove_dir_all(&dir).expect("clean up");
    }

    /// Makes `path` a pipe: whoever reads it waits for a writer.
    #[cfg(unix)]
    fn make_pipe(path: &Path) {
        std::fs::remove_file(path).expect("the wallpaper was there");
        let made = std::process::Command::new("mkfifo").arg(path).status();
        assert!(made.expect("mkfifo runs").success());
    }

    /// Opens the pipe at `path` once a decoder reads it.
    #[cfg(unix)]
    fn writer(path: &Path) -> std::fs::File {
        std::fs::File::options()
            .write(true)
            .open(path)
            .expect("the decoder opens it")
    }

    /// PLT-25: a decode for the old window would wake the old one, so the new window starts its own.
    #[cfg(unix)]
    #[test]
    fn a_decode_under_way_starts_again_in_the_new_window() {
        let (dir, path) = wallpaper_in("under_way");
        make_pipe(&path);
        let (old, new) = (Context::default(), Context::default());
        let mut glass = glass(&path);
        assert!(frame(&old, &mut glass).is_none());
        // held to the end: the first decoder never gets its picture
        let held = writer(&path);
        std::fs::remove_file(&path).expect("the pipe was there");
        write_wallpaper(&path);
        assert!(shown(&new, &mut glass), "a decoder of the new window's own");
        drop(held);
        std::fs::remove_dir_all(&dir).expect("clean up");
    }

    /// PLT-25: after a move the decoder wakes the window the backdrop is in.
    #[cfg(unix)]
    #[test]
    fn a_decode_wakes_the_window_the_backdrop_is_in() {
        let (dir, path) = wallpaper_in("wake");
        let (old, new) = (Context::default(), Context::default());
        let mut glass = glass(&path);
        assert!(shown(&old, &mut glass), "the wallpaper loads");
        assert!(frame(&new, &mut glass).is_some());

        make_pipe(&path);
        glass.reload();
        // until egui asks for no more frames of its own
        for _ in 0..4 {
            assert!(frame(&new, &mut glass).is_none());
        }
        let (woken, wakes) = std::sync::mpsc::sync_channel(8);
        new.set_request_repaint_callback(move |_| {
            // full: it was woken already
            let _ = woken.try_send(());
        });
        // the decoder reads an empty file and gives up, which it reports too
        drop(writer(&path));
        assert_eq!(wakes.recv_timeout(Duration::from_secs(5)), Ok(()));
        std::fs::remove_dir_all(&dir).expect("clean up");
    }
}
