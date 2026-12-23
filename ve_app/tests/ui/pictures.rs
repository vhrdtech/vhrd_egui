//! A picture of one tile (FRM-27): the shell knows where each open widget is on the screen, and that a tab behind
//! another one is not.

use egui::ViewportId;
use egui_kittest::kittest::Queryable;
use ve_picture::{Place, What, Why};

/// The first widget floats over the second one: its picture has it alone, the other's has it blanked.
#[test]
fn a_tile_and_a_window_over_it_have_a_picture_each() {
    let mut h = crate::harness(crate::options());
    crate::pick(&mut h, &["Pop out as a window"]);
    h.run();
    let ticket = ve_picture::take(&h.ctx, ViewportId::ROOT).expect("room");
    let shot = (0..10)
        .find_map(|_| {
            h.step();
            ve_picture::answer(&h.ctx, ticket)
        })
        .expect("in time")
        .expect("a picture");
    let places: Vec<Place> = h.state().frames().filter_map(|f| f.place(&h.ctx)).collect();
    let [floating, tile] = places.as_slice() else {
        panic!("both are shown: {places:?}");
    };
    let picture = |place| {
        shot.picture(What::Place(place), 1.0, usize::MAX)
            .expect("shown")
    };
    let (floating, tile) = (picture(floating), picture(tile));
    let edits = |p: &ve_picture::Picture| p.parts.iter().any(|p| p.value.contains("edits since"));
    assert!(edits(&floating) && !edits(&tile), "the window's own text");
    assert!(floating.blanked.is_empty(), "{:?}", floating.blanked);
    let middle = tile.at(places[1].rect).expect("shown").shrink(1.0);
    let covers = tile.blanked.iter().any(|b| b.rect.contains_rect(middle));
    assert!(covers, "the window lies over all of it: {:?}", tile.blanked);
    assert!(tile.blanked.iter().all(|b| b.why == Why::Over));
}

#[test]
fn a_tab_behind_another_one_has_no_place() {
    let h = super::beside::tabbed();
    let shown: Vec<bool> = h
        .state()
        .frames()
        .map(|f| f.place(&h.ctx).is_some())
        .collect();
    assert_eq!(shown, [true, false]);
    let place = h.state().frames().find_map(|f| f.place(&h.ctx));
    let body = h.get_by_label("first body").rect();
    assert!(place.expect("shown").rect.contains_rect(body));
}
