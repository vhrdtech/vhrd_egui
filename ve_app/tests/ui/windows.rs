//! The shell in a window of `ve_native::run_windows` (WID-24): its widgets' other OS windows are apps of their own. Here
//! they share the test's egui context, as on X11, Windows and macOS; `ve_native_fixture` has them on threads.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::prelude::*;
use ve_app::{At, Grid, Layout, Node, Side, TileKey};
use ve_basics::trim::{TrimLevel, TrimReport};
use ve_frame::{SlotId, ViewportSlot};
use ve_native::{WindowApp, WindowFrame};

/// Fills its tile with its name, and counts what the shell called.
#[derive(Serialize, Deserialize)]
pub(crate) struct Pad {
    name: String,
    /// The score the test last set, taken over by its logic: a change of what is saved, not of the title.
    #[serde(default)]
    score: u32,
    #[serde(skip)]
    calls: Arc<Calls>,
    /// Bytes a trim drops.
    #[serde(skip)]
    cache: usize,
}

#[derive(Default)]
struct Calls {
    inits: AtomicU32,
    score: AtomicU32,
    moves: AtomicU32,
    /// The close requests of a pad named `asker`, which takes them all over.
    closes: AtomicU32,
}

pub(crate) fn pad(name: &str) -> Box<Pad> {
    Box::new(Pad {
        name: name.to_owned(),
        score: 0,
        calls: Arc::default(),
        cache: 100,
    })
}

/// Where a pad notes which tile it is drawn as.
fn tile_id(name: &str) -> egui::Id {
    egui::Id::new(("pad tile", name))
}

/// Where a pad notes that its header was clicked.
fn turned_to() -> egui::Id {
    egui::Id::new("pad turned to")
}

/// What a pad counts into its window's recorder each time it is drawn.
fn counter(name: &str) -> &'static str {
    match name {
        "left" => "pad.left",
        "right" => "pad.right",
        _ => "pad.other",
    }
}

#[typetag::serde]
impl Widget for Pad {
    fn init(&mut self, _cx: &Context) {
        self.calls.inits.fetch_add(1, Ordering::Relaxed);
    }

    fn logic(&mut self, _cx: &Context) {
        self.score = self.calls.score.load(Ordering::Relaxed);
    }

    fn trim_bytes(&self) -> usize {
        self.cache
    }

    fn trim(&mut self, _level: TrimLevel) -> usize {
        std::mem::take(&mut self.cache)
    }

    fn moved(&mut self, _ctx: &egui::Context) {
        self.calls.moves.fetch_add(1, Ordering::Relaxed);
    }

    fn base_title(&self) -> &'static str {
        "Pad"
    }

    fn widget_text(&self) -> egui::WidgetText {
        self.name.as_str().into()
    }

    fn close_asked(&mut self, _ctx: &egui::Context) -> bool {
        self.calls.closes.fetch_add(1, Ordering::Relaxed);
        self.name == "asker"
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, _id: Id) {
        let body = ui.allocate_response(ui.available_size(), egui::Sense::hover());
        let label = format!("{} body", self.name);
        body.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, &label));
        if let Some(rec) = ve_basics::perf::recorder(ui.ctx()) {
            rec.count(counter(&self.name), 1);
        }
        let tile = ve_app::drawn_tile(ui.ctx());
        ui.data_mut(|data| data.insert_temp(tile_id(&self.name), tile));
        if tile.is_some() && ve_app::clicked_header(ui.ctx()) == tile {
            ui.data_mut(|data| data.insert_temp(turned_to(), self.name.clone()));
        }
    }
}

/// The main window's app, with the shell in the test's hands too.
struct Main(Rc<RefCell<Shell>>);

impl WindowApp for Main {
    fn logic(&mut self, ctx: &egui::Context, window: &mut WindowFrame<'_>) {
        WindowApp::logic(&mut *self.0.borrow_mut(), ctx, window);
    }

    fn ui(&mut self, ui: &mut Ui, window: &mut WindowFrame<'_>) {
        WindowApp::ui(&mut *self.0.borrow_mut(), ui, window);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        WindowApp::save(&mut *self.0.borrow_mut(), storage);
    }
}

struct Host(Box<dyn eframe::App>);

