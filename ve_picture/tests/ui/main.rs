//! Headless tests: pictures of a small app read back from its own frame, and the lasso drawn over it.

mod blank;
mod context;

use egui::accesskit::Role;
use egui::{Color32, Event, Id, Key, Modifiers, PointerButton, Pos2, Rect, ViewportId, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_picture::{Outline, Picture, PictureError, Place, Shot, What, Why};

const BLANK: Color32 = Color32::from_rgb(110, 110, 118);
const PIXELS_MAX: usize = 4_000_000;

/// Two tiles side by side: a form with a password on the left, a red field with a long list on the right.
#[derive(Default)]
struct App {
    name: String,
    password: String,
    left: Option<Place>,
    right: Option<Place>,
    /// Whether a window floats over the left tile.
    is_over: bool,
}

impl App {
    fn ui(&mut self, ui: &mut egui::Ui) {
        let half = vec2(200.0, 300.0);
        let tile = |ui: &mut egui::Ui, x: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
            let rect = Rect::from_min_size(pos2(x, 0.0), half);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .id_salt(("tile", x.to_bits())),
            );
            add(&mut child);
            Place::of(ui, rect, child.unique_id())
        };
        let (name, password) = (&mut self.name, &mut self.password);
        self.left = Some(tile(ui, 0.0, &mut |ui| {
            let label = ui.label("User");
            ui.text_edit_singleline(name).labelled_by(label.id);
            ui.add(egui::TextEdit::singleline(password).password(true));
            let _ = ui.button("Sign in");
        }));
        self.right = Some(tile(ui, 200.0, &mut |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(200.0, 100.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 0.0, Color32::RED);
            egui::ScrollArea::vertical().show(ui, |ui| {
                for i in 0..60 {
                    ui.label(format!("row {i}"));
                }
            });
        }));
        if self.is_over {
            egui::Window::new("Over")
                .fixed_pos(pos2(20.0, 120.0))
                .show(ui.ctx(), |ui| ui.label("on top"));
        }
    }
}

fn app() -> Harness<'static, App> {
    app_of(App {
        name: "ada".into(),
        password: "hunter2".into(),
        ..App::default()
    })
}

fn app_of(state: App) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .build_ui_state(|ui, app: &mut App| app.ui(ui), state);
    h.run();
    h
}

fn shot<T>(h: &mut Harness<'_, T>) -> Shot {
    let ticket = ve_picture::take(&h.ctx, ViewportId::ROOT).expect("room for a picture");
    for _ in 0..10 {
        if let Some(answer) = ve_picture::answer(&h.ctx, ticket) {
            return answer.expect("a picture");
        }
        h.step();
    }
    panic!("no picture in ten frames");
}

fn names(picture: &Picture) -> Vec<&str> {
    let text = |p: &'_ ve_picture::Part| p.name.is_empty();
    picture
        .parts
        .iter()
        .map(|p| {
            if text(p) {
                p.value.as_str()
            } else {
                p.name.as_str()
            }
        })
        .filter(|t| !t.is_empty())
        .collect()
}

fn pixel(picture: &Picture, at: Pos2) -> Color32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a test's pixel"
    )]
    let (x, y) = (at.x as usize, at.y as usize);
    picture.image.pixels[y * picture.size()[0] + x]
}

#[test]
fn a_window_shows_its_pixels_and_its_widgets() {
    let mut h = app();
    let picture = shot(&mut h)
        .picture(What::Window, 1.0, PIXELS_MAX)
        .expect("a window");
    assert_eq!(picture.size(), [400, 300]);
    assert_eq!(pixel(&picture, pos2(300.0, 50.0)), Color32::RED);
    let button = h.get_by_label("Sign in").rect();
    let part = picture
        .parts
        .iter()
        .find(|p| p.name == "Sign in")
        .expect("the button");
    assert_eq!((part.role, part.rect), (Role::Button, button));
}

#[test]
fn the_widgets_are_told_from_the_top_down() {
    let mut h = app();
    let picture = shot(&mut h)
        .picture(What::Window, 1.0, PIXELS_MAX)
        .expect("a window");
    let tops: Vec<f32> = picture.parts.iter().map(|p| p.rect.top()).collect();
    assert!(tops.is_sorted(), "{tops:?}");
}

#[test]
fn a_password_is_neither_seen_nor_told() {
    let mut h = app();
    let picture = shot(&mut h)
        .picture(What::Window, 1.0, PIXELS_MAX)
        .expect("a window");
    let secret = picture
        .parts
        .iter()
        .find(|p| p.role == Role::PasswordInput)
        .expect("the field");
    assert_eq!(secret.value, "");
    assert_eq!(
        picture.blanked.iter().map(|b| b.why).collect::<Vec<_>>(),
        [Why::Secret]
    );
    assert!(picture.blanked[0].rect.contains_rect(secret.rect));
    for x in [
        secret.rect.left() + 1.0,
        secret.rect.left() + 20.0,
        secret.rect.right() - 1.0,
    ] {
        assert_eq!(pixel(&picture, pos2(x, secret.rect.center().y)), BLANK);
    }
}

