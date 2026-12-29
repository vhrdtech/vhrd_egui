//! Cross-reference highlight: hover one item, see every related item light up.

use std::fmt::Debug;
use std::hash::Hash;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use egui::{Context, CornerRadius, Id, IdSet, Rect, Response, Stroke, StrokeKind, Ui, ViewportId};

use crate::Repainter;

/// Register `response` under `key`. While it is hovered, every item registered under the same key (this
/// widget included) is highlighted from the next frame on; returns whether this item is highlighted now.
///
/// ```ignore
/// let r = ui.label("eth0");
/// hover_link(ui, "iface-eth0", &r);   // elsewhere: the rx chart and the status light of eth0
/// ```
///
/// Keys are global to the egui context, and to all that share its links ([`share_hover_links`]). The hovered key is
/// dropped when its item stops being hovered or is not drawn; nothing repaints while the pointer rests.
///
/// The highlight is an outline in the selection stroke's colour; [`hover_link_outline`] draws it in a stroke of
/// the caller's instead.
pub fn hover_link(ui: &Ui, key: impl Hash + Debug, response: &Response) -> bool {
    let lit = link(ui, key, response);
    if lit {
        let stroke = Stroke::new(1.5, ui.visuals().selection.stroke.color);
        outline(ui, response.rect.expand(2.0), stroke, CornerRadius::same(3));
    }
    lit
}

/// [`hover_link`], with the highlight drawn as an outline in `stroke` with corners of `radius`, one stroke width
/// off the item, instead of the default one: in a theme's accent, a status tone. Returns whether this item is
/// highlighted now.
///
/// ```ignore
/// let t = ve_theme::Tokens::of_ui(ui);
/// let stroke = egui::Stroke::new(t.stroke.medium, t.colors.accent);
/// hover_link_outline(ui, ("actor", id), &r, stroke, t.radius.s); // the same key on its calls and grants
/// ```
pub fn hover_link_outline(
    ui: &Ui,
    key: impl Hash + Debug,
    response: &Response,
    stroke: Stroke,
    radius: impl Into<CornerRadius>,
) -> bool {
    let lit = link(ui, key, response);
    if lit {
        outline(
            ui,
            response.rect.expand(stroke.width),
            stroke,
            radius.into(),
        );
    }
    lit
}

/// Registers `response` under `key`; whether the key is lit now.
fn link(ui: &Ui, key: impl Hash + Debug, response: &Response) -> bool {
    let key = Id::unique(key);
    let ctx = ui.ctx();
    let (light, at, repaint) = {
        let links = ctx.plugin_or_default::<Links>();
        let links = links.lock();
        let at = At {
            context: links.context,
            viewport: ctx.viewport_id(),
        };
        (links.light.clone(), at, links.repaint.clone())
    };
    let (is_lit, change) = {
        let mut light = lock(&light);
        light.draw(at, key, repaint);
        let is_lit = light.lit.is_some_and(|l| l.key == key);
        (is_lit, light.point(at, key, response))
    };
    if let Some(others) = change {
        ctx.request_repaint(); // the others of this window change next frame
        others.wake();
    }
    is_lit
}

/// Lights the partners of what is hovered in `ctx` in the windows of `with` too, and the other way round: for an OS
/// window with an egui context of its own, called as it opens. Any number of contexts may share one's. A window is woken
/// only when it shows the key, and only while a [`crate::RepaintOwner`] of its context lives.
pub fn share_hover_links(ctx: &Context, with: &Context) {
    if ctx == with {
        return;
    }
    let light = with.plugin_or_default::<Links>().lock().light.clone();
    let others = ctx.plugin_or_default::<Links>().lock().join(light);
    others.wake();
}

/// Puts out what is hovered in the window `viewport` of `ctx`, for the partners in other windows: call it from the logic
/// of a window nobody sees. It runs no pass then, so its item would stay hovered.
pub fn hide_hover_links(ctx: &Context, viewport: ViewportId) {
    let (light, context) = {
        let links = ctx.plugin_or_default::<Links>();
        let links = links.lock();
        (links.light.clone(), links.context)
    };
    let others = lock(&light).hide(At { context, viewport });
    others.wake();
}

/// One OS window: a viewport of one of the contexts that share a light.
#[derive(Clone, Copy, PartialEq, Eq)]
struct At {
    context: u64,
    viewport: ViewportId,
}

/// What is hovered, and where.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Lit {
    key: Id,
    item: Id,
    at: At,
}

/// The keys of one window.
struct Window {
    at: At,
    /// Those of its last pass, and of the one under way.
    drawn: IdSet,
    drawing: IdSet,
    repaint: Option<Repainter>,
}

/// The windows to repaint for a change, once no lock is held.
#[derive(Default)]
struct Others(Vec<(Repainter, ViewportId)>);

impl Others {
    fn wake(self) {
        for (repaint, viewport) in self.0 {
            repaint.repaint_of(viewport);
        }
    }
}

/// What the contexts share.
#[derive(Default)]
struct Light {
    lit: Option<Lit>,
    /// The hovering item was drawn in the pass under way.
    is_held: bool,
    /// Counts the contexts that joined.
    joined: u64,
    windows: Vec<Window>,
}

