//! Pointer work on the property fields (THM-42, THM-43, THM-44): a click on a field's text puts the
//! cursor at that char with nothing selected, a click in its free space selects the whole value, a drag over
//! the text selects that range; the vec field's edge in its axis colour, drawn on top of the band; one hover
//! state for the whole path field.

use egui::epaint::{ClippedShape, ColorMode, RectShape, Shape, TextShape};
use egui::text::CCursor;
use egui::{Color32, Event, Key, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::props::*;

use super::harness;

// ---------------------------------------------------------------------------------------------------------
// Helpers

fn walk<'s>(shape: &'s Shape, out: &mut Vec<&'s Shape>) {
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
        s => out.push(s),
    }
}

/// Every shape of the last frame, in paint order.
fn shapes<S>(h: &Harness<'_, S>) -> Vec<Shape> {
    let mut out = Vec::new();
    for ClippedShape { shape, .. } in &h.output().shapes {
        walk(shape, &mut out);
    }
    out.into_iter().cloned().collect()
}

/// The painted text `text`, the last one in paint order.
fn text_shape<S>(h: &Harness<'_, S>, text: &str) -> TextShape {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Text(t) if t.galley.text() == text => Some(t),
            _ => None,
        })
        .next_back()
        .unwrap_or_else(|| panic!("no text {text:?} painted"))
}

/// A point just right of the boundary before char `n` of the painted `text`: a click there puts the cursor at
/// `n`.
fn at_char<S>(h: &Harness<'_, S>, text: &str, n: usize) -> Pos2 {
    let t = text_shape(h, text);
    let r = t.galley.pos_from_cursor(CCursor::new(n));
    t.pos + vec2(r.min.x + 1.0, r.center().y)
}

/// The focused text box's selection as char indices `(primary, secondary)`.
fn selection<S>(h: &Harness<'_, S>) -> (usize, usize) {
    let id = h.ctx.memory(|m| m.focused()).expect("a text box has focus");
    let state = egui::TextEdit::load_state(&h.ctx, id).expect("the focused widget is a text box");
    let r = state.cursor.char_range().expect("a cursor");
    (r.primary.index.into(), r.secondary.index.into())
}

fn press<S>(h: &mut Harness<'_, S>, pos: Pos2) {
    h.hover_at(pos);
    h.run();
    h.drag_at(pos);
    h.run();
}

fn release<S>(h: &mut Harness<'_, S>, pos: Pos2) {
    h.drop_at(pos);
    h.run();
    h.run();
}

fn click<S>(h: &mut Harness<'_, S>, pos: Pos2) {
    press(h, pos);
    release(h, pos);
}

/// A press at `from`, a move to `to` over a few frames, a release there.
fn drag<S>(h: &mut Harness<'_, S>, from: Pos2, to: Pos2) {
    press(h, from);
    for k in 1..=4 {
        h.hover_at(from + (to - from) * (k as f32 / 4.0));
        h.run();
    }
    release(h, to);
}

// ---------------------------------------------------------------------------------------------------------
// Click to place the cursor

fn scalar(width: f32) -> Harness<'static, f64> {
    harness(12.5_f64, move |ui, v| {
        ui.name_inputs("Length", |ui| {
            ui.add(ScalarField::new(v).unit("mm").width(width))
        });
    })
}

/// A click on the number puts the cursor at the char clicked, nothing selected
#[test]
fn scalar_click_on_text_places_the_cursor() {
    let mut h = scalar(200.0);
    let at = at_char(&h, "12.50", 2);
    click(&mut h, at);
    assert_eq!(selection(&h), (2, 2));
}

/// A click in the free space after the number selects it all, so typing replaces it
#[test]
fn scalar_click_in_free_space_selects_all() {
    let mut h = scalar(200.0);
    let field = h.get_by_role(egui::accesskit::Role::Slider).rect();
    let text = text_shape(&h, "12.50");
    let free = Pos2::new(
        (text.pos.x + text.galley.size().x + field.right()) * 0.5 - 20.0,
        field.center().y,
    );
    click(&mut h, free);
    let (a, b) = selection(&h);
    assert_eq!((a.min(b), a.max(b)), (0, 5));
}

/// A drag over the text of a field being typed in selects that range
#[test]
fn scalar_drag_over_text_while_typing_selects_the_range() {
    let mut h = scalar(200.0);
    let at = at_char(&h, "12.50", 0);
    click(&mut h, at);
    let (from, to) = (at_char(&h, "12.50", 1), at_char(&h, "12.50", 4));
    drag(&mut h, from, to);
    let (a, b) = selection(&h);
    assert_eq!((a.min(b), a.max(b)), (1, 4));
    assert!(
        (*h.state() - 12.5).abs() < 1e-9,
        "a drag while typing selects, not scrubs"
    );
}

