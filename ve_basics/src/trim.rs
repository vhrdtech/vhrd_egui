//! Memory the app can rebuild, dropped on request (BAS-13): caches, decoded images, staging buffers.
//!
//! A part that holds such memory registers a [`Trimmer`] in the egui context ([`register`]); [`run`] asks every
//! registered part to drop what the [`TrimLevel`] allows, hands the heap's free pages back to the kernel
//! (`ve_alloc_count::trim`) and returns a [`TrimReport`] with the bytes of each part before and after. [`parts`]
//! lists each part's bytes without trimming, for a memory view.
//!
//! The registry keeps a weak reference: a part is listed while its owner keeps the `Arc` alive, and drops out
//! when the owner goes. egui's image loaders are a part of every registry ([`EGUI_IMAGES`]).
//!
//! What owns its memory outright (a `ve_app` widget, the app's own state: an [`Owned`]) is trimmed by its owner,
//! which adds the result to the report ([`TrimReport::trim_owned`], [`TrimReport::add`]) before
//! [`TrimReport::finish`] releases the heap.
//!
//! ```
//! use std::sync::Arc;
//! use egui::mutex::Mutex;
//! use ve_basics::trim::{self, TrimLevel, Trimmer};
//!
//! struct Thumbnails(Mutex<Vec<Vec<u8>>>);
//!
//! impl Trimmer for Thumbnails {
//!     fn name(&self) -> &str {
//!         "thumbnails"
//!     }
//!     fn bytes(&self, _ctx: &egui::Context) -> usize {
//!         self.0.lock().iter().map(Vec::len).sum()
//!     }
//!     fn trim(&self, ctx: &egui::Context, _level: TrimLevel) -> usize {
//!         let freed = self.bytes(ctx);
//!         self.0.lock().clear();
//!         freed
//!     }
//! }
//!
//! let ctx = egui::Context::default();
//! let thumbs = Arc::new(Thumbnails(Mutex::new(vec![vec![0; 1000]])));
//! trim::register(&ctx, &thumbs);
//! let report = trim::run(&ctx, TrimLevel::Pressure);
//! assert_eq!(report.part("thumbnails").map(|p| p.after), Some(0));
//! ```

use std::sync::{Arc, Weak};

use egui::mutex::Mutex;
use egui::{Context, Id};

pub use ve_alloc_count::HeapTrim;

/// The name of the part egui's image loaders are listed under.
pub const EGUI_IMAGES: &str = "egui images";

/// How much to drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrimLevel {
    /// The window is hidden: drop what the first frame back does not need (copies a texture already holds,
    /// entries not drawn lately, staging memory). What the next frame draws stays.
    Hidden,
    /// The system is short of memory: drop everything that can be rebuilt, also while shown. The next frames
    /// rebuild what they draw.
    Pressure,
}

impl TrimLevel {
    /// Both levels, the lighter first.
    pub const ALL: [Self; 2] = [Self::Hidden, Self::Pressure];

    /// The level's name: "hidden", "pressure".
    pub fn name(self) -> &'static str {
        match self {
            Self::Hidden => "hidden",
            Self::Pressure => "pressure",
        }
    }

    /// What a trim at this level drops, in a sentence.
    pub fn text(self) -> &'static str {
        match self {
            Self::Hidden => "Drop what the first frame back does not need; what is on screen stays",
            Self::Pressure => {
                "Drop everything that can be rebuilt; the next frames rebuild what they draw"
            }
        }
    }
}

/// A part holding memory it can rebuild, registered in the egui context with [`register`].
///
/// Methods take `&self`: the part shares its state with its owner (an `Arc` of a mutex). They are called on the
/// UI thread, outside egui's context lock, so they may use the context.
pub trait Trimmer: Send + Sync {
    /// The part's name in the report: crate and what it holds ("ve_theme icons").
    fn name(&self) -> &str;

    /// Bytes the part holds now that a [`TrimLevel::Pressure`] trim would drop. Cheap: a memory view asks
    /// every frame it is open.
    fn bytes(&self, ctx: &Context) -> usize;

