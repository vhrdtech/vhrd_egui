//! What is private does not get onto a picture (PIC-4).
//!
//! The main check draws the same app twice with other private content and wants the same picture, byte for byte: then
//! nothing of it is left, whatever it looks like.

use egui::emath::TSTransform;
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, LayerId, Order, Shadow, Stroke, StrokeKind,
};
use egui::{Id, Painter, Rect, Ui, ViewportId, pos2, vec2};
use egui_kittest::Harness;
use ve_picture::{Blank, Holds, Mark, Outline, Picture, SPOTS_MAX, Tool, What, Why, tell};

use super::{BLANK, PIXELS_MAX, names, pixel, shot};

const SCALES: [f32; 5] = [1.0, 1.1, 1.25, 1.5, 1.7];

/// What lies over the private widget and the plain tile beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    Nothing,
    /// A plain popup with round corners and a shadow, filled with this.
    Popup(Color32),
    /// The same, one step further to the right in every frame.
    Moving,
    /// The private widget itself, in a popup over the plain tile.
    PrivatePopup,
    /// The private widget painted on a layer without an area.
    Raw,
    /// The private widget in a layer that is scaled as a whole.
    Zoomed,
}

struct App {
    /// `None`: it tells nothing.
    holds: Option<Holds>,
    secret: (&'static str, Color32),
    over: Over,
    frame: u8,
}

const ONE: (&str, Color32) = ("hunter2 swordfish", Color32::from_rgb(250, 30, 200));
const OTHER: (&str, Color32) = ("XXXXXXXXXXXXXXXXX", Color32::from_rgb(20, 90, 40));

fn plain() -> Rect {
    Rect::from_min_max(pos2(10.3, 10.7), pos2(150.1, 280.2))
}

/// Paints and tells nothing private: what may be left on a picture.
const NONE: (&str, Color32) = ("", Color32::TRANSPARENT);

/// It touches the plain tile.
fn private() -> Rect {
    Rect::from_min_max(pos2(150.1, 10.7), pos2(380.4, 200.6))
}

/// Partly over the private widget, partly over the plain tile.
fn popup() -> Rect {
    Rect::from_min_max(pos2(100.4, 60.2), pos2(240.7, 150.9))
}

/// Loud up to its edges: ground, line, text, and lines in every direction.
fn paint_secret(painter: &Painter, rect: Rect, (text, color): (&str, Color32)) {
    painter.rect_filled(rect, 0.0, color);
    let line = Stroke::new(1.5, Color32::from_rgb(255 - color.r(), color.g(), 255));
    painter.rect_stroke(rect, 0.0, line, StrokeKind::Inside);
    painter.line_segment([rect.left_top(), rect.right_bottom()], line);
    for y in 0..8_u8 {
        let at = rect.left_top() + vec2(0.0, f32::from(y) * 20.0);
        painter.text(
            at,
            Align2::LEFT_TOP,
            text,
            FontId::monospace(16.0),
            line.color,
        );
    }
}

impl App {
    fn new(holds: Option<Holds>, over: Over) -> Self {
        Self {
            holds,
            secret: ONE,
            over,
            frame: 0,
        }
    }

    fn secret(&self, ui: &mut Ui, rect: Rect) {
        if self.secret == NONE {
            return;
        }
        paint_secret(&ui.painter().with_clip_rect(rect), rect, self.secret);
        let button = Rect::from_min_size(rect.min + vec2(20.0, 20.0), vec2(120.0, 20.0));
        ui.put(button, egui::Button::new(self.secret.0).truncate());
        if let Some(holds) = self.holds {
            tell(ui, rect, holds, |_| None);
        }
    }