fn lock(light: &Mutex<Light>) -> MutexGuard<'_, Light> {
    // A panic under this lock leaves at worst a stale key: nothing of the app runs under it.
    light.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Light {
    /// Notes that the window at `at` shows `key`.
    fn draw(&mut self, at: At, key: Id, repaint: Option<Repainter>) {
        if let Some(window) = self.windows.iter_mut().find(|w| w.at == at) {
            window.drawing.insert(key);
            return;
        }
        self.windows.push(Window {
            at,
            drawn: IdSet::default(),
            drawing: std::iter::once(key).collect(),
            repaint,
        });
    }

    /// Lights `key` while `item` is hovered and puts it out after; the other windows this changes.
    fn point(&mut self, at: At, key: Id, item: &Response) -> Option<Others> {
        let now = Lit {
            key,
            item: item.id,
            at,
        };
        if item.hovered() {
            self.is_held = true;
            (self.lit != Some(now)).then(|| self.set(Some(now), at))
        } else {
            let is_its = self.lit.is_some_and(|l| l.at == at && l.item == item.id);
            is_its.then(|| self.set(None, at))
        }
    }

    /// Changes the light; the windows but `at` that show the old or the new key.
    fn set(&mut self, lit: Option<Lit>, at: At) -> Others {
        let keys = [self.lit, lit].map(|l| l.map(|l| l.key));
        self.lit = lit;
        let shows = |w: &&Window| {
            let mut keys = keys.iter().flatten();
            keys.any(|k| w.drawn.contains(k) || w.drawing.contains(k))
        };
        let others = self.windows.iter().filter(|w| w.at != at).filter(shows);
        Others(
            others
                .filter_map(|w| Some((w.repaint.clone()?, w.at.viewport)))
                .collect(),
        )
    }

    /// At the end of a pass of the window at `at`: the light goes out when its item was not drawn, or its window is
    /// gone. `open`: the viewports of its context.
    fn end_pass(&mut self, at: At, open: &[ViewportId]) -> Option<Others> {
        let is_gone = |a: At| a.context == at.context && a != at && !open.contains(&a.viewport);
        self.windows.retain(|w| !is_gone(w.at));
        if let Some(window) = self.windows.iter_mut().find(|w| w.at == at) {
            std::mem::swap(&mut window.drawn, &mut window.drawing);
            window.drawing.clear();
        }
        let lit = self.lit?;
        let is_held = lit.at != at || std::mem::take(&mut self.is_held);
        (!is_held || is_gone(lit.at)).then(|| self.set(None, at))
    }

    /// The light goes out when what is hovered is in the window at `at`.
    fn hide(&mut self, at: At) -> Others {
        match self.lit {
            Some(lit) if lit.at == at => self.set(None, at),
            _ => Others::default(),
        }
    }

    /// Forgets the windows of a context, and what is hovered there.
    fn leave(&mut self, context: u64) -> Others {
        self.windows.retain(|w| w.at.context != context);
        match self.lit {
            Some(lit) if lit.at.context == context => self.set(None, lit.at),
            _ => Others::default(),
        }
    }
}

/// Keeps the light in its context: a plugin, since egui's memory can be reset while the app runs.
#[derive(Default)]
struct Links {
    light: Arc<Mutex<Light>>,
    /// The number of this context in `light`.
    context: u64,
    repaint: Option<Repainter>,
    /// The context's viewports, as of the last pass.
    open: Vec<ViewportId>,
}

impl Links {
    /// Shares `light` from now on; the windows to repaint for what was hovered here.
    fn join(&mut self, light: Arc<Mutex<Light>>) -> Others {
        let others = lock(&self.light).leave(self.context);
        self.context = {
            let mut light = lock(&light);
            light.joined += 1;
            light.joined
        };
        self.light = light;
        others
    }
}

impl egui::Plugin for Links {
    fn debug_name(&self) -> &'static str {
        "ve_basics::hover_link"
    }

    fn setup(&mut self, ctx: &Context) {
        self.repaint = Some(Repainter::new(ctx.clone()));
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let at = At {
            context: self.context,
            viewport: ui.ctx().viewport_id(),
        };
        self.open.clear();
        ui.input(|i| self.open.extend(i.raw.viewports.keys()));
        let change = lock(&self.light).end_pass(at, &self.open);
        if let Some(others) = change {
            ui.ctx().request_repaint();
            others.wake();
        }
    }
}

impl Drop for Links {
    fn drop(&mut self) {
        let others = lock(&self.light).leave(self.context);
        others.wake();
    }
}