    /// Drop what `level` allows; returns the bytes freed.
    fn trim(&self, ctx: &Context, level: TrimLevel) -> usize;
}

/// One part's bytes, as [`parts`] lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartBytes {
    /// The part's name ([`Trimmer::name`]).
    pub name: String,
    /// Its bytes now.
    pub bytes: usize,
}

/// One part's trim, in a [`TrimReport`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartTrim {
    /// The part's name ([`Trimmer::name`]).
    pub name: String,
    /// Bytes before the trim.
    pub before: usize,
    /// Bytes the part says it freed.
    pub freed: usize,
    /// Bytes after the trim.
    pub after: usize,
}

/// Memory trimmed through `&mut` by its owner, outside the registry: a widget, an app's model. The owner lists
/// it next to [`parts`] and trims it with [`TrimReport::trim_owned`].
pub trait Owned {
    /// Bytes it holds that a trim at [`TrimLevel::Pressure`] could drop.
    fn bytes(&self) -> usize;

    /// Drops what `level` allows; returns the bytes freed.
    fn trim(&mut self, level: TrimLevel) -> usize;
}

/// `bytes` for people: "512 B", "3.4 KiB", "12.0 MiB", "1.50 GiB".
pub fn bytes_text(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    match unit {
        0 => format!("{bytes} B"),
        3 => format!("{value:.2} GiB"),
        _ => format!("{value:.1} {}", UNITS[unit]),
    }
}

/// What a trim did: each part's bytes before and after, the heap release, the process's resident memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrimReport {
    /// The level trimmed at.
    pub level: TrimLevel,
    /// Every part, in the order trimmed.
    pub parts: Vec<PartTrim>,
    /// The heap release after the parts; `None` until [`Self::finish`].
    pub heap: Option<HeapTrim>,
    /// Resident memory before the trim (Linux; `None` elsewhere).
    pub rss_before: Option<u64>,
    /// Resident memory after [`Self::finish`] (Linux; `None` elsewhere and before it).
    pub rss_after: Option<u64>,
}

impl TrimReport {
    /// An empty report at `level`, with the resident memory now.
    pub fn new(level: TrimLevel) -> Self {
        Self {
            level,
            parts: Vec::new(),
            heap: None,
            rss_before: crate::perf::rss_bytes(),
            rss_after: None,
        }
    }

    /// Adds a part its owner trimmed.
    pub fn add(&mut self, part: PartTrim) {
        self.parts.push(part);
    }

    /// Trims `part` at the report's level and adds it under `name`.
    pub fn trim_owned(&mut self, name: impl Into<String>, part: &mut dyn Owned) {
        let before = part.bytes();
        let freed = part.trim(self.level);
        self.add(PartTrim {
            name: name.into(),
            before,
            freed,
            after: part.bytes(),
        });
    }

    /// The part named `name`, the first if several share it.
    pub fn part(&self, name: &str) -> Option<&PartTrim> {
        self.parts.iter().find(|p| p.name == name)
    }

    /// Bytes freed by all parts together.
    pub fn freed(&self) -> usize {
        self.parts.iter().map(|p| p.freed).sum()
    }

    /// Hands the heap's free memory back to the kernel and reads the resident memory again: call once, after
    /// every part is trimmed.
    pub fn finish(&mut self) {
        self.heap = Some(ve_alloc_count::trim());
        self.rss_after = crate::perf::rss_bytes();
    }
}

/// The registry in the egui context.
#[derive(Clone)]
struct Shared(Arc<Mutex<Registry>>);

struct Registry {
    /// Parts every registry has, owned here.
    own: Vec<Arc<dyn Trimmer>>,
    /// Parts registered by their owners.
    parts: Vec<Weak<dyn Trimmer>>,
}

impl Default for Shared {
    fn default() -> Self {
        let own: Vec<Arc<dyn Trimmer>> = vec![Arc::new(EguiImages)];
        Self(Arc::new(Mutex::new(Registry {
            own,
            parts: Vec::new(),
        })))
    }
}

fn shared(ctx: &Context) -> Shared {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Shared>(Id::unique("ve_basics::trim"))
            .clone()
    })
}

