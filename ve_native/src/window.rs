//! An OS window next to the main one that costs nothing while nobody sees it (PLT-24).

use egui::{Context, Id, Ui, ViewportBuilder, ViewportClass, ViewportId};

/// Set in the context's memory by [`crate::run_native`] where it tells hidden windows.
#[derive(Clone, Copy)]
struct TellsHidden;

fn key() -> Id {
    Id::new("ve_native::tells_hidden")
}

/// From now on the hidden windows of `ctx` are marked occluded, and drawn again as soon as they are seen.
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "only the runner sets it, which is built on Linux with a renderer"
    )
)]
pub(crate) fn tell_hidden(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(key(), TellsHidden));
}

/// Shows a window of the app next to the main one: [`Context::show_viewport_immediate`], but a hidden window
/// (on another workspace) stays open without being drawn, and the answer is `None`.
///
/// Call it every pass while the window should exist, with the same `id` and `builder` as before. Only an app
/// started with [`crate::run_native`] on Wayland knows its hidden windows; elsewhere every call draws. A window
/// that was asked to close is drawn even when hidden, so `add` always sees the request. `add` runs once more when a
/// widget asks egui to discard the pass, and only the first run sees the events: remember a close seen in any run.
pub fn show_window<T>(
    ctx: &Context,
    id: ViewportId,
    builder: ViewportBuilder,
    add: impl FnMut(&mut Ui, ViewportClass) -> T,
) -> Option<T> {
    if is_hidden(ctx, id) {
        // A deferred window is drawn on its own, not inside this pass. The runner draws the main window first
        // once this one is seen, which makes it an immediate one again: the empty closure never paints.
        ctx.show_viewport_deferred(id, builder, |_, _| {});
        return None;
    }
    Some(ctx.show_viewport_immediate(id, builder, add))
}

/// Whether nobody sees the window `id`, as far as the runner told.
fn is_hidden(ctx: &Context, id: ViewportId) -> bool {
    if ctx.embed_viewports() || ctx.data(|d| d.get_temp::<TellsHidden>(key())).is_none() {
        return false;
    }
    ctx.input(|i| {
        let info = i.raw.viewports.get(&id);
        info.is_some_and(|v| v.visible() == Some(false) && !v.close_requested())
    })
}

#[cfg(test)]
mod tests {
    use egui::{RawInput, ViewportEvent, ViewportInfo};

    use super::*;

    /// Whether a window is drawn, given what the platform says of it.
    fn drawn(info: ViewportInfo, told: bool) -> bool {
        let ctx = Context::default();
        ctx.set_embed_viewports(false);
        // stands in for eframe: runs the window's ui as a pass of its own
        Context::set_immediate_viewport_renderer(|ctx, mut window| {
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
        drawn
    }

    fn occluded(occluded: bool) -> ViewportInfo {
        ViewportInfo {
            occluded: Some(occluded),
            ..ViewportInfo::default()
        }
    }

    #[test]
    fn a_hidden_window_is_not_drawn() {
        assert!(!drawn(occluded(true), true));
        assert!(drawn(occluded(false), true));
        assert!(drawn(ViewportInfo::default(), true));
    }

    #[test]
    fn without_the_runner_every_window_is_drawn() {
        assert!(drawn(occluded(true), false));
    }

    #[test]
    fn a_hidden_window_told_to_close_is_drawn_once_more() {
        let mut info = occluded(true);
        info.events.push(ViewportEvent::Close);
        assert!(drawn(info, true));
    }
}
