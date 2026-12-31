//! What the painter adds to an egui frame.

use egui::{Color32, Context, FontId, LayerId, Painter, RawInput, Rect, Shape, pos2, vec2};
use ve_ruler::comb::Tick;
use ve_ruler::labels::Label;
use ve_ruler::{Instant, Orientation};
use ve_ruler_ui::{CombAt, Frame, PixelGrid, TagLook, TickLook, labels, tag, ticks};

/// The shapes that `paint` adds.
fn shapes(paint: impl Fn(&Painter)) -> Vec<Shape> {
    let ctx = Context::default();
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        let painter = Painter::new(ui.ctx().clone(), LayerId::background(), Rect::EVERYTHING);
        paint(&painter);
    });
    // no renderer takes the font's texture
    output.textures_delta.clear();
    output
        .shapes
        .into_iter()
        .map(|s| s.shape)
        .filter(|s| !matches!(s, Shape::Noop))
        .collect()
}

fn frame(o: Orientation) -> Frame {
    let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 40.0));
    Frame {
        rect,
        o,
        k: 1.0,
        pixels: PixelGrid::POINTS,
    }
}

#[test]
fn ticks_stand_on_pixels_and_grow_from_their_base() {
    let look = TickLook {
        major: Color32::WHITE,
        minor: Color32::GRAY,
        width: 1.0,
    };
    let comb = [(5.2, 12.0, true), (9.0, 4.0, false)].map(|(along, len, major)| Tick {
        along,
        len,
        major,
        alpha: 1.0,
    });
    let of = |o, dir| shapes(|p| ticks(p, &frame(o), CombAt { base: 30.0, dir }, &look, comb));
    let ends = |shape: &Shape| match shape {
        Shape::LineSegment { points, stroke } => (points.map(|p| (p.x, p.y)), stroke.color),
        other => panic!("{other:?}"),
    };
    let across = of(Orientation::Horizontal, -1.0);
    assert_eq!(
        ends(&across[0]),
        ([(15.5, 50.0), (15.5, 38.0)], Color32::WHITE)
    );
    assert_eq!(
        ends(&across[1]),
        ([(19.5, 50.0), (19.5, 46.0)], Color32::GRAY)
    );
    let down = of(Orientation::Vertical, 1.0);
    assert_eq!(
        ends(&down[0]),
        ([(40.0, 25.5), (52.0, 25.5)], Color32::WHITE)
    );
}

#[test]
fn a_pan_moves_every_tick_by_the_same_pixels() {
    let place = |pan: f64, along: f64| {
        let pixels = PixelGrid {
            ppp: 1.5,
            anchor: pan,
        };
        let f = Frame {
            pixels,
            ..frame(Orientation::Horizontal)
        };
        f.sharp(along + pan, 0.0).x
    };
    for k in 0..40 {
        let pan = f64::from(k) * 0.13;
        let apart = place(pan, 71.3) - place(pan, 20.1);
        assert!(
            (apart - (place(0.0, 71.3) - place(0.0, 20.1))).abs() < 1e-3,
            "{pan}"
        );
    }
}

#[test]
fn a_label_that_faded_out_is_not_painted() {
    let label = |along, alpha| Label {
        at: Instant { sec: 0, sub: 0 },
        along,
        text: "12:03".to_owned(),
        bold: false,
        edge: false,
        alpha,
    };
    let row = [label(40.0, 1.0), label(90.0, 0.0)];
    let look = |_: &Label| (FontId::proportional(10.0), Color32::WHITE);
    let painted = shapes(|p| {
        let placed = labels(p, &frame(Orientation::Horizontal), (8.0, false), look, &row);
        assert_eq!(placed.len(), 1);
        assert!(
            (placed[0].1.center().x - 50.0).abs() < 1.0,
            "centred on its tick"
        );
    });
    assert_eq!(painted.len(), 1);
}

#[test]
fn a_tag_has_its_ground_under_both_texts() {
    let look = TagLook {
        ground: Color32::WHITE,
        ink: Color32::BLACK,
        dim: Color32::GRAY,
        font: FontId::proportional(10.0),
        beside_font: FontId::proportional(10.0),
        pad: 5.0,
    };
    let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(90.0, 30.0));
    let at = |is_stacked| {
        let all = shapes(|p| tag(p, rect, &look, ("12:03", Some("+2 s")), is_stacked));
        assert!(matches!(&all[0], Shape::Rect(r) if r.rect == rect));
        let texts = all[1..].iter().map(|s| match s {
            Shape::Text(t) => (t.pos.x, t.pos.y),
            other => panic!("{other:?}"),
        });
        texts.collect::<Vec<_>>()
    };
    let (row, stack) = (at(false), at(true));
    assert_eq!(row[0].0, 25.0);
    assert!(row[1].0 > row[0].0 && row[1].1 == row[0].1);
    assert!(stack[1].0 == stack[0].0 && stack[1].1 > stack[0].1);
}
