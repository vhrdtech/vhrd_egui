use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use egui::accesskit::{Node, NodeId, Role, TreeUpdate};
use egui::epaint::ClippedShape;
use egui::{ColorImage, Context, Id, LayerId, Rect, ViewportId};

use crate::Blank;
use crate::blank::{self, Grounds, Marked, Sheet};
use crate::owner::Owners;

/// The most widgets a [`Shot`] names; the rest is counted ([`crate::Picture::left_out`]).
pub const PARTS_MAX: usize = 4000;

/// The most characters kept of a widget's name and of its value.
pub const TEXT_MAX: usize = 200;

/// A widget on a picture, from the accessibility tree. Its texts are what the app shows: data, whoever wrote it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// What it is.
    pub role: Role,
    /// Its accessible name; empty when it has none.
    pub name: String,
    /// Its text or number; empty when it has none, when it is a password, or when most of it is outside the picture.
    pub value: String,
    /// Its visible rectangle: points of the window in a [`Shot`], pixels of the picture in a [`crate::Picture`].
    pub rect: Rect,
    /// Whether it can be used.
    pub enabled: bool,
    pub(crate) id: NodeId,
    pub(crate) layer: Option<LayerId>,
}

/// The most passes a frame keeps to read later. Past it they are read at once: a frame that never comes must not
/// collect the trees of three seconds.
const LEAVES_MAX: usize = 8;

/// Something that floats: a window, a popup, a tooltip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Float {
    /// Its layer. A tile that floats itself is on one too: compare with [`crate::Place::layer`].
    pub layer: LayerId,
    /// Its rectangle, in the window's points.
    pub rect: Rect,
    /// The [`crate::Place::root`] of what drew it ([`crate::FloatsOf`]). `None` for what nobody alone drew: the app's own
    /// windows and notices, or a layer that several draw on.
    pub owner: Option<Id>,
}

/// What a pass knows of its widgets before its accessibility tree is out.
pub(crate) struct Pass {
    pixels_per_point: f32,
    /// Visible rectangle and layer of every widget, layer by layer.
    rects: Vec<(NodeId, Rect, LayerId)>,
    floats: Vec<Float>,
    marked: Option<Marked>,
}

/// A pass with its accessibility tree. The widgets are read from it when a picture needs them, on the thread that does.
pub(crate) struct Leaf {
    pass: Pass,
    tree: TreeUpdate,
    page: OnceLock<Arc<Page>>,
}

/// One frame's widgets.
pub(crate) struct Page {
    pixels_per_point: f32,
    parts: Vec<Part>,
    left_out: usize,
    parents: HashMap<NodeId, NodeId>,
    rects: HashMap<NodeId, (Rect, LayerId)>,
    secrets: Vec<Rect>,
    floats: Vec<Float>,
}

/// The frames between asking for the pixels and having them.
#[derive(Default)]
pub(crate) struct Seen {
    /// Those not read yet, the newest last.
    leaves: Vec<Arc<Leaf>>,
    /// The password fields of the others.
    secrets: Vec<Rect>,
    /// What floated, back to front, once per arrangement.
    floats: Vec<Vec<Float>>,
    grounds: Grounds,
}

/// A window's frame: its pixels, and the widgets on it.
#[derive(Clone)]
pub struct Shot {
    /// The window.
    pub window: ViewportId,
    /// Its pixels, as drawn: nothing is blanked here yet. Give out [`Self::picture`] instead.
    pub(crate) image: Arc<ColorImage>,
    pub(crate) page: Arc<Page>,
    pub(crate) secrets: Vec<Rect>,
    floats: Vec<Vec<Float>>,
    pub(crate) grounds: Grounds,
}