fn outline(ui: &Ui, rect: Rect, stroke: Stroke, radius: CornerRadius) {
    ui.painter()
        .rect_stroke(rect, radius, stroke, StrokeKind::Outside);
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use egui::{Event, Pos2, RawInput};

    use super::*;
    use crate::RepaintOwner;

    /// A window with a context of its own that shows an item under `key`.
    struct Win {
        ctx: Context,
        key: &'static str,
        is_shown: bool,
        is_lit: bool,
        at: Pos2,
        wakes: Arc<AtomicU32>,
        _owner: RepaintOwner,
    }

    impl Win {
        fn new(key: &'static str) -> Self {
            let ctx = Context::default();
            let wakes = Arc::new(AtomicU32::new(0));
            let count = wakes.clone();
            ctx.set_request_repaint_callback(move |_| {
                count.fetch_add(1, Ordering::Relaxed);
            });
            Self {
                _owner: RepaintOwner::new(&ctx),
                ctx,
                key,
                is_shown: true,
                is_lit: false,
                at: Pos2::ZERO,
                wakes,
            }
        }

        fn beside(key: &'static str, main: &Self) -> Self {
            let win = Self::new(key);
            share_hover_links(&win.ctx, &main.ctx);
            win
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = RawInput {
                events,
                ..RawInput::default()
            };
            let out = self.ctx.run_ui(input, |ui| {
                if self.is_shown {
                    let item = ui.button("item");
                    self.at = item.rect.center();
                    self.is_lit = hover_link(ui, self.key, &item);
                }
            });
            out.drop_without_applying_deltas();
        }

        /// Until egui's start and its animations are over, and the wakes until then forgotten.
        fn settle(&mut self) {
            for _ in 0..20 {
                self.frame(Vec::new());
            }
            self.wakes.store(0, Ordering::Relaxed);
        }

        /// egui knows what is under the pointer from the frame before.
        fn hover(&mut self) {
            let at = self.at;
            self.frame(vec![Event::PointerMoved(at)]);
            self.frame(Vec::new());
        }

        /// egui forgets the pointer one frame after it went, and its item is dark in the one after that.
        fn leave(&mut self) {
            self.frame(vec![Event::PointerGone]);
            self.frame(Vec::new());
            self.frame(Vec::new());
        }

        fn woken(&self) -> bool {
            self.wakes.swap(0, Ordering::Relaxed) > 0
        }
    }

    /// The main window and one beside it with the same key, and one with another key.
    fn windows() -> [Win; 3] {
        let main = Win::new("eth0");
        let partner = Win::beside("eth0", &main);
        let stranger = Win::beside("eth1", &main);
        let mut all = [main, partner, stranger];
        all.iter_mut().for_each(Win::settle);
        all
    }

    #[test]
    fn a_partner_in_another_window_lights_up_and_goes_out() {
        let [mut main, mut partner, mut stranger] = windows();
        for is_from_main in [true, false] {
            let (from, to) = if is_from_main {
                (&mut main, &mut partner)
            } else {
                (&mut partner, &mut main)
            };
            from.hover();
            assert!(to.woken());
            assert!(!stranger.woken(), "it does not show the key");
            to.frame(Vec::new());
            stranger.frame(Vec::new());
            assert!(from.is_lit && to.is_lit && !stranger.is_lit);

            from.leave();
            assert!(to.woken());
            assert!(!stranger.woken());
            to.frame(Vec::new());
            assert!(!from.is_lit && !to.is_lit);
        }
    }

    #[test]
    fn nothing_repaints_while_the_pointer_rests() {
        let [mut main, mut partner, _] = windows();
        main.hover();
        partner.settle();
        main.settle();
        main.frame(Vec::new());
        partner.frame(Vec::new());
        assert!(main.is_lit && partner.is_lit);
        assert!(!main.woken() && !partner.woken());
    }

    #[test]
    fn the_light_goes_out_with_its_item_and_with_its_window() {
        let [mut main, mut partner, _] = windows();
        partner.hover();
        main.settle();
        assert!(main.is_lit);
        partner.is_shown = false;
        partner.frame(Vec::new());
        assert!(main.woken());
        main.settle();
        assert!(!main.is_lit);

        partner.is_shown = true;
        partner.settle();
        partner.hover();
        main.settle();
        assert!(main.is_lit);
        // The owner of the context goes with it.
        drop(partner);
        assert!(main.woken());
        main.settle();
        assert!(!main.is_lit);
    }

    #[test]
    fn the_light_goes_out_when_its_window_is_hidden() {
        let [mut main, mut partner, _] = windows();
        partner.hover();
        main.settle();
        assert!(main.is_lit);
        hide_hover_links(&main.ctx, ViewportId::ROOT);
        main.frame(Vec::new());
        assert!(main.is_lit, "the pointer is in the other window");
        main.settle();

        hide_hover_links(&partner.ctx, ViewportId::ROOT);
        assert!(main.woken());
        main.frame(Vec::new());
        assert!(!main.is_lit);

        // Seen again with the pointer still on its item.
        partner.frame(Vec::new());
        assert!(main.woken());
        main.frame(Vec::new());
        assert!(main.is_lit);
    }

    #[test]
    fn windows_that_share_nothing_stay_apart() {
        let (mut one, mut two) = (Win::new("eth0"), Win::new("eth0"));
        one.settle();
        two.settle();
        one.hover();
        assert!(!two.woken());
        two.frame(Vec::new());
        assert!(one.is_lit && !two.is_lit);
    }
}