    fn ui(&mut self, ui: &mut Ui) {
        self.frame = self.frame.wrapping_add(1);
        let rect = plain();
        ui.painter().rect_filled(rect, 0.0, Color32::GREEN);
        ui.put(
            Rect::from_min_size(rect.min + vec2(5.0, 200.0), vec2(80.0, 20.0)),
            egui::Label::new("Public"),
        );
        tell(ui, rect, Holds::Plain, |_| None);
        match self.over {
            Over::Nothing => self.secret(ui, private()),
            Over::Popup(fill) => {
                self.secret(ui, private());
                popup_at(ui, popup(), fill);
            }
            Over::Moving => {
                self.secret(ui, private());
                let by = vec2(f32::from(self.frame % 16) * 7.3, 0.0);
                popup_at(ui, popup().translate(by), Color32::YELLOW);
            }
            Over::PrivatePopup => {
                egui::Area::new(Id::unique("private"))
                    .fixed_pos(popup().min)
                    .fade_in(false)
                    .show(ui.ctx(), |ui| {
                        ui.allocate_space(popup().size());
                        let rect = Rect::from_min_size(ui.min_rect().min, popup().size());
                        self.secret(ui, rect);
                    });
            }
            Over::Raw => {
                let layer = LayerId::new(Order::Tooltip, Id::unique("raw"));
                if self.secret != NONE {
                    let painter = ui.ctx().layer_painter(layer);
                    paint_secret(&painter.with_clip_rect(popup()), popup(), self.secret);
                }
            }
            Over::Zoomed => {
                let layer = LayerId::new(Order::Background, Id::unique("zoomed"));
                ui.ctx().set_sublayer(ui.layer_id(), layer);
                let to_global = TSTransform::new(vec2(120.3, 40.2), 0.63);
                ui.ctx().set_transform_layer(layer, to_global);
                ui.scope_builder(egui::UiBuilder::new().layer_id(layer), |ui| {
                    ui.set_clip_rect(Rect::EVERYTHING);
                    self.secret(ui, Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0)));
                });
            }
        }
    }
}

fn popup_at(ui: &Ui, rect: Rect, fill: Color32) {
    egui::Area::new(Id::unique("popup"))
        .fixed_pos(rect.min)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            let shadow = Shadow {
                offset: [4, 4],
                blur: 12,
                spread: 2,
                color: Color32::from_black_alpha(120),
            };
            let frame = Frame::new()
                .fill(fill)
                .corner_radius(CornerRadius::same(14))
                .shadow(shadow);
            let shown = frame.show(ui, |ui| ui.allocate_space(rect.size()));
            tell(ui, shown.response.rect, Holds::Plain, |_| None);
        });
}

fn app(app: App, pixels_per_point: f32) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .with_pixels_per_point(pixels_per_point)
        .build_ui_state(|ui, app: &mut App| app.ui(ui), app);
    h.run_steps(3);
    h
}

fn picture_of(state: App, pixels_per_point: f32, blank: Blank, scale: f32) -> Picture {
    let mut h = app(state, pixels_per_point);
    shot(&mut h)
        .picture_without(blank, What::Window, scale, PIXELS_MAX)
        .expect("a window")
}

/// The app with one private content and with the other.
fn both(
    holds: Option<Holds>,
    over: Over,
    pixels_per_point: f32,
    blank: Blank,
    scale: f32,
) -> [Picture; 2] {
    [ONE, OTHER].map(|secret| {
        let state = App {
            secret,
            ..App::new(holds, over)
        };
        picture_of(state, pixels_per_point, blank, scale)
    })
}

fn assert_nothing_left(holds: Option<Holds>, over: Over) {
    let blank = Blank::default().with(Holds::Recorded);
    for pixels_per_point in SCALES {
        let case = format!("{holds:?} under {over:?} at {pixels_per_point}");
        let [one, other] = both(holds, over, pixels_per_point, blank, 1.0);
        let pairs = one.image.pixels().iter().zip(other.image.pixels());
        let left = pairs.filter(|(a, b)| a != b).count();
        assert_eq!(left, 0, "{case}: pixels that depend on what is private");
        // and where something is shown, it is what is there without the private widget
        let without = App {
            secret: NONE,
            ..App::new(holds, over)
        };
        let without = picture_of(without, pixels_per_point, Blank::NOTHING, 1.0);
        let pairs = one.image.pixels().iter().zip(without.image.pixels());
        let left = pairs.filter(|(a, b)| **a != BLANK && a != b).count();
        assert_eq!(left, 0, "{case}: pixels of the private widget");
        assert_eq!(one.parts, other.parts, "{case}");
        assert_eq!(one.blanked, other.blanked, "{case}");
        assert!(!names(&one).contains(&ONE.0), "{case}: {:?}", names(&one));
        assert!(
            one.image.pixels().contains(&Color32::GREEN),
            "{case}: the plain tile is there"
        );
    }
}