impl eframe::App for Host {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.0.logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.0.ui(ui, frame);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.0.save(storage);
    }
}

struct Bench {
    h: Harness<'static, Host>,
    shell: Rc<RefCell<Shell>>,
}

impl Bench {
    /// Pads `left` and `right` side by side, or what `storage` holds.
    fn new(storage: Option<&'static crate::MemStorage>) -> Self {
        let kept: Rc<RefCell<Option<Rc<RefCell<Shell>>>>> = Rc::default();
        let made = kept.clone();
        let h = Harness::builder()
            .with_size(egui::vec2(1100.0, 600.0))
            .build_eframe(move |cc| {
                cc.storage = storage.map(|s| s as &dyn eframe::Storage);
                let make = ve_native::app_creator(move |window| {
                    let options = ShellOptions::new("Windows", ve_basics::build_info!());
                    let options = crate::fixed(options).default_layout(|| {
                        let sides = ["left", "right"].map(|n| (1.0, Layout::Widget(pad(n))));
                        Layout::Horizontal(sides.into())
                    });
                    let shell = Shell::in_window(window, Context::new(Box::new(())), options);
                    let shell = Rc::new(RefCell::new(shell));
                    *made.borrow_mut() = Some(shell.clone());
                    Ok(Box::new(Main(shell)))
                });
                Host(make(cc).expect("the app starts"))
            });
        let shell = kept.borrow_mut().take().expect("made with the app");
        let mut bench = Self { h, shell };
        bench.h.run();
        bench
    }

    /// Moves one of the pads into a window of its own; its name.
    fn send_one_away(&mut self) -> String {
        let menu = self.h.query_all_by_label("☰").last().expect("a menu");
        menu.click();
        self.h.run();
        for entry in ["Send to OS window ⏵", "New window"] {
            self.h.get_by_label(entry).click();
            self.h.run();
        }
        let away: Vec<_> = self.pads().into_iter().filter(|(_, n)| *n == 1).collect();
        assert_eq!(away.len(), 1, "one in the second window: {away:?}");
        away[0].0.clone()
    }

    /// Every pad the shell knows, with the number of its window.
    fn pads(&self) -> Vec<(String, u32)> {
        let shell = self.shell.borrow();
        let names = shell.widgets().map(name_of);
        let mut pads: Vec<_> = names
            .zip(shell.frames().map(|f| f.placement.viewport.0))
            .collect();
        pads.sort();
        pads
    }

    fn rect(&self, name: &str) -> egui::Rect {
        self.h.get_by_label(&format!("{name} body")).rect()
    }

    fn is_shown(&self, name: &str) -> bool {
        self.h.query_by_label(&format!("{name} body")).is_some()
    }

    /// How often the pad was drawn, as the main window's recorder knows.
    fn drawn_in_main(&self, name: &str) -> u64 {
        let shell = self.shell.borrow();
        let rec = shell.recorder();
        let mut counters = Vec::new();
        rec.counters(rec.last(std::time::Duration::from_secs(60)), &mut counters);
        let of = counters.iter().find(|c| *c.name == *counter(name));
        of.map_or(0, |c| c.total)
    }

    fn save(&mut self) -> &'static crate::MemStorage {
        let mut storage = crate::MemStorage::default();
        eframe::App::save(self.h.state_mut(), &mut storage);
        Box::leak(Box::new(storage))
    }
}

fn name_of(widget: &dyn Widget) -> String {
    let json = serde_json::to_value(widget).expect("a pad serializes");
    json["name"].as_str().unwrap_or("?").to_owned()
}

fn is_named(name: &str) -> impl Fn(&dyn Widget) -> bool + Send + Sync + 'static {
    let name = name.to_owned();
    move |w| name_of(w) == name
}

fn other(name: &str) -> &'static str {
    if name == "left" { "right" } else { "left" }
}

#[test]
fn a_widget_in_another_window_is_drawn_found_and_restored() {
    let mut bench = Bench::new(None);
    let away = bench.send_one_away();
    assert!(bench.is_shown(&away) && bench.is_shown(other(&away)));
    let before = bench.pads();
    assert_eq!(before.len(), 2);

    let saved = bench.save();
    let bench = Bench::new(Some(saved));
    assert_eq!(bench.pads(), before, "back in the same windows");
    assert!(bench.is_shown(&away) && bench.is_shown(other(&away)));
}

