//! The saved widgets and tiles read part by part (WID-28): a widget that does not read keeps its place and its data
//! ([`UnreadWidget`]), a tree that does not read is made anew from its widgets, and only that is lost.

use std::collections::{BTreeMap, BTreeSet};

use egui::{Id, Ui, WidgetText};
use serde::de::Error as _;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ve_frame::{FrameState, Slot, SlotId};
use ve_i18n::t;
use ve_shell::saved::{self, Carried, Reading, Unread};
use ve_theme::{EmptyAction, EmptyState};
use ve_widget::context::Context;
use ve_widget::{FrameSpec, Widget, WidgetInfo};

use crate::shown::{self, Shown};
use crate::state::{Desk, Desks, Tree, Widgets};

/// The type name an [`UnreadWidget`] is saved under.
const UNREAD: &str = "ve_app::Unread";

/// A widget in the place of one whose saved state did not read. It holds that state as it was, and is saved with it: each
/// start tries again.
#[derive(Serialize, Deserialize)]
pub(crate) struct UnreadWidget {
    saved: Value,
    why: String,
    /// What the widget is called ([`name`]).
    title: String,
    /// This build can make a new one.
    #[serde(skip)]
    can_start: bool,
    /// The person asked for a new one.
    #[serde(skip)]
    fresh: Option<Box<dyn Widget>>,
}

/// The type of the saved `widget`.
fn kind(widget: &Value) -> &str {
    widget["type"].as_str().unwrap_or_default()
}

/// What the saved `widget` is called: by its title where this build has the widget, else by its type.
fn name(widget: &Value) -> String {
    let kind = kind(widget);
    if let Some(info) = info(kind) {
        return info.base_title.to_owned();
    }
    match kind.rsplit("::").next() {
        Some(last) if !last.is_empty() => last.to_owned(),
        _ => t!("unnamed-widget"),
    }
}

fn info(kind: &str) -> Option<&'static WidgetInfo> {
    let mut all = inventory::iter::<WidgetInfo>();
    all.find(|info| (info.spawn_fn)().typetag_name() == kind)
}

/// A new widget of the type `kind`: as the open-widget menu makes it, else from nothing but its type.
fn fresh(kind: &str) -> Option<Box<dyn Widget>> {
    match info(kind) {
        Some(info) => Some((info.spawn_fn)()),
        None => serde_json::from_value(json!({ "type": kind })).ok(),
    }
}

#[typetag::serde(name = "ve_app::Unread")]
impl Widget for UnreadWidget {
    fn init(&mut self, _cx: &Context) {
        self.can_start = fresh(kind(&self.saved)).is_some();
    }

    fn base_title(&self) -> &'static str {
        "Unreadable widget"
    }

    fn widget_text(&self) -> WidgetText {
        self.title.clone().into()
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: t!("unread-about"),
            scroll: egui::Vec2b::TRUE,
            ..FrameSpec::default()
        }
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, _id: Id) {
        let start = EmptyAction::new(
            "start",
            t!("unread-start"),
            t!("unread-start-help", widget = self.title.clone()),
        );
        let start = if self.can_start {
            start
        } else {
            start.disabled_because(t!("unread-start-off"))
        };
        let shown = EmptyState::new(t!("unread-title", widget = self.title.clone()))
            .text(t!("unread-text", why = self.why.clone()))
            .action(start)
            .show(ui);
        if shown.clicked.is_some() {
            self.fresh = fresh(kind(&self.saved));
        }
    }

    fn replacement(&mut self) -> Option<Box<dyn Widget>> {
        self.fresh.take()
    }
}

/// Reads saved desks; [`Self::lost`] fills with what did not read.
#[derive(Default)]
pub(crate) struct Reader {
    pub(crate) lost: Vec<Unread>,
    /// A whole desk did not read.
    pub(crate) is_desk_lost: bool,
}

impl Reader {
    /// The desks by owner and page.
    ///
    /// # Errors
    ///
    /// When `saved` is not even a map of maps.
    pub(crate) fn desks(&mut self, saved: Value) -> Result<Desks, serde_json::Error> {
        let owners: BTreeMap<String, BTreeMap<String, Value>> = serde_json::from_value(saved)?;
        let mut desks = Desks::default();
        for (owner, pages) in owners {
            for (page, saved) in pages {
                let place = ["desks".to_owned(), owner.clone(), page.clone()];
                let title = saved["title"].as_str().unwrap_or(&page).to_owned();
                match self.desk(&place, saved) {
                    Ok(desk) => {
                        let pages = desks.0.entry(owner.clone()).or_default();
                        pages.insert(page, desk);
                    }
                    Err((saved, why)) => {
                        self.is_desk_lost = true;
                        let lost = Unread::new(place.to_vec(), saved, why);
                        self.lost.push(lost.named(t!("reset-page", page = title)));
                    }
                }
            }
        }
        Ok(desks)
    }