/// Every live part, the own ones first; drops the entries whose owner is gone.
fn live(ctx: &Context) -> Vec<Arc<dyn Trimmer>> {
    let shared = shared(ctx);
    let mut reg = shared.0.lock();
    let mut out = reg.own.clone();
    reg.parts.retain(|w| match w.upgrade() {
        Some(p) => {
            out.push(p);
            true
        }
        None => false,
    });
    out
}

/// Registers `part` in `ctx`'s registry while its owner keeps the `Arc`. Registering the same `Arc` again does
/// nothing.
pub fn register<T: Trimmer + 'static>(ctx: &Context, part: &Arc<T>) {
    let part: Arc<dyn Trimmer> = part.clone();
    let weak = Arc::downgrade(&part);
    let shared = shared(ctx);
    let mut reg = shared.0.lock();
    reg.parts.retain(|w| w.strong_count() > 0);
    if !reg.parts.iter().any(|w| Weak::ptr_eq(w, &weak)) {
        reg.parts.push(weak);
    }
}

/// Each registered part's bytes now, egui's images first.
pub fn parts(ctx: &Context) -> Vec<PartBytes> {
    live(ctx)
        .iter()
        .map(|p| PartBytes {
            name: p.name().to_owned(),
            bytes: p.bytes(ctx),
        })
        .collect()
}

/// Trims every registered part at `level` into a new report, without the heap release: an owner adds its own
/// parts ([`TrimReport::add`]), then calls [`TrimReport::finish`].
pub fn trim_parts(ctx: &Context, level: TrimLevel) -> TrimReport {
    let mut report = TrimReport::new(level);
    for part in live(ctx) {
        let before = part.bytes(ctx);
        let freed = part.trim(ctx, level);
        report.add(PartTrim {
            name: part.name().to_owned(),
            before,
            freed,
            after: part.bytes(ctx),
        });
    }
    report
}

/// Trims every registered part at `level`, then releases the heap ([`TrimReport::finish`]).
pub fn run(ctx: &Context, level: TrimLevel) -> TrimReport {
    let mut report = trim_parts(ctx, level);
    report.finish();
    report
}

/// egui's image loaders: encoded bytes, decoded images, textures.
///
/// [`TrimLevel::Hidden`] drops the decoded images (the textures hold what is drawn); [`TrimLevel::Pressure`]
/// drops everything (`Context::forget_all_images`), and the next frames load what they draw again.
struct EguiImages;

impl Trimmer for EguiImages {
    fn name(&self) -> &str {
        EGUI_IMAGES
    }

    fn bytes(&self, ctx: &Context) -> usize {
        let loaders = ctx.loaders();
        let bytes: usize = loaders.bytes.lock().iter().map(|l| l.byte_size()).sum();
        let images: usize = loaders.image.lock().iter().map(|l| l.byte_size()).sum();
        let textures: usize = loaders.texture.lock().iter().map(|l| l.byte_size()).sum();
        bytes + images + textures
    }