impl Pass {
    pub(crate) fn read(ctx: &Context) -> Self {
        let marked = blank::mark(ctx);
        let mut floats: Vec<Float> = ctx.memory(|m| {
            let visible = m.areas().visible_layer_ids();
            m.layer_ids()
                .filter(|layer| visible.contains(layer))
                .filter_map(|layer| {
                    let rect = m.area_rect(layer.id)?;
                    Some(Float {
                        layer,
                        rect,
                        owner: None,
                    })
                })
                .collect()
        });
        let mut rects = Vec::new();
        ctx.viewport(|v| {
            for (layer, widgets) in v.this_pass.widgets.layers() {
                let widget = |w: &egui::WidgetRect| (w.id.accesskit_id(), w.interact_rect, *layer);
                rects.extend(widgets.iter().map(widget));
            }
        });
        let (owners, counts) = Owners::read(ctx);
        // a layer can be moved and scaled as a whole
        for float in &mut floats {
            let count = counts.iter().find(|(layer, _)| *layer == float.layer);
            float.owner = owners.of(float.layer, count.map_or(0, |(_, count)| *count));
            if let Some(to_global) = ctx.layer_transform_to_global(float.layer) {
                float.rect = to_global * float.rect;
            }
        }
        for widgets in rects.chunk_by_mut(|a, b| a.2 == b.2) {
            let to_global = widgets
                .first()
                .and_then(|(_, _, layer)| ctx.layer_transform_to_global(*layer));
            if let Some(to_global) = to_global {
                widgets
                    .iter_mut()
                    .for_each(|(_, rect, _)| *rect = to_global * *rect);
            }
        }
        Self {
            pixels_per_point: ctx.pixels_per_point(),
            rects,
            floats,
            marked: Some(marked),
        }
    }

    /// The layers of the pass, once its shapes are out; `None` when they cannot be told apart for sure.
    pub(crate) fn ground(
        &mut self,
        ctx: &Context,
        shapes: &mut Vec<ClippedShape>,
    ) -> Option<Vec<Sheet>> {
        self.marked.take()?.read(ctx, shapes)
    }

    fn page(&self, tree: &TreeUpdate) -> Page {
        let mut page = Page {
            pixels_per_point: self.pixels_per_point,
            parts: Vec::new(),
            left_out: 0,
            parents: HashMap::new(),
            rects: self
                .rects
                .iter()
                .map(|(id, rect, layer)| (*id, (*rect, *layer)))
                .collect(),
            secrets: Vec::new(),
            floats: self.floats.clone(),
        };
        for (id, node) in &tree.nodes {
            page.parents
                .extend(node.children().iter().map(|child| (*child, *id)));
            let known = page.rects.get(id).copied();
            let bounds = node.bounds().map(points);
            if node.role() == Role::PasswordInput {
                page.secrets.extend(known.map(|k| k.0).or(bounds));
            }
            let Some(rect) = known.map(|k| k.0).or(bounds) else {
                continue;
            };
            page.parts.extend(part(*id, node, rect, known.map(|k| k.1)));
        }
        // the tree has no order of its own
        page.parts.sort_by(|a, b| {
            a.rect
                .min
                .y
                .total_cmp(&b.rect.min.y)
                .then(a.rect.min.x.total_cmp(&b.rect.min.x))
        });
        page.left_out = page.parts.len().saturating_sub(PARTS_MAX);
        page.parts.truncate(PARTS_MAX);
        page
    }
}

#[expect(clippy::cast_possible_truncation, reason = "points on a screen")]
fn points(r: egui::accesskit::Rect) -> Rect {
    Rect::from_min_max(
        egui::pos2(r.x0 as f32, r.y0 as f32),
        egui::pos2(r.x1 as f32, r.y1 as f32),
    )
}

/// The widget of `node`; `None` for one that is not visible or says nothing.
fn part(id: NodeId, node: &Node, rect: Rect, layer: Option<LayerId>) -> Option<Part> {
    let role = node.role();
    let secret = role == Role::PasswordInput;
    let name = clip(node.label().unwrap_or_default());
    let value = match (node.value(), node.numeric_value()) {
        _ if secret => String::new(),
        (Some(text), _) => clip(text),
        (None, Some(number)) => number.to_string(),
        (None, None) => String::new(),
    };
    let silent = matches!(role, Role::GenericContainer | Role::Unknown | Role::Window);
    let says = !name.is_empty() || !value.is_empty() || !silent;
    (rect.is_positive() && says).then(|| Part {
        role,
        name,
        value,
        rect,
        enabled: !node.is_disabled(),
        id,
        layer,
    })
}

