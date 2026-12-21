//! The owner bands (CHR-64): a band in the owner's colour along the top of each tab while views of more than one
//! owner are open, none with one owner; read back from the rendered pixels and the tab's tooltip.

use egui::Color32;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::prelude::Owner;
use ve_theme::Tokens;

use crate::hover;
use crate::views::{Board, Host, harness_with, options};

/// Alpha, Beta and Gamma open, owned as `owners` says (key and name the same).
fn harness(owners: [&str; 3]) -> Harness<'static, Host> {
    let mut board = Board::default();
    for (view, owner) in ["alpha", "beta", "gamma"].into_iter().zip(owners) {
        board.owners.insert(view, Owner::new(owner, owner));
    }
    let mut h = harness_with(options(), board, None);
    h.run();
    h
}

/// The colour drawn at the top edge of the tab titled `title`, inside the band.
fn band_pixel(h: &mut Harness<'_, Host>, title: &str) -> Color32 {
    let rect = h.get_by_label(title).rect();
    let ppp = h.ctx.pixels_per_point();
    let image = h.render().expect("rendered through wgpu");
    let (x, y) = ((rect.left() + 2.0) * ppp, (rect.top() + 1.0) * ppp);
    let [r, g, b, _] = image.get_pixel(x as u32, y as u32).0;
    Color32::from_rgb(r, g, b)
}

fn near(a: Color32, b: Color32) -> bool {
    let d = |x: u8, y: u8| x.abs_diff(y);
    d(a.r(), b.r()) <= 2 && d(a.g(), b.g()) <= 2 && d(a.b(), b.b()) <= 2
}

fn palette(h: &Harness<'_, Host>) -> ve_theme::Palette {
    Tokens::of(&h.ctx, h.ctx.theme()).colors
}

#[test]
fn one_owner_draws_no_band() {
    let mut h = harness(["p", "p", "p"]);
    let p = Owner::new("p", "p");
    assert_eq!(h.state().shell().owner_band(&h.ctx, &p), None);
    let palette = palette(&h);
    for title in ["Alpha", "Beta", "Gamma"] {
        let px = band_pixel(&mut h, title);
        assert!(!near(px, palette.owner(0)), "{title}: no band, got {px:?}");
    }
    hover(&mut h, "Alpha");
    assert!(h.query_by_label_contains("Belongs to").is_none());
}

#[test]
fn two_owners_band_their_tabs() {
    let mut h = harness(["p", "q", "p"]);
    let palette = palette(&h);
    let (p, q) = (Owner::new("p", "p"), Owner::new("q", "q"));
    let shell = h.state().shell();
    assert_eq!(shell.owner_band(&h.ctx, &p), Some(palette.owner(0)));
    assert_eq!(shell.owner_band(&h.ctx, &q), Some(palette.owner(1)));
    for (title, color) in [
        ("Alpha", palette.owner(0)),
        ("Beta", palette.owner(1)),
        ("Gamma", palette.owner(0)),
    ] {
        let px = band_pixel(&mut h, title);
        assert!(near(px, color), "{title}: want {color:?}, got {px:?}");
    }
    hover(&mut h, "Beta");
    h.get_by_label_contains("Belongs to q");
}

#[test]
fn the_band_follows_the_owner() {
    let mut h = harness(["p", "q", "p"]);
    let palette = palette(&h);
    h.state_mut()
        .board
        .owners
        .insert("gamma", Owner::new("q", "q"));
    h.run();
    let px = band_pixel(&mut h, "Gamma");
    assert!(near(px, palette.owner(1)), "Gamma now q's: got {px:?}");

    let red = Color32::from_rgb(200, 30, 30);
    h.state_mut()
        .board
        .owners
        .insert("beta", Owner::new("q", "q").color(red));
    h.run();
    let px = band_pixel(&mut h, "Beta");
    assert!(near(px, red), "the app's colour: got {px:?}");
}