/// The checks above and below can fail: unblanked, the two pictures differ.
#[test]
fn an_unblanked_picture_shows_the_difference() {
    for over in [Over::Nothing, Over::Raw, Over::PrivatePopup, Over::Zoomed] {
        let [one, other] = both(Some(Holds::Terminal), over, 1.25, Blank::NOTHING, 1.0);
        assert_ne!(one.image.pixels(), other.image.pixels(), "{over:?}");
    }
}

#[test]
fn nothing_is_left_of_a_blanked_widget() {
    for holds in [Some(Holds::Terminal), Some(Holds::Recorded), None] {
        assert_nothing_left(holds, Over::Nothing);
    }
}

#[test]
fn nothing_shows_through_a_popup() {
    let glass = Color32::from_rgba_unmultiplied(200, 200, 0, 90);
    for fill in [Color32::YELLOW, glass, Color32::TRANSPARENT] {
        assert_nothing_left(Some(Holds::Terminal), Over::Popup(fill));
    }
}

#[test]
fn nothing_shows_beside_a_popup_that_moves_meanwhile() {
    assert_nothing_left(Some(Holds::Terminal), Over::Moving);
}

#[test]
fn nothing_is_left_of_a_private_popup() {
    assert_nothing_left(Some(Holds::Recorded), Over::PrivatePopup);
    assert_nothing_left(None, Over::PrivatePopup);
}

#[test]
fn nothing_is_left_of_a_layer_without_an_area() {
    assert_nothing_left(None, Over::Raw);
}

/// A widget that paints past what it told: the rest is untold.
#[test]
fn nothing_is_left_of_what_is_painted_outside_the_told_rectangle() {
    for pixels_per_point in SCALES {
        let run = |is_painted: bool, blank| {
            let mut h = Harness::builder()
                .with_size(vec2(400.0, 300.0))
                .with_pixels_per_point(pixels_per_point)
                .build_ui(move |ui| {
                    ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::GREEN);
                    tell(ui, ui.max_rect(), Holds::Plain, |_| None);
                    let layer = LayerId::new(Order::Middle, Id::unique("raw"));
                    if is_painted {
                        paint_secret(&ui.ctx().layer_painter(layer), popup(), ONE);
                    }
                });
            h.run();
            shot(&mut h)
                .picture_without(blank, What::Window, 1.0, PIXELS_MAX)
                .expect("a window")
        };
        let blanked = run(true, Blank::default());
        let without = run(false, Blank::NOTHING);
        let pairs = blanked.image.pixels().iter().zip(without.image.pixels());
        let left = pairs.filter(|(a, b)| **a != BLANK && a != b).count();
        assert_eq!(left, 0, "at {pixels_per_point}");
        assert!(blanked.image.pixels().contains(&Color32::GREEN));
    }
}

#[test]
fn nothing_is_left_in_a_scaled_layer() {
    assert_nothing_left(Some(Holds::Terminal), Over::Zoomed);
    assert_nothing_left(None, Over::Zoomed);
}

#[test]
fn nothing_is_left_on_a_smaller_picture_or_a_part() {
    let blank = Blank::default();
    let [one, other] = both(Some(Holds::Terminal), Over::Nothing, 1.25, blank, 0.37);
    assert_eq!(one.image.pixels(), other.image.pixels());
    // cut right along the edge of the private widget
    let parts = [ONE, OTHER].map(|secret| {
        let state = App {
            secret,
            ..App::new(Some(Holds::Terminal), Over::Nothing)
        };
        let mut h = app(state, 1.25);
        let shot = shot(&mut h);
        let place = std::cell::Cell::new(None);
        let _ = h.ctx.run_ui(egui::RawInput::default(), |ui| {
            place.set(Some(ve_picture::Place::of(ui, plain(), ui.unique_id())));
        });
        let place = place.get().expect("drawn");
        shot.picture_without(blank, What::Place(&place), 1.0, PIXELS_MAX)
            .expect("the tile")
    });
    assert_eq!(parts[0].image.pixels(), parts[1].image.pixels());
    assert!(parts[0].image.pixels().contains(&Color32::GREEN));
}