pub(crate) fn clip(text: &str) -> String {
    match text.char_indices().nth(TEXT_MAX) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

impl Leaf {
    pub(crate) fn new(pass: Pass, tree: TreeUpdate) -> Arc<Self> {
        Arc::new(Self {
            pass,
            tree,
            page: OnceLock::new(),
        })
    }

    fn page(&self) -> &Arc<Page> {
        self.page
            .get_or_init(|| Arc::new(self.pass.page(&self.tree)))
    }
}

impl Seen {
    pub(crate) fn add(&mut self, leaf: &Arc<Leaf>, ground: Option<Vec<Sheet>>) {
        self.grounds.add(ground);
        if self.floats.last() != Some(&leaf.pass.floats) {
            self.floats.push(leaf.pass.floats.clone());
        }
        if self.leaves.len() >= LEAVES_MAX {
            self.read();
        }
        self.leaves.push(Arc::clone(leaf));
    }

    /// Reads all passes; the widgets of the newest one.
    fn read(&mut self) -> Option<Arc<Page>> {
        let mut newest = None;
        for leaf in self.leaves.drain(..) {
            let page = leaf.page();
            for secret in &page.secrets {
                if !self.secrets.contains(secret) {
                    self.secrets.push(*secret);
                }
            }
            newest = Some(Arc::clone(page));
        }
        newest
    }

    /// The frame with the pixels `image`. It reads the widgets of every pass since it was asked for.
    pub(crate) fn shot(mut self, window: ViewportId, image: &Arc<ColorImage>) -> Option<Shot> {
        Some(Shot {
            window,
            image: Arc::clone(image),
            page: self.read()?,
            secrets: self.secrets,
            floats: self.floats,
            grounds: self.grounds,
        })
    }
}

impl Shot {
    /// The widgets on the frame, from the top down, in points of the window.
    pub fn parts(&self) -> &[Part] {
        &self.page.parts
    }

    /// Pixels of the frame per point.
    pub fn pixels_per_point(&self) -> f32 {
        self.page.pixels_per_point
    }

    /// The whole window, in points.
    pub fn rect(&self) -> Rect {
        let [w, h] = self.image.resolution();
        #[expect(clippy::cast_precision_loss, reason = "pixels of a screen")]
        let size = egui::vec2(w as f32, h as f32) / self.pixels_per_point();
        Rect::from_min_size(egui::Pos2::ZERO, size)
    }

    pub(crate) fn left_out(&self) -> usize {
        self.page.left_out
    }

    /// What floated on the window in any of the frames between asking and the pixels, each arrangement once: an app that
    /// may not show all of its tiles covers what those floated.
    pub fn floats(&self) -> Vec<Float> {
        let mut all: Vec<Float> = Vec::new();
        for float in self.floats.iter().flatten() {
            // the ground of the window, which egui has among the areas
            let is_ground = float.layer == LayerId::background();
            if !is_ground && !all.contains(float) {
                all.push(*float);
            }
        }
        all
    }

    /// The rectangles that floated above `layer` in any of the frames.
    pub(crate) fn above(&self, layer: LayerId) -> Vec<Rect> {
        let mut over = Vec::new();
        for floats in &self.floats {
            for rect in above(floats, layer) {
                if !over.contains(&rect) {
                    over.push(rect);
                }
            }
        }
        over
    }

    /// Whether `part` is fully behind something that floats above it.
    pub(crate) fn is_covered(&self, part: &Part) -> bool {
        part.layer.is_some_and(|layer| {
            above(&self.page.floats, layer).any(|rect| rect.contains_rect(part.rect))
        })
    }

    /// Whether the texts of `part` belong to something `blank` covers.
    pub(crate) fn is_private(&self, part: &Part, blank: Blank) -> bool {
        // a line of a text has no rectangle of its own: it is as private as the widget it is in
        match self.owner(part.id) {
            Some((rect, layer)) => self.grounds.is_private(layer, rect, blank),
            None => blank != Blank::NOTHING,
        }
    }

    /// Visible rectangle and layer of the widget `id`, or of the one it is in.
    fn owner(&self, mut id: NodeId) -> Option<(Rect, LayerId)> {
        for _ in 0..=self.page.parents.len() {
            if let Some(known) = self.page.rects.get(&id) {
                return Some(*known);
            }
            id = *self.page.parents.get(&id)?;
        }
        None
    }

    /// Whether the widget `id` sits in the `Ui` `root`.
    pub(crate) fn is_in(&self, mut id: NodeId, root: Id) -> bool {
        let root = root.accesskit_id();
        // no deeper than there are widgets: a tree has no loops, but this is not the place to find out
        for _ in 0..=self.page.parents.len() {
            if id == root {
                return true;
            }
            match self.page.parents.get(&id) {
                Some(parent) => id = *parent,
                None => return false,
            }
        }
        false
    }
}

fn above(floats: &[Float], layer: LayerId) -> impl Iterator<Item = Rect> + '_ {
    let own = floats.iter().position(|f| f.layer == layer);
    floats.iter().enumerate().filter_map(move |(i, f)| {
        let is_over = match own {
            Some(own) => i > own,
            None => f.layer.order >= layer.order,
        };
        is_over.then_some(f.rect)
    })
}