/// A click on a tile's header, its tab or the rest of its bar, is told to the widget in it; one on a body is not.
#[test]
fn a_click_on_a_header_is_told_to_its_widget() {
    let mut bench = Bench::new(None);
    let turned = |bench: &mut Bench, at: egui::Pos2| {
        crate::pclick(&mut bench.h, at);
        let ctx = bench.h.ctx.clone();
        ctx.data_mut(|data| data.remove_temp::<String>(turned_to()))
    };
    for name in ["left", "right"] {
        let body = bench.rect(name);
        assert_eq!(turned(&mut bench, body.center()), None, "a click in {name}");
        let header = body.top() - ve_frame::HEADER_H / 2.0;
        let tab = egui::pos2(body.left() + 30.0, header);
        assert_eq!(turned(&mut bench, tab).as_deref(), Some(name), "its tab");
        let bar = egui::pos2(body.center().x, header);
        assert_eq!(turned(&mut bench, bar).as_deref(), Some(name), "its bar");
    }
}

/// A click on a tab behind another brings its widget to the front, and is told to that one.
#[test]
fn a_click_on_a_tab_behind_is_told_to_the_widget_it_shows() {
    let mut bench = Bench::new(None);
    let opened = bench
        .shell
        .borrow_mut()
        .open_widget_at(pad("new"), is_named("left"), At::Tab);
    assert!(opened.is_ok());
    bench.h.run();
    assert!(!bench.is_shown("left"), "behind the new one");
    let body = bench.rect("new");
    let tab = egui::pos2(body.left() + 30.0, body.top() - ve_frame::HEADER_H / 2.0);
    crate::pclick(&mut bench.h, tab);
    assert!(bench.is_shown("left"), "the first tab shows");
    let turned = bench
        .h
        .ctx
        .data(|data| data.get_temp::<String>(turned_to()));
    assert_eq!(turned.as_deref(), Some("left"));
}

#[test]
fn a_widget_opens_beside_one_in_another_window() {
    for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
        let mut bench = Bench::new(None);
        let away = bench.send_one_away();
        let (stays, room) = (bench.rect(other(&away)), bench.rect(&away));

        let new = pad("new");
        let calls = new.calls.clone();
        let opened =
            bench
                .shell
                .borrow_mut()
                .open_widget_at(new, is_named(&away), At::Side(side, 0.5));
        assert!(opened.is_ok());
        assert!(
            bench.pads().contains(&("new".to_owned(), 1)),
            "found at once, before that window's next frame"
        );
        bench.h.run();

        let (by, new) = (bench.rect(&away), bench.rect("new"));
        let is_there = match side {
            Side::Left => new.right() <= by.left(),
            Side::Right => by.right() <= new.left(),
            Side::Top => new.bottom() <= by.top(),
            Side::Bottom => by.bottom() <= new.top(),
        };
        assert!(is_there, "{side:?}: {by}, new {new}");
        assert!(room.contains_rect(new), "{side:?}: in that window's room");
        assert_eq!(bench.rect(other(&away)), stays, "the main window's stays");
        assert_eq!(calls.inits.load(Ordering::Relaxed), 1);
        assert_eq!(calls.moves.load(Ordering::Relaxed), 1);
    }
}

#[test]
fn a_tab_opens_in_front_of_one_in_another_window() {
    let mut bench = Bench::new(None);
    let away = bench.send_one_away();
    let opened = bench
        .shell
        .borrow_mut()
        .open_widget_at(pad("new"), is_named(&away), At::Tab);
    assert!(opened.is_ok());
    bench.h.run();
    assert!(bench.is_shown("new") && !bench.is_shown(&away));
    assert!(bench.is_shown(other(&away)));
}

/// What is saved right after the ask, before the other window's next frame, has the widget too.
#[test]
fn a_widget_on_its_way_is_saved() {
    let mut bench = Bench::new(None);
    let away = bench.send_one_away();
    let opened = bench
        .shell
        .borrow_mut()
        .open_widget_at(pad("new"), is_named(&away), At::Tab);
    assert!(opened.is_ok());
    let saved = bench.save();
    let bench = Bench::new(Some(saved));
    assert!(bench.pads().contains(&("new".to_owned(), 1)));
}