#[test]
fn by_default_recorded_data_is_shown_and_a_terminal_is_not() {
    let blank = Blank::default();
    let at = private().center() + vec2(80.0, 10.0);
    let recorded = App::new(Some(Holds::Recorded), Over::Nothing);
    let recorded = picture_of(recorded, 1.0, blank, 1.0);
    assert_eq!(pixel(&recorded, at), ONE.1);
    assert!(names(&recorded).contains(&ONE.0));
    let terminal = App::new(Some(Holds::Terminal), Over::Nothing);
    let terminal = picture_of(terminal, 1.0, blank, 1.0);
    assert_eq!(pixel(&terminal, at), BLANK);
    let why: Vec<Why> = terminal.blanked.iter().map(|b| b.why).collect();
    assert_eq!(why, [Why::Holds(Holds::Terminal)]);
}

#[test]
fn a_widget_that_told_nothing_counts_as_a_terminal() {
    let at = private().center() + vec2(80.0, 10.0);
    let untold = |blank| picture_of(App::new(None, Over::Nothing), 1.0, blank, 1.0);
    let blanked = untold(Blank::default());
    assert_eq!(pixel(&blanked, at), BLANK);
    assert!(blanked.untold);
    let shown = untold(
        Blank::default()
            .without(Holds::Terminal)
            .with(Holds::Recorded),
    );
    assert_eq!(pixel(&shown, at), ONE.1);
    assert!(!shown.untold);
}

/// Exactly the private part is covered: a pixel at its edge more, and no other.
#[test]
fn the_rest_of_the_window_is_as_it_was() {
    let yellow = Over::Popup(Color32::YELLOW);
    let state = || App::new(Some(Holds::Terminal), yellow);
    let picture = picture_of(state(), 1.0, Blank::default(), 1.0);
    let whole = picture_of(state(), 1.0, Blank::NOTHING, 1.0);
    for at in [
        pos2(12.0, 12.0),
        pos2(147.0, 20.0),
        pos2(120.0, 100.0),
        // the popup, over the private widget
        pos2(200.0, 100.0),
        pos2(237.0, 100.0),
        pos2(200.0, 63.0),
    ] {
        assert_eq!(pixel(&picture, at), pixel(&whole, at), "{at:?}");
        assert_ne!(pixel(&picture, at), BLANK, "{at:?}");
    }
    // the popup's round corner, and the widget around it
    for at in [pos2(239.0, 61.0), pos2(245.0, 100.0), pos2(379.0, 199.0)] {
        assert_eq!(pixel(&picture, at), BLANK, "{at:?}");
    }
    assert!(names(&picture).contains(&"Public"));
}

/// Two rectangles told on red ground; the picture at `at` with recorded data and terminals blanked.
fn told_twice(
    first: (Rect, Holds),
    second: (Rect, Holds),
    is_inside: bool,
) -> impl Fn(f32, f32) -> Color32 {
    let mut h = Harness::builder()
        .with_size(vec2(200.0, 100.0))
        .build_ui(move |ui| {
            ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::RED);
            let told = |ui: &Ui, (rect, holds)| tell(ui, rect, holds, |_| None);
            ui.scope(|ui| {
                told(ui, first);
                if is_inside {
                    ui.scope(|ui| told(ui, second));
                }
            });
            if !is_inside {
                ui.scope(|ui| told(ui, second));
            }
        });
    h.run();
    let picture = shot(&mut h)
        .picture_without(
            Blank::default().with(Holds::Recorded),
            What::Window,
            1.0,
            PIXELS_MAX,
        )
        .expect("a window");
    move |x, y| pixel(&picture, pos2(x, y))
}

#[test]
fn a_part_speaks_for_itself_inside_its_widget_only() {
    let rect = |x, y, w, h| Rect::from_min_size(pos2(x, y), vec2(w, h));
    let (outer, inner) = (rect(0.0, 0.0, 200.0, 100.0), rect(50.0, 20.0, 60.0, 40.0));
    let at = told_twice((outer, Holds::Recorded), (inner, Holds::Plain), true);
    assert_eq!((at(80.0, 40.0), at(20.0, 40.0)), (Color32::RED, BLANK));
    let at = told_twice((outer, Holds::Plain), (inner, Holds::Recorded), true);
    assert_eq!((at(80.0, 40.0), at(20.0, 40.0)), (BLANK, Color32::RED));
    let at = told_twice((outer, Holds::Recorded), (inner, Holds::Plain), false);
    assert_eq!(at(80.0, 40.0), BLANK, "a stranger over it");
    let at = told_twice((inner, Holds::Plain), (outer, Holds::Recorded), true);
    assert_eq!(
        at(80.0, 40.0),
        BLANK,
        "a part that is wider than its widget"
    );
    let at = told_twice((outer, Holds::Plain), (outer, Holds::Terminal), true);
    assert_eq!(at(80.0, 40.0), BLANK, "the same rectangle");
}

