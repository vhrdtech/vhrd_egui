//! Phase timing (BAS-14): eframe's, egui's and egui-wgpu's own `profiling` scopes as recorder scopes, so a
//! recorded frame shows its tessellation, texture upload, submit and present beside the app's scopes.
//!
//! With the feature `phase-timing`, the `profiling` crate those crates call emits `tracing` spans
//! (`profile-with-tracing`); [`PhaseLayer`] turns the spans of [`PhaseSettings::targets`] into
//! [`FrameRecorder::host_scope_begin`] scopes. eframe tessellates and paints after the app's ui, so most of them
//! land in the frame's tail ([`FrameRecorder::host_scope_begin`] says how). Every span costs a little even
//! without a layer: the feature is for measuring, off in the shipped app.

use std::collections::HashMap;
use std::sync::Mutex;

use tracing::callsite::Identifier;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing::subscriber::{Interest, SetGlobalDefaultError};
use tracing::{Metadata, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::{Context, SubscriberExt as _};
use tracing_subscriber::registry::LookupSpan;

use super::{Recorder, ScopeKind, ScopeToken};

/// Distinct function names a layer keeps; spans of further `function_scope!` call sites are recorded under
/// `function_scope`. Each name is kept for the life of the process.
pub const CALLSITES_MAX: usize = 1024;

/// The span name `profiling::function_scope!` gives every function; the function is in its message.
const FUNCTION_SCOPE: &str = "function_scope";

/// The field of the event `profiling::finish_frame!` sends; eframe sends it as it starts a frame.
const FRAME_MARK: &str = "tracy.frame_mark";

/// Which spans become scopes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhaseSettings {
    /// Spans whose target (the module they are in) starts with one of these are recorded (`eframe`, `egui`
    /// with egui-wgpu and egui-winit, `epaint`).
    pub targets: Vec<&'static str>,
    /// Spans of these names do not count as the frame's CPU time: egui-wgpu waits for the display in them,
    /// and eframe leaves that wait out of the frame's time (`get_current_texture`, `Queue::submit`, `present`).
    pub not_counted: Vec<&'static str>,
}

impl Default for PhaseSettings {
    fn default() -> Self {
        Self {
            targets: vec!["eframe", "egui", "epaint"],
            not_counted: vec!["get_current_texture", "Queue::submit", "present"],
        }
    }
}

/// What a span is recorded as.
#[derive(Clone, Copy, Debug)]
struct Phase {
    name: &'static str,
    kind: ScopeKind,
}

/// The token of an entered span.
struct Entered(Option<ScopeToken>);

/// A `tracing` layer recording the spans of [`PhaseSettings::targets`] as host scopes of a [`Recorder`].
pub struct PhaseLayer {
    recorder: Recorder,
    settings: PhaseSettings,
    /// Function names by `function_scope!` call site; owned by this layer, at most [`CALLSITES_MAX`].
    functions: Mutex<HashMap<Identifier, &'static str>>,
}

impl std::fmt::Debug for PhaseLayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhaseLayer")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

/// Takes a span's message: the function `function_scope!` names.
#[derive(Default)]
struct Message(String);

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }
}

/// `egui::context::Context::tessellate` as `Context::tessellate`: the type and the function.
pub fn short_function(path: &str) -> &str {
    let mut cut = path.len();
    for _ in 0..2 {
        match path[..cut].rfind("::") {
            Some(i) => cut = i,
            None => return path,
        }
    }
    &path[cut + 2..]
}

impl PhaseLayer {
    /// A layer recording into `recorder`.
    pub fn new(recorder: Recorder, settings: PhaseSettings) -> Self {
        Self {
            recorder,
            settings,
            functions: Mutex::new(HashMap::new()),
        }
    }

    fn wanted(&self, meta: &Metadata<'_>) -> bool {
        let ours = self
            .settings
            .targets
            .iter()
            .any(|t| meta.target().starts_with(t));
        let mark = meta.is_event() && meta.fields().field(FRAME_MARK).is_some();
        ours && (meta.is_span() || mark)
    }