/// A widget alone in its window has no grid to open beside: the new one comes back, not readied.
#[test]
fn without_a_grid_the_widget_comes_back() {
    let mut bench = Bench::new(None);
    let menu = bench.h.query_all_by_label("☰").last().expect("a menu");
    menu.click();
    bench.h.run();
    bench.h.get_by_label("Own OS window").click();
    bench.h.run();
    let pads = bench.pads();
    let (away, _) = pads.iter().find(|(_, n)| *n == 1).expect("one away");
    let new = pad("new");
    let calls = new.calls.clone();
    let opened = bench
        .shell
        .borrow_mut()
        .open_widget_at(new, is_named(away), At::Tab);
    assert!(opened.is_err());
    assert_eq!(calls.inits.load(Ordering::Relaxed), 0);
    assert_eq!(bench.pads(), pads, "nothing opened");
}

#[test]
fn retain_reaches_the_other_windows() {
    let mut bench = Bench::new(None);
    let away = bench.send_one_away();
    let gone = is_named(&away);
    bench.shell.borrow_mut().retain(move |w, _| !gone(w));
    assert_eq!(bench.pads().len(), 1, "gone from the search at once");
    bench.h.run();
    assert!(!bench.is_shown(&away));
    assert_eq!(bench.pads(), [(other(&away).to_owned(), 0)]);
}

#[test]
fn a_widget_comes_back_from_another_window() {
    let mut bench = Bench::new(None);
    let away = bench.send_one_away();
    // its menu is the one nearest to its body
    let body = bench.rect(&away).right_top();
    let menus = bench.h.query_all_by_label("☰");
    let menu = menus
        .min_by(|a, b| {
            let far = |r: egui::Rect| r.center().distance(body);
            far(a.rect()).total_cmp(&far(b.rect()))
        })
        .expect("a menu");
    menu.click();
    bench.h.run();
    bench.h.get_by_label("Send to OS window ⏵").click();
    bench.h.run();
    bench.h.get_by_label("Main window").click();
    bench.h.run();
    assert!(bench.pads().iter().all(|(_, n)| *n == 0));
    assert!(bench.is_shown(&away) || bench.is_shown(other(&away)));
}

impl Bench {
    fn set(&mut self, grids: Vec<Grid>) {
        let set = self.shell.borrow_mut().set_grids("", "", grids);
        assert_eq!(set, Ok(()));
        self.h.run();
    }

    fn grids(&self) -> Vec<Grid> {
        self.shell.borrow().grids("", "")
    }
}

/// The tiles of both windows are read and set as one (WID-27).
#[test]
fn widgets_go_to_another_window_and_back_as_one_change() {
    let mut bench = Bench::new(None);
    let before = bench.grids();
    let drawn = |bench: &Bench| {
        ["left", "right"].map(|name| {
            let tile =
                |data: &egui::util::IdTypeMap| data.get_temp::<Option<TileKey>>(tile_id(name));
            bench.h.ctx.data(tile).flatten()
        })
    };
    let known: Vec<_> = bench
        .shell
        .borrow()
        .open_widgets()
        .map(|open| Some(open.tile))
        .collect();
    assert_eq!(drawn(&bench)[..], known[..]);
    let named = |slot| bench.shell.borrow().tile("", "", slot);
    assert_eq!([named(SlotId(0)), named(SlotId(1))][..], known[..]);
    let desks =
        |shell: &Shell| -> Vec<String> { shell.desks().map(|(_, page)| page.to_owned()).collect() };
    assert_eq!(desks(&bench.shell.borrow()), [""]);
    let [left, right] = [0, 1].map(SlotId);
    let tile = |slot| Node::Tabs {
        tabs: vec![slot],
        active: Some(slot),
    };
    let main = |root| Grid {
        root,
        ..Grid::default()
    };
    let alone = Grid {
        window: ViewportSlot(1),
        alone: Some(right),
        ..Grid::default()
    };
    bench.set(vec![main(Some(tile(left))), alone]);
    let grids = bench.grids();
    assert_eq!(grids.len(), 2, "{grids:?}");
    assert_eq!(grids[1].alone, Some(right));
    assert_eq!(drawn(&bench)[..], known[..], "the same tiles");

    // back, and a window with tiles of its own under a number nobody has
    let split = Node::Vertical(vec![(1.0, tile(right)), (3.0, tile(left))]);
    let apart = Grid {
        window: ViewportSlot(2),
        root: Some(split.clone()),
        ..Grid::default()
    };
    bench.set(vec![main(None), apart]);
    let grids = bench.grids();
    let there = grids.iter().find(|g| g.window == ViewportSlot(2));
    let there = there.expect("the window it was given");
    assert_eq!(there.root, Some(split));
    let [up, down] = [right, left].map(|slot| there.sizes[&slot].y);
    assert!((down / up - 3.0).abs() < 0.05, "its sizes: {up}, {down}");
    assert!(bench.rect("right").bottom() < bench.rect("left").top());

    bench.set(before.clone());
    let after = bench.grids();
    assert_eq!(after.len(), 1, "the others closed: {after:?}");
    assert_eq!(after[0].root, before[0].root);
}