/// Past the limit a private widget could be among those that were not kept.
#[test]
fn too_many_told_rectangles_blank_everything() {
    let count = |count: usize| {
        let mut h = Harness::builder()
            .with_size(vec2(100.0, 100.0))
            .build_ui(move |ui| {
                for _ in 0..count {
                    tell(ui, ui.max_rect(), Holds::Plain, |_| None);
                }
            });
        h.run();
        let picture = shot(&mut h)
            .picture_without(Blank::default(), What::Window, 1.0, PIXELS_MAX)
            .expect("a window");
        picture.image.pixels().iter().all(|p| *p == BLANK)
    };
    assert!(!count(SPOTS_MAX));
    assert!(count(SPOTS_MAX + 1));
}

/// A rectangle that is no number may be anywhere.
#[test]
fn a_broken_rectangle_blanks_what_it_may_cover() {
    let nan = Rect::from_min_max(pos2(f32::NAN, 0.0), pos2(10.0, 10.0));
    let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
    let at = told_twice((whole, Holds::Plain), (nan, Holds::Plain), true);
    assert_eq!(at(150.0, 50.0), BLANK);
}

/// A password in a scaled layer is blanked where it is on the screen.
#[test]
fn a_password_in_a_scaled_layer_is_blanked() {
    let run = |password: &'static str| {
        let mut h = Harness::builder()
            .with_size(vec2(300.0, 200.0))
            .build_ui(move |ui| {
                let layer = LayerId::new(Order::Background, Id::unique("zoomed"));
                ui.ctx().set_sublayer(ui.layer_id(), layer);
                let to_global = TSTransform::new(vec2(90.0, 80.0), 1.5);
                ui.ctx().set_transform_layer(layer, to_global);
                ui.scope_builder(egui::UiBuilder::new().layer_id(layer), |ui| {
                    ui.set_clip_rect(Rect::EVERYTHING);
                    let mut password = password.to_owned();
                    ui.add(egui::TextEdit::singleline(&mut password).password(true))
                        .accessible_name("Password");
                });
            });
        h.run();
        shot(&mut h)
            .picture(What::Window, 1.0, PIXELS_MAX)
            .expect("a window")
    };
    // the length of a password shows
    assert_eq!(run("a").image.pixels(), run("abcdefgh").image.pixels());
}

#[test]
fn a_mark_is_shown_on_what_is_plain_and_uncovers_nothing() {
    let line = [pos2(30.0, 100.0), pos2(300.0, 60.0), pos2(300.0, 180.0)];
    let outline = Outline::new(ViewportId::ROOT, Tool::Lasso, &line).expect("a lasso");
    let pictures = [ONE, OTHER].map(|secret| {
        let state = App {
            secret,
            ..App::new(None, Over::Nothing)
        };
        let outline = outline.clone();
        let mut h = Harness::builder()
            .with_size(vec2(400.0, 300.0))
            .build_ui_state(
                move |ui, app: &mut App| {
                    app.ui(ui);
                    Mark::new(Id::unique("mark"), &outline, "sw:1").show(ui.ctx(), |_, _| ());
                },
                state,
            );
        h.run_steps(3);
        shot(&mut h)
            .picture_without(Blank::default(), What::Window, 1.0, PIXELS_MAX)
            .expect("a window")
    });
    let [one, other] = &pictures;
    assert_eq!(
        one.image.pixels(),
        other.image.pixels(),
        "what is private shows"
    );
    let tile = Rect::from_min_max(pos2(12.0, 12.0), pos2(148.0, 278.0));
    let mut on_line = 0;
    for y in 12..278 {
        for x in 12..148 {
            let color = one.image[(x, y)];
            assert_ne!(color, BLANK, "{x} {y} of the plain tile {tile}");
            on_line += usize::from(color != Color32::GREEN);
        }
    }
    assert!(on_line > 100, "the line is on the tile: {on_line}");
}