    fn trim(&self, ctx: &Context, level: TrimLevel) -> usize {
        let before = self.bytes(ctx);
        match level {
            TrimLevel::Hidden => {
                for loader in ctx.loaders().image.lock().iter() {
                    loader.forget_all();
                }
            }
            TrimLevel::Pressure => ctx.forget_all_images(),
        }
        before.saturating_sub(self.bytes(ctx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part holding `held` bytes, of which a hidden trim drops `hidden_drops`.
    struct Part {
        name: &'static str,
        held: Mutex<usize>,
        hidden_drops: usize,
    }

    impl Part {
        fn new(name: &'static str, held: usize, hidden_drops: usize) -> Arc<Self> {
            Arc::new(Self {
                name,
                held: Mutex::new(held),
                hidden_drops,
            })
        }
    }

    impl Trimmer for Part {
        fn name(&self) -> &str {
            self.name
        }

        fn bytes(&self, _ctx: &Context) -> usize {
            *self.held.lock()
        }

        fn trim(&self, _ctx: &Context, level: TrimLevel) -> usize {
            let mut held = self.held.lock();
            let freed = match level {
                TrimLevel::Hidden => self.hidden_drops.min(*held),
                TrimLevel::Pressure => *held,
            };
            *held -= freed;
            freed
        }
    }

    #[test]
    fn the_report_lists_every_part_with_its_bytes() {
        let ctx = Context::default();
        let a = Part::new("a", 1000, 400);
        let b = Part::new("b", 50, 0);
        register(&ctx, &a);
        register(&ctx, &b);
        register(&ctx, &a);
        let names: Vec<_> = parts(&ctx).into_iter().map(|p| p.name).collect();
        assert_eq!(names, [EGUI_IMAGES, "a", "b"], "egui first, a once");

        let report = run(&ctx, TrimLevel::Hidden);
        let a_trim = report.part("a").expect("a is listed");
        assert_eq!(
            (a_trim.before, a_trim.freed, a_trim.after),
            (1000, 400, 600)
        );
        let b_trim = report.part("b").expect("b is listed");
        assert_eq!((b_trim.before, b_trim.freed, b_trim.after), (50, 0, 50));
        assert_eq!(report.freed(), 400);
        assert!(report.heap.is_some(), "run releases the heap");

        let report = run(&ctx, TrimLevel::Pressure);
        assert_eq!(report.freed(), 650);
        assert!(report.parts.iter().all(|p| p.after == 0));
    }

    #[test]
    fn a_dropped_owner_leaves_the_registry() {
        let ctx = Context::default();
        let kept = Part::new("kept", 1, 0);
        register(&ctx, &kept);
        register(&ctx, &Part::new("gone", 1, 0));
        let names: Vec<_> = parts(&ctx).into_iter().map(|p| p.name).collect();
        assert_eq!(names, [EGUI_IMAGES, "kept"]);
    }

    #[test]
    fn owners_add_their_parts_before_the_heap_release() {
        let ctx = Context::default();
        let mut report = trim_parts(&ctx, TrimLevel::Hidden);
        assert_eq!(report.heap, None, "trim_parts leaves the heap to finish");
        report.add(PartTrim {
            name: "widget".to_owned(),
            before: 10,
            freed: 10,
            after: 0,
        });
        report.finish();
        assert!(report.heap.is_some());
        assert_eq!(report.freed(), 10);
    }

    #[test]
    fn egui_images_go_on_pressure() {
        let ctx = Context::default();
        ctx.include_bytes("bytes://a.bin", vec![0u8; 4096]);
        assert_eq!(parts(&ctx)[0].bytes, 4096);
        let report = run(&ctx, TrimLevel::Hidden);
        assert_eq!(
            report.part(EGUI_IMAGES).map(|p| p.after),
            Some(4096),
            "bytes stay while hidden"
        );
        let report = run(&ctx, TrimLevel::Pressure);
        let images = report.part(EGUI_IMAGES).expect("egui images are listed");
        assert_eq!((images.freed, images.after), (4096, 0));
    }

    #[test]
    fn every_level_says_what_it_drops() {
        for level in TrimLevel::ALL {
            assert!(!level.name().is_empty() && !level.text().is_empty());
        }
    }

    struct Model(Vec<u8>);

    impl Owned for Model {
        fn bytes(&self) -> usize {
            self.0.capacity()
        }
        fn trim(&mut self, _level: TrimLevel) -> usize {
            let freed = self.0.capacity();
            self.0 = Vec::new();
            freed
        }
    }

    #[test]
    fn an_owned_part_is_trimmed_into_the_report() {
        let mut report = TrimReport::new(TrimLevel::Hidden);
        let mut model = Model(Vec::with_capacity(4096));
        report.trim_owned("model", &mut model);
        let part = report.part("model").expect("added");
        assert_eq!((part.before, part.freed, part.after), (4096, 4096, 0));
    }

    #[test]
    fn bytes_read_in_binary_units() {
        assert_eq!(bytes_text(512), "512 B");
        assert_eq!(bytes_text(3 * 1024 + 512), "3.5 KiB");
        assert_eq!(bytes_text(12 << 20), "12.0 MiB");
        assert_eq!(bytes_text(3 << 29), "1.50 GiB");
        assert_eq!(bytes_text(u64::MAX), "17179869184.00 GiB");
    }
}