    fn desk(&mut self, place: &[String], mut saved: Value) -> Result<Desk, (Value, String)> {
        carried(&mut saved).put_back(&mut saved);
        let Some(slots) = saved["widgets"]["slots"].as_array().cloned() else {
            return Err((saved, "it has no widgets".to_owned()));
        };
        let below = |keys: &[&str]| {
            let keys = keys.iter().map(|key| (*key).to_owned());
            place.iter().cloned().chain(keys).collect::<Vec<_>>()
        };
        let ids = slots.iter().filter_map(|slot| slot["id"].as_u64());
        let mut free = ids.max().map_or(0, |id| id.saturating_add(1));
        let mut read = Vec::new();
        for slot in slots {
            if slot["id"].as_u64().is_none() {
                free = free.saturating_add(1);
            }
            read.extend(self.slot(&below(&["widgets", "slots"]), slot, free));
        }
        let next_id = saved["widgets"]["next_id"].as_u64().unwrap_or(free);

        let mut desk = Desk::empty();
        if let Some(title) = saved["title"].as_str() {
            title.clone_into(&mut desk.title);
        }
        desk.widgets = Widgets::restored(read, next_id);
        if let Some(tree) = self.tree(below(&["tree"]), &saved["tree"]) {
            desk.tree = tree;
        }
        for (n, tree) in saved["extra"].as_object().into_iter().flatten() {
            let tree = self.tree(below(&["extra", n]), tree);
            if let Some((n, tree)) = n.parse().ok().zip(tree) {
                desk.extra.insert(n, tree);
            }
        }
        desk.shown = Shown::read(&saved, &desk.widgets);
        let known = ["title", "widgets", "tree", "extra", shown::KEY];
        desk.carried = Carried::unknown(&saved, &known);
        Ok(desk)
    }

    /// A tile tree. Without one its window's widgets get a tab each.
    fn tree(&mut self, place: Vec<String>, saved: &Value) -> Option<Tree> {
        match Tree::deserialize(saved) {
            Ok(tree) => Some(tree),
            Err(why) => {
                let lost = Unread::new(place, saved.clone(), why);
                self.lost.push(lost.named(t!("reset-tiles")));
                None
            }
        }
    }

    /// The widget of a slot with its frame state; `None` for what is no slot at all.
    fn slot(
        &mut self,
        place: &[String],
        mut saved: Value,
        free: u64,
    ) -> Option<Slot<Box<dyn Widget>>> {
        let lose = |saved: Value, why: String| {
            let name = t!("reset-widget", widget = name(&saved["widget"]));
            Unread::new(place.to_vec(), saved, why).named(name)
        };
        if !saved["widget"].is_object() {
            self.lost.push(lose(saved, "it holds no widget".to_owned()));
            return None;
        }
        let was_unread = unwrap(&mut saved["widget"]);
        let carried = carried(&mut saved);
        carried.put_back(&mut saved);

        let base = match Box::<dyn Widget>::deserialize(&saved["widget"]) {
            Ok(_) => saved["widget"].clone(),
            Err(why) => match base(&saved["widget"]) {
                Some(base) => base,
                None => {
                    let old = saved["widget"].take();
                    let title = name(&old);
                    // serde would list every type there is
                    let why = match fresh(kind(&old)) {
                        Some(_) => why.to_string(),
                        None => t!("unread-no-type", kind = kind(&old)),
                    };
                    let mut below = place.to_vec();
                    below.extend([saved["id"].to_string(), "widget".to_owned()]);
                    let mut lost = Unread::new(below, old.clone(), &why)
                        .named(t!("reset-widget", widget = title.clone()));
                    lost.is_known = was_unread;
                    self.lost.push(lost);
                    saved["widget"] =
                        json!({ "type": UNREAD, "saved": old, "why": why, "title": title });
                    saved["widget"].clone()
                }
            },
        };
        let frame = serde_json::to_value(FrameState::default()).unwrap_or_default();
        let fresh = json!({ "id": SlotId(free), "widget": base, "frame": frame });
        let id = saved["id"].to_string();
        match saved::read::<Slot<Box<dyn Widget>>>(saved.clone(), &carried, &fresh) {
            Ok(Reading {
                mut value,
                carried,
                unread,
            }) => {
                value.carried = (!carried.is_empty())
                    .then(|| carried.to_text().ok())
                    .flatten();
                let mut above = place.to_vec();
                above.push(id);
                // a try makes every widget the app has, for its type: only where it is told
                let title = (!unread.is_empty()).then(|| name(&saved["widget"]));
                let named = unread.into_iter().map(|lost| {
                    let widget = title.clone().unwrap_or_default();
                    let name = match (lost.at.first().map(String::as_str), lost.at.get(1)) {
                        (Some("widget"), Some(field)) => {
                            t!(
                                "reset-field",
                                widget = widget,
                                field = field.replace('_', " ")
                            )
                        }
                        _ => t!("reset-place", widget = widget),
                    };
                    lost.named(name).under(&above)
                });
                self.lost.extend(named);
                Some(value)
            }
            Err(why) => {
                self.lost.push(lose(saved, why.to_string()));
                None
            }
        }
    }
}