impl Bench {
    fn reset_layout(&mut self) {
        let mut shell = self.shell.borrow_mut();
        let fired = shell
            .actions_mut()
            .trigger(ve_app::RESET_LAYOUT, ve_basics::actions::Source::Menu);
        assert_eq!(fired, Ok(()), "an action of the shell");
        drop(shell);
        self.h.run();
    }

    /// Opens `asker` as a tab behind the pad `name`.
    fn open_asker_behind(&mut self, name: &str) -> Arc<Calls> {
        let asker = pad("asker");
        let calls = asker.calls.clone();
        let mut shell = self.shell.borrow_mut();
        let opened = shell.open_widget_at(asker, is_named(name), At::Tab);
        assert!(opened.is_ok());
        drop(shell);
        self.h.run();
        let shown = self.shell.borrow_mut().reveal_widget(is_named(name));
        assert!(shown.is_some(), "{name} is found");
        self.h.run();
        assert!(self.is_shown(name) && !self.is_shown("asker"));
        calls
    }

    /// Presses the close button in the tab of the pad `name`. Steps, not a run to rest: the tab's tooltip takes the
    /// frames of a run, and another window may tell what is in it right after.
    fn close_tab(&mut self, name: &str) {
        let tab = self.h.get_by_label(name).rect();
        self.h.hover_at(tab.center());
        self.h.run_steps(4);
        let close = self
            .h
            .query_all_by_label("Close")
            .map(|n| n.rect().center())
            .find(|p| tab.contains(*p))
            .expect("the tab's close button");
        self.h.drag_at(close);
        self.h.drop_at(close);
        self.h.run_steps(4);
    }
}

/// A widget that takes its closing over stays and comes to the front; the app closes it later (WID-25).
#[test]
fn a_docked_widget_that_asks_first_stays_until_the_app_closes_it() {
    let mut bench = Bench::new(None);
    let calls = bench.open_asker_behind("left");
    bench.close_tab("asker");
    assert_eq!(calls.closes.load(Ordering::Relaxed), 1, "asked once");
    assert!(bench.is_shown("asker"), "in front, to ask");
    bench.close_tab("left");
    assert_eq!(bench.pads().len(), 2, "one that does not ask goes at once");

    let gone = is_named("asker");
    bench.shell.borrow_mut().retain(move |w, _| !gone(w));
    bench.h.run();
    assert_eq!(bench.pads(), [("right".to_owned(), 0)]);
    assert_eq!(
        calls.closes.load(Ordering::Relaxed),
        1,
        "the app never asks"
    );
}