/// Each field of a vec field places the cursor at the char clicked
#[test]
fn vec_click_on_text_places_the_cursor() {
    let mut h = harness([1.0_f64, 22.25, 3.0], |ui, v| {
        let [x, y, z] = v;
        ui.add(VecField::new([x, y, z]));
    });
    let at = at_char(&h, "22.25", 3);
    click(&mut h, at);
    assert_eq!(selection(&h), (3, 3));
}

/// The stepper's centred value places the cursor at the char clicked; the space beside it selects all
#[test]
fn stepper_click_on_text_places_the_cursor() {
    let mut h = harness(45.0_f64, |ui, v| {
        ui.name_inputs("Length", |ui| {
            ui.add(ScalarField::new(v).stepper(1.0).decimals(1).width(200.0))
        });
    });
    let at = at_char(&h, "45.0", 1);
    click(&mut h, at);
    assert_eq!(selection(&h), (1, 1));
    h.key_press(Key::Escape);
    h.run();
    h.run();
    let text = text_shape(&h, "45.0");
    let beside = text.pos + vec2(text.galley.size().x + 30.0, text.galley.size().y * 0.5);
    click(&mut h, beside);
    let (a, b) = selection(&h);
    assert_eq!((a.min(b), a.max(b)), (0, 4));
}

/// The path field's edit box places the cursor where clicked and selects a dragged range
#[test]
fn path_edit_click_and_drag_on_text() {
    let mut h = harness("/home/ana/data".to_owned(), |ui, p| {
        let _ = PathField::new(p).width(300.0).show(ui);
    });
    // F2 on the focused field opens the edit box
    h.get_by_label("Path").focus();
    h.run();
    h.key_press(Key::F2);
    h.run();
    h.run();
    let at = at_char(&h, "/home/ana/data", 3);
    click(&mut h, at);
    assert_eq!(selection(&h), (3, 3));
    let (from, to) = (
        at_char(&h, "/home/ana/data", 1),
        at_char(&h, "/home/ana/data", 5),
    );
    drag(&mut h, from, to);
    let (a, b) = selection(&h);
    assert_eq!((a.min(b), a.max(b)), (1, 5));
}

/// A click on the last step, plain text, opens the edit box with the cursor at the char clicked; a click past
/// the steps opens it with the cursor at the end
#[test]
fn path_click_on_last_step_places_the_cursor() {
    let mut h = harness("/home/ana/data".to_owned(), |ui, p| {
        let _ = PathField::new(p).width(300.0).show(ui);
    });
    let at = at_char(&h, "data", 2);
    click(&mut h, at);
    assert_eq!(selection(&h), (12, 12), "between \"da\" and \"ta\"");
    h.key_press(Key::Escape);
    h.run();
    h.run();
    let field = h.get_by_label("Path").rect();
    click(&mut h, field.right_center() - vec2(10.0, 0.0));
    assert_eq!(selection(&h), (14, 14));
}

/// The tag field's input places the cursor where clicked
#[test]
fn tag_input_click_on_text_places_the_cursor() {
    let mut h = harness(Vec::<String>::new(), |ui, tags| {
        ui.add(TagField::new("tags", tags));
    });
    h.get_by_role(egui::accesskit::Role::TextInput).click();
    h.run();
    h.run();
    h.event(Event::Text("hello".to_owned()));
    h.run();
    let at = at_char(&h, "hello", 2);
    click(&mut h, at);
    assert_eq!(selection(&h), (2, 2));
}

/// The list's filter box places the cursor where clicked
#[test]
fn filter_click_on_text_places_the_cursor() {
    let mut h = harness("needle".to_owned(), |ui, text| {
        filter_field(ui, text, "filter");
    });
    let at = at_char(&h, "needle", 4);
    click(&mut h, at);
    click(&mut h, at);
    assert_eq!(selection(&h), (4, 4));
}

/// The text of a framed field stays where it is when the pointer comes and when the field takes the keyboard
#[test]
fn hover_and_focus_do_not_move_the_text() {
    let mut h = harness("needle".to_owned(), |ui, text| {
        filter_field(ui, text, "filter");
        let _ = TextField::new("rig a").label("Name").show(ui);
    });
    let at = |h: &Harness<'_, String>| [text_shape(h, "needle").pos, text_shape(h, "rig a").pos];
    let rest = at(&h);
    for text in ["needle", "rig a"] {
        let point = at_char(&h, text, 2);
        h.hover_at(point);
        h.run();
        assert_eq!(at(&h), rest, "the pointer over {text:?}");
        click(&mut h, point);
        assert_eq!(at(&h), rest, "the keyboard in {text:?}");
    }
}

// ---------------------------------------------------------------------------------------------------------
// The vec field's edge and band

