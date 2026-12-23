//! An OS window next to the main one that costs nothing while nobody sees it (PLT-24).

use egui::{
    Context, Id, Ui, ViewportBuilder, ViewportClass, ViewportEvent, ViewportId, ViewportIdMap,
    ViewportIdSet,
};

/// What [`crate::run_native`] and [`show_window`] tell each other, kept in the context's memory. Absent where the
/// app runs on eframe's own loop.
#[derive(Clone, Default)]
struct Told {
    /// The windows shown through [`show_window`].
    shown: ViewportIdSet,
    /// A window of the app that draws itself: egui's own `show_viewport_deferred`.
    #[cfg_attr(
        not(all(
            any(feature = "glow", feature = "wgpu"),
            unix,
            not(any(target_os = "macos", target_os = "ios", target_os = "android"))
        )),
        expect(dead_code, reason = "only the runner reads it")
    )]
    has_deferred: bool,
    /// This pass runs only for a window that was told to close: none may be painted.
    is_unpainted: bool,
    /// The pass that runs now is not painted ([`run_unpainted`]).
    is_discarded: bool,
    /// Closes that a window got in an unpainted pass. eframe keeps them until the window is painted.
    closes: ViewportIdMap<usize>,
}

fn key() -> Id {
    Id::new("ve_native::told")
}

fn told<R>(ctx: &Context, read: impl FnOnce(&mut Told) -> R) -> Option<R> {
    ctx.data_mut(|d| {
        let mut told = d.get_temp::<Told>(key())?;
        let result = read(&mut told);
        d.insert_temp(key(), told);
        Some(result)
    })
}

/// From now on eframe is told of every window of `ctx` when it may be painted.
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "only the runner sets it, which is built on Linux with a renderer"
    )
)]
pub(crate) fn tell_hidden(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(key(), Told::default()));
}

#[cfg(all(
    any(feature = "glow", feature = "wgpu"),
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
pub(crate) use runner::*;

/// The runner's side.
#[cfg(all(
    any(feature = "glow", feature = "wgpu"),
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod runner {
    use egui::{Context, OrderedViewportIdMap, ViewportClass, ViewportId, ViewportOutput};

    use super::told;

    /// Whether [`super::show_window`] shows the window `id`.
    pub(crate) fn is_shown_here(ctx: &Context, id: ViewportId) -> bool {
        told(ctx, |t| t.shown.contains(&id)).unwrap_or(false)
    }

    /// Whether the app has a window that draws itself, outside the main window's frame.
    pub(crate) fn has_deferred(ctx: &Context) -> bool {
        told(ctx, |t| t.has_deferred).unwrap_or(false)
    }

    /// Whether the next passes run without painting any window.
    pub(crate) fn set_unpainted(ctx: &Context, is_unpainted: bool) {
        told(ctx, |t| t.is_unpainted = is_unpainted);
    }

    pub(crate) fn is_discarded(ctx: &Context) -> bool {
        told(ctx, |t| t.is_discarded).unwrap_or(false)
    }

    /// Notes the windows a pass leaves behind.
    pub(crate) fn note_windows(ctx: &Context, windows: &OrderedViewportIdMap<ViewportOutput>) {
        told(ctx, |t| {
            t.shown.retain(|id| windows.contains_key(id));
            t.closes.retain(|id, _| windows.contains_key(id));
            let mut deferred = windows
                .iter()
                .filter(|(_, w)| w.class == ViewportClass::Deferred);
            t.has_deferred = deferred.any(|(id, _)| !t.shown.contains(id));
        });
    }
}