#[test]
fn a_tile_has_its_own_widgets_only() {
    let mut h = app();
    let shot = shot(&mut h);
    let left = h.state().left.expect("drawn");
    let picture = shot
        .picture(What::Place(&left), 1.0, PIXELS_MAX)
        .expect("the tile");
    assert_eq!(picture.size(), [200, 300]);
    let names = names(&picture);
    assert!(names.contains(&"Sign in"), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("row")), "{names:?}");
}

#[test]
fn a_widget_scrolled_out_of_sight_is_not_on_the_picture() {
    let mut h = app();
    let shot = shot(&mut h);
    let picture = shot
        .picture(What::Window, 1.0, PIXELS_MAX)
        .expect("a window");
    let names = names(&picture);
    assert!(names.contains(&"row 0"), "{names:?}");
    assert!(!names.contains(&"row 59"), "{names:?}");
}

#[test]
fn what_floats_over_a_tile_is_blanked_in_its_picture() {
    let mut h = app_of(App {
        is_over: true,
        ..App::default()
    });
    let shot = shot(&mut h);
    let left = h.state().left.expect("drawn");
    let picture = shot
        .picture(What::Place(&left), 1.0, PIXELS_MAX)
        .expect("the tile");
    let over = picture
        .blanked
        .iter()
        .find(|b| b.why == Why::Over)
        .expect("blanked");
    assert_eq!(pixel(&picture, over.rect.center()), BLANK);
    assert!(!names(&picture).contains(&"on top"));
    let window = shot
        .picture(What::Window, 1.0, PIXELS_MAX)
        .expect("a window");
    assert!(
        names(&window).contains(&"on top"),
        "it is part of the window"
    );
}

#[test]
fn a_picture_keeps_to_its_scale_and_its_limits() {
    let mut h = app();
    let shot = shot(&mut h);
    let half = shot
        .picture(What::Window, 0.5, PIXELS_MAX)
        .expect("a window");
    assert_eq!(half.size(), [200, 150]);
    assert_eq!(pixel(&half, pos2(150.0, 25.0)), Color32::RED);
    let small = shot.picture(What::Window, 1.0, 3_000).expect("a window");
    let [w, h] = small.size();
    assert!(w * h <= 3_000 && w > 50, "{w} x {h}");
    let (fitted, png) = half.clone().png(2_000).expect("fits");
    assert!(png.len() <= 2_000 && fitted.size()[0] < 200);
    assert!(png.starts_with(b"\x89PNG"));
    let part = |p: &Picture| p.parts.iter().find(|p| p.name == "Sign in").map(|p| p.rect);
    let (was, is) = (part(&half).expect("there"), part(&fitted).expect("there"));
    assert!((is.width() / was.width() - fitted.scale / half.scale).abs() < 0.05);
    assert_eq!(half.png(10).map(|_| ()), Err(PictureError::TooBig));
}

#[test]
fn a_window_that_draws_nothing_is_late() {
    let mut h = app();
    let hidden = ViewportId(Id::new("hidden"));
    let ticket = ve_picture::take(&h.ctx, hidden).expect("room");
    let late = (0..60).find_map(|_| {
        h.step();
        h.step();
        ve_picture::answer(&h.ctx, ticket)
    });
    assert_eq!(late.map(|a| a.map(|_| ())), Some(Err(PictureError::Late)));
}

#[test]
fn only_so_many_pictures_at_once() {
    let h = app();
    for _ in 0..ve_picture::ASKED_MAX {
        ve_picture::take(&h.ctx, ViewportId::ROOT).expect("room");
    }
    assert_eq!(
        ve_picture::take(&h.ctx, ViewportId::ROOT),
        Err(PictureError::Busy)
    );
}

/// Without a screen reader the accessibility tree is off: a picture turns it on and off again.
#[test]
fn the_accessibility_tree_is_on_for_the_picture_only() {
    let ctx = egui::Context::default();
    let pass = |events: Vec<Event>| {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 50.0))),
            events,
            ..Default::default()
        };
        let mut is_read = false;
        let mut output = ctx.run_ui(input, |ui| {
            let _ = ui.button("Go");
            is_read = ctx.accesskit_node_builder(ui.unique_id(), |_| ()).is_some();
        });
        output.textures_delta.clear();
        (is_read, output)
    };
    pass(vec![]);
    let ticket = ve_picture::take(&ctx, ViewportId::ROOT).expect("room");
    assert!(!pass(vec![]).0);
    let (is_read, output) = pass(vec![]);
    assert!(is_read);
    let commands = &output.viewport_output[&ViewportId::ROOT].commands;
    let [egui::ViewportCommand::Screenshot(user_data)] = commands.as_slice() else {
        panic!("one picture is asked for: {commands:?}");
    };
    let image = egui::ColorImage::filled([100, 50], Color32::RED);
    pass(vec![Event::Screenshot {
        viewport_id: ViewportId::ROOT,
        user_data: user_data.clone(),
        image: image.into(),
    }]);
    let shot = ve_picture::answer(&ctx, ticket)
        .expect("arrived")
        .expect("a picture");
    assert!(shot.parts().iter().any(|p| p.name == "Go"));
    assert!(!pass(vec![]).0, "off again");
}