/// The axis band of the field at `x`, and the edge drawn over the field, in paint order.
fn band_and_edge(
    shapes: &[Shape],
    band_color: Color32,
    field: Rect,
) -> (Rect, usize, Shape, usize) {
    let (bi, band) = shapes
        .iter()
        .enumerate()
        .find_map(|(i, s)| match s {
            Shape::Rect(RectShape { rect, fill, .. })
                if *fill == band_color && field.contains_rect(*rect) =>
            {
                Some((i, *rect))
            }
            _ => None,
        })
        .expect("the axis band is painted");
    let (ei, edge) = shapes
        .iter()
        .enumerate()
        .filter(|(_, s)| match s {
            Shape::Rect(r) => r.stroke.width > 0.0 && field.expand(1.0).contains_rect(r.rect),
            Shape::Path(p) => {
                p.stroke.width > 0.0
                    && !p.closed
                    && p.points.iter().all(|q| field.expand(1.0).contains(*q))
                    && p.points.len() > 4
            }
            _ => false,
        })
        .map(|(i, s)| (i, s.clone()))
        .next_back()
        .expect("the field's edge is painted");
    (band, bi, edge, ei)
}

fn edge_color(s: &Shape) -> Color32 {
    match s {
        Shape::Rect(r) => r.stroke.color,
        Shape::Path(p) => match p.stroke.color {
            ColorMode::Solid(c) => c,
            ColorMode::UV(_) => Color32::PLACEHOLDER,
        },
        _ => Color32::PLACEHOLDER,
    }
}

fn edge_left(s: &Shape) -> f32 {
    match s {
        Shape::Rect(r) => r.rect.left(),
        Shape::Path(p) => p.points.iter().map(|q| q.x).fold(f32::INFINITY, f32::min),
        _ => f32::NAN,
    }
}

/// Hovered and focused, the vec field's edge is drawn over the band's part and its left end meets the band;
/// focused, it takes the axis colour
#[test]
fn vec_edge_meets_the_band_in_the_axis_colour() {
    let mut h = harness([1.0_f64, 2.0, 3.0], |ui, v| {
        let [x, y, z] = v;
        ui.add(VecField::new([x, y, z]));
    });
    let t = ve_theme::Tokens::of(&h.ctx, egui::Theme::Dark);
    let colors = axis_colors(&t);
    let text = text_shape(&h, "2.00");
    let field = h
        .get_all_by_role(egui::accesskit::Role::Slider)
        .map(|n| n.rect())
        .find(|r| r.contains(text.pos))
        .expect("the Y field");

    // hovered
    h.hover_at(field.right_center() - vec2(4.0, 0.0));
    h.run();
    let s = shapes(&h);
    let (band, bi, edge, ei) = band_and_edge(&s, colors[1], field);
    assert!(ei > bi, "the edge is drawn over the band's part");
    assert!(
        (edge_left(&edge) - band.right()).abs() <= 0.5,
        "hover edge starts at {} and the band ends at {}",
        edge_left(&edge),
        band.right()
    );
    assert_eq!(edge_color(&edge), t.colors.line_strong);

    // focused: typing in it
    click(&mut h, field.right_center() - vec2(4.0, 0.0));
    let s = shapes(&h);
    let (band, bi, edge, ei) = band_and_edge(&s, colors[1], field);
    assert!(ei > bi, "the focus edge is drawn over the band's part");
    assert!((edge_left(&edge) - band.right()).abs() <= 0.5);
    assert_eq!(edge_color(&edge), colors[1], "focus edge in the Y colour");
}

// ---------------------------------------------------------------------------------------------------------
// The path field's hover

/// The stroke colour of the path field's box.
fn path_box_stroke<S>(h: &Harness<'_, S>, field: Rect) -> Color32 {
    shapes(h)
        .into_iter()
        .find_map(|s| match s {
            Shape::Rect(r) if r.rect == field && r.stroke.width > 0.0 => Some(r.stroke.color),
            _ => None,
        })
        .expect("the path field's box is painted")
}

/// The field looks the same hovered over a step's text, its last step, the arrow between steps and the browse
/// button
#[test]
fn path_hover_is_one_state_for_the_whole_field() {
    let mut h = harness("/home/ana/data".to_owned(), |ui, p| {
        let _ = PathField::new(p).browse("Choose").width(300.0).show(ui);
    });
    let t = ve_theme::Tokens::of(&h.ctx, egui::Theme::Dark);
    let field = h.get_by_label("Path").rect();
    let home = text_shape(&h, "home");
    let ana = text_shape(&h, "ana");
    let over_link = home.pos + home.galley.size() * 0.5;
    let over_last = text_shape(&h, "data").pos + vec2(2.0, 4.0);
    // the arrow sits between "home" and "ana"
    let over_arrow = Pos2::new(
        (home.pos.x + home.galley.size().x + ana.pos.x) * 0.5,
        over_link.y,
    );
    let over_browse = field.right_center() - vec2(field.height() * 0.5, 0.0);
    let mut seen = Vec::new();
    for at in [over_link, over_arrow, over_last, over_browse] {
        h.hover_at(at);
        h.run();
        seen.push(path_box_stroke(&h, field));
    }
    assert_eq!(
        seen,
        vec![t.colors.line_strong; 4],
        "link, arrow, last step, browse"
    );
    assert!(!h.get_by_label("Path").is_focused(), "hover gives no focus");
}