/// Shows a window of the app next to the main one: [`Context::show_viewport_immediate`], but a window whose last
/// frame is not on the display yet stays open without being drawn, and the answer is `None`. So is a hidden one (on
/// another workspace, behind another tab), for as long as nobody sees it.
///
/// Call it every pass while the window should exist, with the same `id` and `builder` as before. Only an app
/// started with [`crate::run_native`] on Wayland knows this of its windows; elsewhere every call draws.
///
/// `add` always sees a request to close, also in a hidden window, where it runs without being painted. If the window
/// stays open it sees the same request once more when the window is seen again. `add` also runs once more when a
/// widget asks egui to discard the pass, and only the first run sees the events: remember a close seen in any run.
pub fn show_window<T>(
    ctx: &Context,
    id: ViewportId,
    builder: ViewportBuilder,
    mut add: impl FnMut(&mut Ui, ViewportClass) -> T,
) -> Option<T> {
    let is_unpainted = told(ctx, |t| {
        t.shown.insert(id);
        t.is_unpainted
    });
    let info = ctx.input(|i| i.raw.viewports.get(&id).cloned());
    let (Some(is_unpainted), Some(info), false) = (is_unpainted, info, ctx.embed_viewports())
    else {
        // a window is painted when it is made
        return Some(ctx.show_viewport_immediate(id, builder, add));
    };
    // `None`: its first frame was not shown yet. `minimized` says nothing: Wayland never tells when that ends.
    if info.occluded == Some(false) && !is_unpainted {
        told(ctx, |t| t.closes.remove(&id));
        return Some(ctx.show_viewport_immediate(id, builder, add));
    }
    let is_close = |e: &&ViewportEvent| matches!(e, ViewportEvent::Close);
    let closes = info.events.iter().filter(is_close).count();
    let seen = told(ctx, |t| t.closes.insert(id, closes)).flatten();
    let answer = (closes > seen.unwrap_or(0)).then(|| run_unpainted(ctx, id, &mut add));
    // Keeps the window without a pass of its own: the runner never hands eframe the redraw of such a window, so the
    // empty closure does not paint.
    ctx.show_viewport_deferred(id, builder, |_, _| {});
    answer.flatten()
}

/// Runs the ui of the window `id` as eframe does, and drops the picture.
fn run_unpainted<T>(
    ctx: &Context,
    id: ViewportId,
    add: &mut impl FnMut(&mut Ui, ViewportClass) -> T,
) -> Option<T> {
    let (time, viewports) = ctx.input(|i| (i.raw.time, i.raw.viewports.clone()));
    let mut input = ctx.input_for(id, |i| i.raw.clone());
    input.viewport_id = id;
    input.time = time;
    input.viewports = viewports;
    input.events.clear();
    let mut answer = None;
    told(ctx, |t| t.is_discarded = true);
    // the runner's plugin keeps the textures of this pass for the next painted one
    let output = ctx.run_ui(input, |ui| {
        answer = Some(add(ui, ViewportClass::Immediate));
    });
    told(ctx, |t| t.is_discarded = false);
    for (window, output) in &output.viewport_output {
        for command in &output.commands {
            ctx.send_viewport_cmd_to(*window, command.clone());
        }
    }
    output.drop_without_applying_deltas();
    answer
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use egui::{RawInput, ViewportInfo};

    use super::*;

    /// Whether the ui of a window runs and whether it is painted, given what the platform says of it.
    fn drawn(info: ViewportInfo, told: bool) -> (bool, bool) {
        let painted = Rc::new(Cell::new(false));
        let paints = Rc::clone(&painted);
        let ctx = Context::default();
        ctx.set_embed_viewports(false);
        // stands in for eframe: runs the window's ui as a pass of its own
        Context::set_immediate_viewport_renderer(move |ctx, mut window| {
            paints.set(true);
            let mut input = RawInput {
                viewport_id: window.ids.this,
                ..RawInput::default()
            };
            let info = ViewportInfo::default();
            input.viewports.insert(window.ids.this, info);
            ctx.run_ui(input, |ui| (window.viewport_ui_cb)(ui))
                .drop_without_applying_deltas();
        });
        if told {
            tell_hidden(&ctx);
        }
        let id = ViewportId::from_hash_of("window");
        let mut input = RawInput::default();
        input.viewports.insert(id, info);
        let mut drawn = false;
        ctx.run_ui(input, |ui| {
            drawn = show_window(ui.ctx(), id, ViewportBuilder::default(), |_, _| ()).is_some();
        })
        .drop_without_applying_deltas();
        (drawn, painted.get())
    }

    fn occluded(occluded: bool) -> ViewportInfo {
        ViewportInfo {
            occluded: Some(occluded),
            ..ViewportInfo::default()
        }
    }

    #[test]
    fn a_window_is_painted_only_once_its_last_frame_was_shown() {
        assert_eq!(drawn(occluded(true), true), (false, false));
        assert_eq!(drawn(occluded(false), true), (true, true));
        assert_eq!(drawn(ViewportInfo::default(), true), (false, false));
    }

    #[test]
    fn without_the_runner_every_window_is_drawn() {
        assert_eq!(drawn(occluded(true), false), (true, true));
    }

    #[test]
    fn a_hidden_window_told_to_close_runs_without_being_painted() {
        let mut info = occluded(true);
        info.events.push(ViewportEvent::Close);
        assert_eq!(drawn(info, true), (true, false));
    }
}