/// The same in another OS window, for its tab and for the window's own close button (WID-25).
#[test]
fn a_widget_that_asks_first_keeps_its_os_window() {
    let mut bench = Bench::new(None);
    let away = bench.send_one_away();
    let calls = bench.open_asker_behind(&away);
    bench.close_tab("asker");
    assert_eq!(calls.closes.load(Ordering::Relaxed), 1, "asked once");
    assert!(bench.is_shown("asker"), "in front, to ask");

    // from here on the other window is a real one, asked to close in every pass: steps, it never rests
    bench.h.ctx.set_embed_viewports(false);
    egui::Context::set_immediate_viewport_renderer(|ctx, mut window| {
        let mut input = egui::RawInput {
            viewport_id: window.ids.this,
            ..Default::default()
        };
        let mut info = egui::ViewportInfo::default();
        info.events.push(egui::ViewportEvent::Close);
        input.viewports.insert(window.ids.this, info);
        ctx.run_ui(input, |ui| (window.viewport_ui_cb)(ui))
            .drop_without_applying_deltas();
    });
    bench.h.run_steps(4);
    assert!(calls.closes.load(Ordering::Relaxed) > 1);
    let left = [("asker".to_owned(), 1), (other(&away).to_owned(), 0)];
    assert_eq!(
        bench.pads(),
        left,
        "its neighbour went, it keeps the window"
    );

    let gone = is_named("asker");
    bench.shell.borrow_mut().retain(move |w, _| !gone(w));
    bench.h.run_steps(4);
    assert_eq!(bench.pads(), left[1..], "gone with its window");
}

/// Reset layout closes widgets as a person does: one that asks first stays, in both windows (WID-25).
#[test]
fn a_reset_layout_keeps_what_asks_first() {
    let mut bench = Bench::new(None);
    let away = bench.send_one_away();
    let there = bench.open_asker_behind(&away);
    let here = bench.open_asker_behind(other(&away));
    bench.reset_layout();
    let closes = [&here, &there].map(|c| c.closes.load(Ordering::Relaxed));
    assert_eq!(closes, [1, 1], "each asked once");
    let left = [("asker", 0), ("asker", 1), ("left", 0), ("right", 0)];
    let left = left.map(|(name, n)| (name.to_owned(), n));
    assert_eq!(bench.pads(), left, "beside the default widgets");

    let gone = is_named("asker");
    bench.shell.borrow_mut().retain(move |w, _| !gone(w));
    bench.h.run();
    bench.reset_layout();
    assert_eq!(bench.pads(), left[2..], "nothing asks: the default layout");
}

/// A window that runs by itself keeps the order its tabs were shown in, through a restart too (WID-29).
#[test]
fn a_tab_closed_in_another_window_shows_the_one_before_it() {
    let mut bench = Bench::new(None);
    let away = bench.send_one_away();
    for name in ["one", "two"] {
        let opened = bench
            .shell
            .borrow_mut()
            .open_widget_at(pad(name), is_named(&away), At::Tab);
        assert!(opened.is_ok());
        bench.h.run();
    }
    for name in ["one", "two", away.as_str()] {
        assert!(
            bench
                .shell
                .borrow_mut()
                .reveal_widget(is_named(name))
                .is_some()
        );
        bench.h.run();
        assert!(bench.is_shown(name));
    }
    let saved = bench.save();
    for mut bench in [bench, Bench::new(Some(saved))] {
        assert!(bench.is_shown(&away));
        bench.close_tab(&away);
        assert!(bench.is_shown("two") && !bench.is_shown("one"));
    }
}

/// Sending takes a widget away too (WID-25).
#[test]
fn a_widget_that_asks_first_is_not_sent() {
    let sent = Rc::default();
    let asker = pad("asker");
    let calls = asker.calls.clone();
    let asker = RefCell::new(Some(asker));
    let options = crate::options()
        .remote(crate::Wire(Rc::clone(&sent)))
        .default_layout(move || match asker.take() {
            Some(asker) => Layout::Widget(asker),
            None => Layout::Tabs(Vec::new()),
        });
    let mut h = crate::harness(options);
    crate::pick(&mut h, &["Send to another machine ⏵", "bench PC"]);
    h.run();
    assert_eq!(calls.closes.load(Ordering::Relaxed), 1, "asked once");
    assert!(sent.borrow().is_empty(), "not sent");
    assert_eq!(h.state().widgets().count(), 1, "it stays");
}