fn drag<T>(h: &mut Harness<'_, T>, line: &[Pos2]) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(Event::PointerMoved(line[0]));
    h.step();
    h.event(button(line[0], true));
    h.step();
    for at in line {
        h.event(Event::PointerMoved(*at));
        h.step();
    }
    let last = line[line.len() - 1];
    h.event(button(last, false));
    h.step();
}

#[test]
fn a_lasso_gives_what_is_inside_it() {
    let mut h = app();
    ve_picture::arm_lasso(&h.ctx, "Draw around what you mean");
    h.run();
    assert!(ve_picture::lasso_armed(&h.ctx));
    let red = [
        pos2(230.0, 20.0),
        pos2(330.0, 20.0),
        pos2(330.0, 80.0),
        pos2(230.0, 80.0),
    ];
    drag(&mut h, &red);
    assert!(!ve_picture::lasso_armed(&h.ctx));
    let outline = ve_picture::lasso_drawn(&h.ctx).expect("a lasso");
    assert_eq!(ve_picture::lasso_drawn(&h.ctx), None, "given once");
    let picture = shot(&mut h)
        .picture(What::Lasso(&outline), 1.0, PIXELS_MAX)
        .expect("its area");
    let middle = pos2(50.0, 38.0);
    assert_eq!(pixel(&picture, middle), Color32::RED);
    assert_eq!(
        pixel(&picture, pos2(0.0, 0.0)),
        BLANK,
        "the corner is outside"
    );
    let red_or_blank = |c: &Color32| *c == Color32::RED || *c == BLANK;
    assert!(
        picture.image.pixels.iter().all(red_or_blank),
        "the drawn line is not on it"
    );
    assert!(!names(&picture).contains(&"Sign in"));
}

#[test]
fn a_lasso_over_a_button_does_not_press_it_and_names_it() {
    let mut h = app();
    let button = h.get_by_label("Sign in").rect();
    ve_picture::arm_lasso(&h.ctx, "Draw");
    h.run();
    drag(
        &mut h,
        &[button.left_center(), button.center(), button.right_center()],
    );
    let outline = ve_picture::lasso_drawn(&h.ctx).expect("a line is a lasso too");
    let picture = shot(&mut h)
        .picture(What::Lasso(&outline), 1.0, PIXELS_MAX)
        .expect("its area");
    assert!(
        names(&picture).contains(&"Sign in"),
        "{:?}",
        names(&picture)
    );
}

#[test]
fn escape_and_a_click_give_the_lasso_up() {
    let mut h = app();
    ve_picture::arm_lasso(&h.ctx, "Draw");
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert!(!ve_picture::lasso_armed(&h.ctx));
    ve_picture::arm_lasso(&h.ctx, "Draw");
    h.run();
    drag(&mut h, &[pos2(100.0, 100.0)]);
    assert!(!ve_picture::lasso_armed(&h.ctx));
    assert_eq!(ve_picture::lasso_drawn(&h.ctx), None);
}

#[test]
fn a_mark_shows_the_lasso_with_its_name() {
    let line: Vec<Pos2> = (0..=40_u8)
        .map(|i| f32::from(i) / 40.0 * std::f32::consts::TAU)
        .map(|a| pos2(200.0 + 80.0 * a.cos(), 150.0 + 50.0 * a.sin()))
        .collect();
    let outline = Outline::new(ViewportId::ROOT, &line).expect("a lasso");
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .build_ui_state(
            move |ui, clicked: &mut bool| {
                let mark = ve_picture::Mark::new(Id::new("m"), &outline, "sw:31");
                let shown = mark.show(ui.ctx(), |_, _| ()).expect("its window");
                *clicked |= shown.response.clicked();
            },
            false,
        );
    h.run();
    h.get_by_label("sw:31").click();
    h.run();
    assert!(*h.state());
    h.snapshot("mark");
}

#[test]
fn an_outline_knows_what_it_goes_around() {
    let square = [
        pos2(0.0, 0.0),
        pos2(100.0, 0.0),
        pos2(100.0, 100.0),
        pos2(0.0, 100.0),
    ];
    let outline = Outline::new(ViewportId::ROOT, &square).expect("a lasso");
    assert!(outline.contains(pos2(50.0, 50.0)));
    assert!(!outline.contains(pos2(150.0, 50.0)));
    let rect = |x, y| Rect::from_min_size(pos2(x, y), vec2(10.0, 10.0));
    assert!(outline.touches(rect(40.0, 40.0)), "inside");
    assert!(outline.touches(rect(95.0, 50.0)), "on the line");
    assert!(!outline.touches(rect(150.0, 50.0)), "outside");
    let long: Vec<Pos2> = (0..5_000_u16)
        .map(|i| pos2(f32::from(i) * 4.0, 0.0))
        .collect();
    let long = Outline::new(ViewportId::ROOT, &long).expect("a lasso");
    assert!(long.points().len() <= ve_picture::POINTS_MAX);
    assert!(Outline::new(ViewportId::ROOT, &square[..1]).is_none());
}
