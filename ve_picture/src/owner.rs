//! Which tile a floating layer belongs to: the one that was being drawn as its widgets came.
//!
//! egui has no such link: a tooltip, a menu or a card is a layer of the window. A tile draws them while it draws itself
//! though, so the widgets a layer gets meanwhile are the tile's.

use egui::{Context, Id, LayerId};

/// The most parts of layers told apart in one pass of a window; what comes past them has no owner.
const DRAWN_MAX: usize = 512;

/// How many widgets each layer had as something began to draw itself.
#[must_use = "what floats gets its owner once `end` is called"]
pub struct FloatsOf {
    pass: u64,
    counts: Vec<(LayerId, usize)>,
}

/// The widgets `from..to` of `layer` came while `root` drew itself.
#[derive(Clone)]
struct Drawn {
    layer: LayerId,
    from: usize,
    to: usize,
    root: Id,
}

/// What was drawn in the last pass of a window and in the one before.
#[derive(Clone, Default)]
pub(crate) struct Owners {
    pass: u64,
    now: Vec<Drawn>,
    before: Vec<(LayerId, Id)>,
}

impl FloatsOf {
    /// Something begins to draw itself in the window of `ctx`.
    pub fn begin(ctx: &Context) -> Self {
        Self {
            pass: ctx.cumulative_pass_nr(),
            counts: counts(ctx),
        }
    }

    /// It is drawn: what floats since [`Self::begin`] is of `root`, the [`crate::Place::root`] of what drew it. Of one
    /// inside another, the outer one is the owner.
    pub fn end(self, ctx: &Context, root: Id) {
        let pass = ctx.cumulative_pass_nr();
        if pass != self.pass {
            return;
        }
        let had = |layer: LayerId| {
            let known = self.counts.iter().find(|(l, _)| *l == layer);
            known.map_or(0, |(_, count)| *count)
        };
        let grown: Vec<Drawn> = counts(ctx)
            .into_iter()
            .map(|(layer, to)| Drawn {
                layer,
                from: had(layer),
                to,
                root,
            })
            .filter(|drawn| drawn.from < drawn.to)
            .collect();
        let id = key(ctx);
        ctx.data_mut(|data| {
            let owners = data.get_temp_mut_or_default::<Owners>(id);
            owners.begin(pass);
            owners.now.retain(|inner| {
                let is_inside =
                    |outer: &Drawn| outer.layer == inner.layer && outer.from <= inner.from;
                !grown.iter().any(is_inside)
            });
            let room = DRAWN_MAX.saturating_sub(owners.now.len());
            owners.now.extend(grown.into_iter().take(room));
        });
    }
}

impl Owners {
    /// Those of the window `ctx` draws, at the end of a pass.
    pub(crate) fn read(ctx: &Context) -> (Self, Vec<(LayerId, usize)>) {
        let (id, pass) = (key(ctx), ctx.cumulative_pass_nr());
        let owners = ctx.data_mut(|data| {
            let owners = data.get_temp_mut_or_default::<Self>(id);
            owners.begin(pass);
            owners.clone()
        });
        (owners, counts(ctx))
    }

    /// Goes on to `pass`, keeping the owners of the one before it.
    fn begin(&mut self, pass: u64) {
        if self.pass == pass {
            return;
        }
        let is_next = self.pass + 1 == pass;
        let last = std::mem::take(&mut self.now);
        self.before.clear();
        if is_next {
            for drawn in &last {
                let of_layer = || last.iter().filter(|d| d.layer == drawn.layer);
                if of_layer().all(|d| d.root == drawn.root) {
                    self.before.push((drawn.layer, drawn.root));
                }
            }
        }
        self.pass = pass;
    }

    /// Whose `layer` is, which has `count` widgets: `None` when not all of them came while one and the same drew itself.
    pub(crate) fn of(&self, layer: LayerId, count: usize) -> Option<Id> {
        if count == 0 {
            // not drawn in this pass, but in the one before
            let last = self.before.iter().find(|(l, _)| *l == layer);
            return last.map(|(_, root)| *root);
        }
        let of_layer = || self.now.iter().filter(|drawn| drawn.layer == layer);
        let root = of_layer().next()?.root;
        let drawn: usize = of_layer().map(|drawn| drawn.to - drawn.from).sum();
        (drawn == count && of_layer().all(|drawn| drawn.root == root)).then_some(root)
    }
}

fn key(ctx: &Context) -> Id {
    Id::unique(("ve_picture::owners", ctx.viewport_id()))
}

/// How many widgets each layer has in the running pass.
fn counts(ctx: &Context) -> Vec<(LayerId, usize)> {
    ctx.viewport(|v| {
        let layers = v.this_pass.widgets.layers();
        layers.map(|(layer, rects)| (*layer, rects.len())).collect()
    })
}