/// What another window tells the main one must not keep it awake (WID-24).
#[test]
fn a_window_that_told_all_rests() {
    let mut bench = Bench::new(None);
    bench.send_one_away();
    // The main window's readout draws both every quarter second, so the other one asks again in most frames, but not in
    // those in which it told all.
    let is_asking = |bench: &Bench| {
        let causes = bench.h.ctx.repaint_causes();
        causes
            .iter()
            .any(|c| c.file.ends_with("ve_app/src/windows.rs"))
    };
    let mut asked = Vec::new();
    for _ in 0..12 {
        bench.h.step();
        asked.push(is_asking(&bench));
    }
    assert!(asked.contains(&false), "it always wants another frame");
}

/// While hidden only its logic runs, on a clock that stands (WID-24).
#[test]
fn a_hidden_window_tells_what_its_logic_changed() {
    let mut bench = Bench::new(None);
    let away = bench.send_one_away();
    let calls = bench.open_asker_behind(&away);
    calls.score.store(7, Ordering::Relaxed);
    let ctx = bench.h.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    for _ in 0..2 {
        let app = bench.h.state_mut();
        let _output = ctx.run_logic(&egui::RawInput::default(), |ctx| {
            eframe::App::logic(app, ctx, &mut frame);
        });
    }
    let shell = bench.shell.borrow();
    let asker = shell.widgets().find(|w| name_of(*w) == "asker");
    let json = serde_json::to_value(asker.expect("told of")).expect("a pad serializes");
    assert_eq!(json["score"], 7);
}

/// They share the test's egui context, which holds the main window's recorder between their frames.
#[test]
fn each_window_s_frames_go_into_its_own_recorder() {
    let mut bench = Bench::new(None);
    let away = bench.send_one_away();
    let stays = other(&away);
    let before = [stays, &away].map(|n| bench.drawn_in_main(n));
    for _ in 0..3 {
        bench.h.step();
    }
    assert_eq!(bench.drawn_in_main(stays), before[0] + 3);
    assert_eq!(bench.drawn_in_main(&away), before[1]);
}

/// The report has the main window's part at once and the other one's as it answers, named with its window.
#[test]
fn a_trim_counts_what_the_other_windows_gave_back() {
    let mut bench = Bench::new(None);
    bench.send_one_away();
    let ctx = bench.h.ctx.clone();
    let parts = |report: &TrimReport| {
        let pads = report.parts.iter().filter(|p| p.name.starts_with("Pad"));
        pads.map(|p| (p.name.clone(), p.freed)).collect::<Vec<_>>()
    };
    let at_once = parts(bench.shell.borrow_mut().trim(&ctx, TrimLevel::Pressure));
    assert_eq!(at_once, [("Pad".to_owned(), 100)]);
    bench.h.run();
    let shell = bench.shell.borrow();
    let all = parts(shell.chrome().last_trim().expect("trimmed"));
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(all[0], at_once[0]);
    assert!(all[1].0.starts_with("Pad (") && all[1].1 == 100, "{all:?}");
}

/// A main window that draws nothing.
struct Blank;

impl WindowApp for Blank {
    fn ui(&mut self, _ui: &mut Ui, _window: &mut WindowFrame<'_>) {}
}

/// A thread may keep a handle for as long as it likes: egui's context goes with the app all the same (BAS-20).
#[test]
fn a_kept_handle_holds_no_context_after_the_app() {
    let mark = Arc::new(());
    let in_context = Arc::clone(&mark);
    let kept = Rc::new(RefCell::new(None));
    let keep = Rc::clone(&kept);
    let mut h = Harness::builder().build_eframe(|cc| {
        cc.egui_ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("mark"), in_context));
        let start = ve_native::app_creator(move |window| {
            let main = window.windows.handle(window.key);
            *keep.borrow_mut() = Some((window.windows.clone(), main));
            Ok(Box::new(Blank))
        });
        Host(start(cc).expect("starts"))
    });
    h.run_steps(2);
    let (windows, main) = kept.borrow_mut().take().expect("the app was made");
    assert!(main.is_open(), "while the app runs");

    drop(h);
    assert_eq!(Arc::strong_count(&mark), 1, "the context is gone");
    assert!(!main.is_open());
    main.wake();
    let late = windows.open(
        ve_native::WindowKey::new("late"),
        egui::ViewportBuilder::default(),
        |_| Box::new(Blank),
    );
    assert!(!late.is_open(), "nothing opens after the end");
}
