//! Whose what floats is: a card or a menu drawn while a tile draws itself is the tile's.

use egui::{Area, Context, Id, LayerId, Order, Pos2, ViewportId, pos2, vec2};
use egui_kittest::Harness;
use ve_picture::{FloatsOf, take};

use crate::shot;

const LEFT: &str = "left";
const RIGHT: &str = "right";

fn root(name: &str) -> Id {
    Id::unique(("tile", name))
}

fn layer(name: &str) -> LayerId {
    LayerId::new(Order::Foreground, Id::unique(name))
}

/// A card named `name` that floats at `at`.
fn card(ctx: &Context, name: &str, at: Pos2) {
    Area::new(Id::unique(name))
        .order(Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| ui.label(name.to_owned()));
}

/// Draws `add` as the tile `name`.
fn tile(ctx: &Context, name: &str, add: impl FnOnce()) {
    let floats = FloatsOf::begin(ctx);
    add();
    floats.end(ctx, root(name));
}

/// The owner of the layer of each of `names` in a picture of what `draw` draws; the outer `None` for what does not float.
fn owners<const N: usize>(
    draw: impl FnMut(&Context) + 'static,
    names: [&str; N],
) -> [Option<Option<Id>>; N] {
    let mut draw = draw;
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .build_ui(move |ui| draw(ui.ctx()));
    h.run();
    let shot = shot(&mut h);
    let floats = shot.floats();
    names.map(|name| {
        let float = floats.iter().find(|float| float.layer == layer(name))?;
        assert!(float.rect.is_positive());
        Some(float.owner)
    })
}

#[test]
fn what_floats_is_of_the_tile_that_drew_it() {
    let draw = |ctx: &Context| {
        tile(ctx, LEFT, || card(ctx, "a card", pos2(10.0, 10.0)));
        tile(ctx, RIGHT, || card(ctx, "a menu", pos2(210.0, 10.0)));
        card(ctx, "a notice", pos2(10.0, 210.0));
    };
    let owners = owners(draw, ["a card", "a menu", "a notice", "nothing"]);
    assert_eq!(
        owners,
        [
            Some(Some(root(LEFT))),
            Some(Some(root(RIGHT))),
            Some(None),
            None
        ]
    );
}

#[test]
fn a_layer_two_draw_on_is_nobodys() {
    let more = |ctx: &Context| {
        let builder = egui::UiBuilder::new().layer_id(layer("a card"));
        egui::Ui::new(ctx.clone(), Id::unique("more"), builder).label("more");
    };
    let draw = move |ctx: &Context| {
        tile(ctx, LEFT, || card(ctx, "a card", pos2(10.0, 10.0)));
        tile(ctx, RIGHT, || more(ctx));
    };
    assert_eq!(owners(draw, ["a card"]), [Some(None)]);
    let draw = move |ctx: &Context| {
        tile(ctx, LEFT, || card(ctx, "a card", pos2(10.0, 10.0)));
        more(ctx);
    };
    assert_eq!(
        owners(draw, ["a card"]),
        [Some(None)],
        "nor when the app adds to it"
    );
}

#[test]
fn what_a_tile_in_a_tile_floats_is_of_the_outer_one() {
    let draw = |ctx: &Context| {
        tile(ctx, LEFT, || {
            tile(ctx, RIGHT, || card(ctx, "a card", pos2(10.0, 10.0)));
        });
    };
    assert_eq!(owners(draw, ["a card"]), [Some(Some(root(LEFT)))]);
}

#[test]
fn a_card_that_just_went_keeps_its_owner() {
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .build_ui_state(
            |ui, is_shown: &mut bool| {
                let ctx = ui.ctx().clone();
                tile(&ctx, LEFT, || {
                    if *is_shown {
                        card(&ctx, "a card", pos2(10.0, 10.0));
                    }
                });
            },
            true,
        );
    h.run();
    *h.state_mut() = false;
    // the card is not drawn in the pass the picture is of, but still counts as there
    let ticket = take(&h.ctx, ViewportId::ROOT).expect("room for a picture");
    let shot = loop {
        h.step();
        if let Some(answer) = ve_picture::answer(&h.ctx, ticket) {
            break answer.expect("a picture");
        }
    };
    let float = shot
        .floats()
        .into_iter()
        .find(|float| float.layer == layer("a card"));
    assert_eq!(float.map(|float| float.owner), Some(Some(root(LEFT))));
}