/// Takes what another build saved out of `saved`.
fn carried(saved: &mut Value) -> Carried {
    let text = saved.as_object_mut().and_then(|s| s.remove("carried"));
    text.as_ref()
        .and_then(Value::as_str)
        .map(Carried::from_text)
        .unwrap_or_default()
}

/// The saved form of a new widget of `widget`'s type, when `widget` reads into it at least in part.
fn base(widget: &Value) -> Option<Value> {
    let base = serde_json::to_value(fresh(kind(widget))?).ok()?;
    let read = saved::read::<Box<dyn Widget>>(widget.clone(), &Carried::default(), &base).ok()?;
    let lost: BTreeSet<_> = read.unread.iter().filter_map(|u| u.at.first()).collect();
    let fields = widget.as_object()?.keys().filter(|key| *key != "type");
    (lost.is_empty() || lost.len() < fields.count()).then_some(base)
}

/// Puts the saved widget of an [`UnreadWidget`] in its place; whether it was one.
fn unwrap(widget: &mut Value) -> bool {
    let mut is_unread = false;
    // one in another only by a hand that wrote the file
    while kind(widget) == UNREAD && widget["saved"].is_object() {
        *widget = widget["saved"].take();
        is_unread = true;
    }
    is_unread
}

/// Whether `widget` stands for one that did not read.
pub(crate) fn is_unread(widget: &dyn Widget) -> bool {
    widget.typetag_name() == UNREAD
}

/// Takes the saved layout `saved` of the shell format `from` to this build's, a step per version, so that a new version
/// resets nothing. The numbers in it are the caller's to set.
///
/// # Errors
///
/// When it is not of the shape of its version.
pub(crate) fn migrate(mut saved: Value, from: u32) -> Result<Value, serde_json::Error> {
    if from < 2 {
        widgets_out_of_the_tree(&mut saved)?;
    }
    if from < 3 {
        // one desk, then one per page; the chrome's state beside it went to a key of its own
        let mut desk = serde_json::Map::new();
        for key in ["widgets", "tree", "extra"] {
            if let Some(value) = saved.get_mut(key) {
                desk.insert(key.to_owned(), value.take());
            }
        }
        saved = json!({ "desks": { "": desk } });
    }
    if from < 4 {
        // one set of pages, then one per owner
        let Some(pages) = saved.get_mut("desks") else {
            return Err(serde_json::Error::custom("a layout without desks"));
        };
        *pages = json!({ "": pages.take() });
    }
    Ok(saved)
}

/// Version 1 held the widgets in the panes of the tree; 2 holds them in slots that the panes name.
fn widgets_out_of_the_tree(saved: &mut Value) -> Result<(), serde_json::Error> {
    let tiles = saved.pointer_mut("/tree/tiles/tiles");
    let Some(tiles) = tiles.and_then(Value::as_object_mut) else {
        return Err(serde_json::Error::custom("a layout without tiles"));
    };
    let mut slots = Vec::new();
    for pane in tiles.values_mut().filter_map(|tile| tile.get_mut("Pane")) {
        let id = slots.len();
        let widget = std::mem::replace(pane, json!(id));
        slots.push(json!({ "id": id, "widget": widget, "frame": {} }));
    }
    if let Some(saved) = saved.as_object_mut() {
        let widgets = json!({ "next_id": slots.len(), "slots": slots });
        saved.insert("widgets".to_owned(), widgets);
    }
    Ok(())
}