    fn name_of(&self, attrs: &Attributes<'_>) -> &'static str {
        let meta = attrs.metadata();
        if meta.name() != FUNCTION_SCOPE {
            return meta.name();
        }
        let callsite = meta.callsite();
        let mut functions = self
            .functions
            .lock()
            .expect("nothing panics while holding the function names");
        if let Some(name) = functions.get(&callsite) {
            return name;
        }
        if functions.len() >= CALLSITES_MAX {
            return FUNCTION_SCOPE;
        }
        let mut message = Message::default();
        attrs.record(&mut message);
        let name: &'static str = Box::leak(short_function(&message.0).to_owned().into_boxed_str());
        functions.insert(callsite, name);
        name
    }
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for PhaseLayer {
    fn register_callsite(&self, meta: &'static Metadata<'static>) -> Interest {
        if self.wanted(meta) {
            Interest::always()
        } else {
            Interest::never()
        }
    }

    fn enabled(&self, meta: &Metadata<'_>, _ctx: Context<'_, S>) -> bool {
        self.wanted(meta)
    }

    /// eframe's frame mark: what eframe does from here on (its preparation, the app's ui) belongs to the next
    /// frame, so the last one's tail ends.
    fn on_event(&self, event: &tracing::Event<'_>, _ctx: Context<'_, S>) {
        if event.metadata().fields().field(FRAME_MARK).is_some() {
            self.recorder.close_tail();
        }
    }

    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        if !self.recorder.is_enabled() {
            return;
        }
        let name = self.name_of(attrs);
        let kind = if self.settings.not_counted.contains(&name) {
            ScopeKind::NotCounted
        } else {
            ScopeKind::Counted
        };
        if let Some(span) = ctx.span(id) {
            span.extensions_mut().insert(Phase { name, kind });
        }
    }

    fn on_enter(&self, id: &Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else {
            return;
        };
        let mut ext = span.extensions_mut();
        let Some(phase) = ext.get_mut::<Phase>().copied() else {
            return;
        };
        let token = self
            .recorder
            .host_scope_begin(phase.name.into(), phase.kind);
        ext.replace(Entered(token));
    }

    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else {
            return;
        };
        if let Some(Entered(Some(token))) = span.extensions_mut().remove::<Entered>() {
            self.recorder.scope_end(token);
        }
    }
}

/// Record eframe's and egui's phases into `recorder` from now on: a [`PhaseLayer`] on a fresh registry as the
/// process's `tracing` subscriber. Fails when the process already has one; add a [`PhaseLayer`] to that one
/// instead.
pub fn install(recorder: Recorder, settings: PhaseSettings) -> Result<(), SetGlobalDefaultError> {
    let subscriber = tracing_subscriber::registry().with(PhaseLayer::new(recorder, settings));
    tracing::subscriber::set_global_default(subscriber)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::{Breakdown, FrameBegin, FrameEnd, ManualClock, RingRecorder, Settings};
    use super::*;

    #[test]
    fn function_names_keep_the_type_and_the_function() {
        assert_eq!(
            short_function("egui::context::Context::tessellate"),
            "Context::tessellate"
        );
        assert_eq!(short_function("Painter::paint"), "Painter::paint");
        assert_eq!(short_function("run"), "run");
    }

    /// BAS-14's done criterion, on spans shaped as eframe and egui-wgpu make them: a recorded frame shows
    /// tessellate, upload and present.
    #[test]
    fn eframe_s_spans_become_scopes_of_the_frame() {
        let clock = ManualClock::new();
        let rec =
            Recorder::new(RingRecorder::with_clock(Settings::default(), clock.clone()).unwrap());
        let subscriber = tracing_subscriber::registry()
            .with(PhaseLayer::new(rec.clone(), PhaseSettings::default()));
        tracing::subscriber::with_default(subscriber, || {
            rec.frame_begin(FrameBegin::default());
            clock.advance(Duration::from_millis(2));
            rec.frame_end(&FrameEnd::default());
            {
                let _s = tracing::info_span!(target: "egui::context", "tessellate").entered();
                clock.advance(Duration::from_millis(1));
            }
            {
                let _s = tracing::info_span!(target: "egui_wgpu::winit", "function_scope", "{}", "egui_wgpu::winit::Painter::paint_and_update_textures").entered();
                {
                    let _u = tracing::info_span!(target: "egui_wgpu::renderer", "update_texture")
                        .entered();
                    clock.advance(Duration::from_millis(1));
                }
                let _p = tracing::info_span!(target: "egui_wgpu::winit", "present").entered();
                clock.advance(Duration::from_millis(4));
            }
            // Not one of the targets.
            let _other = tracing::info_span!(target: "my_app", "mine").entered();
            // eframe starts the next frame: its preparation is no part of this one.
            tracing::event!(target: "eframe::native::wgpu_integration", tracing::Level::INFO, tracy.frame_mark = true);
            let _prepare =
                tracing::info_span!(target: "eframe::native::wgpu_integration", "Prepare")
                    .entered();
            clock.advance(Duration::from_millis(1));
        });
        rec.frame_begin(FrameBegin::default());
        let mut b = Breakdown::default();
        rec.breakdown(rec.last(Duration::from_secs(5)), &mut b);
        let names: Vec<(&str, ScopeKind)> = b.scopes.iter().map(|s| (&*s.name, s.kind)).collect();
        assert!(
            names.contains(&("tessellate", ScopeKind::Counted)),
            "{names:?}"
        );
        assert!(
            names.contains(&("update_texture", ScopeKind::Counted)),
            "{names:?}"
        );
        assert!(
            names.contains(&("Painter::paint_and_update_textures", ScopeKind::Counted)),
            "{names:?}"
        );
        assert!(
            names.contains(&("present", ScopeKind::NotCounted)),
            "{names:?}"
        );
        assert!(!names.iter().any(|(n, _)| *n == "mine"), "{names:?}");
        assert!(!names.iter().any(|(n, _)| *n == "Prepare"), "{names:?}");
        let h = rec.health();
        assert_eq!((h.outside_frame, h.stale_scopes), (0, 0), "{h:?}");
    }
}
