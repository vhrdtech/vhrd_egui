//! The picture: asked for anew when a switch changes, and never an old one in the report.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ve_report_ui::{PICTURE, PictureWanted, Request};
use vhrd_report::{Body, Kind, Report, read};

use crate::support::{Window, click, draft, png, save, switches, tall};

/// The picture the window asked for last.
fn wanted(h: &mut Window) -> PictureWanted {
    match h.state_mut().requests.pop() {
        Some(Request::Picture(wanted)) => wanted,
        other => panic!("a picture, not {other:?}"),
    }
}

fn answer(h: &mut Window, wanted: &PictureWanted, png: Result<Vec<u8>, String>) {
    h.state_mut().draft.picture_drawn(wanted, png);
    h.run_steps(4);
}

fn picture(report: &Report) -> Option<(Kind, Body)> {
    let part = report.parts.iter().find(|part| part.id == PICTURE)?;
    Some((part.kind, part.body.clone()))
}

fn is_save_off(h: &Window) -> bool {
    h.get_by_role_and_label(Role::Button, "Save as a file…")
        .accesskit_node()
        .is_disabled()
}

#[test]
fn a_switch_drops_the_picture_and_only_the_new_one_leaves() {
    let (full, blank) = (png(64, 32, [200, 40, 40]), png(64, 32, [0, 0, 0]));
    let mut h = tall(draft().with_picture(switches()));
    let first = wanted(&mut h);
    assert!(h.state().requests.is_empty(), "asked for once");
    assert!(first.is_on("recorded") && !first.is_on("terminal"));
    assert!(is_save_off(&h), "not before it is drawn");
    answer(&mut h, &first, Ok(full.clone()));
    h.get_by_label("Picture, 64 × 32 pixels");
    let report = read(save(&mut h).bytes()).expect("a report");
    assert_eq!(
        picture(&report),
        Some((Kind::Recorded, Body::Png(full.clone())))
    );

    click(&mut h, Role::CheckBox, "Recorded data in the picture");
    let second = wanted(&mut h);
    assert!(!second.is_on("recorded"));
    assert!(is_save_off(&h), "the old picture cannot leave");
    assert_eq!(picture(&h.state().draft.report()), None);
    answer(&mut h, &first, Ok(full.clone()));
    assert!(
        is_save_off(&h),
        "a late answer to the first wish is dropped"
    );
    answer(&mut h, &second, Ok(blank.clone()));
    let report = save(&mut h);
    let parts = read(report.bytes()).expect("a report");
    assert_eq!(picture(&parts), Some((Kind::Plain, Body::Png(blank))));
    assert!(!crate::support::holds(&report, &full));
}

#[test]
fn terminal_text_makes_it_a_picture_of_a_terminal() {
    let mut h = tall(draft().with_picture(switches()));
    wanted(&mut h);
    click(&mut h, Role::CheckBox, "Terminal text in the picture");
    let with_terminals = wanted(&mut h);
    assert!(with_terminals.is_on("terminal"));
    answer(&mut h, &with_terminals, Ok(png(8, 8, [9, 9, 9])));
    let (kind, _) = picture(&h.state().draft.report()).expect("the picture");
    assert_eq!(kind, Kind::Terminal);
}

#[test]
fn a_report_need_not_wait_for_a_picture_that_is_off() {
    let mut h = tall(draft().with_picture(switches()));
    assert!(is_save_off(&h));
    wanted(&mut h);
    click(&mut h, Role::CheckBox, "Picture");
    let report = read(save(&mut h).bytes()).expect("a report");
    assert_eq!(picture(&report), None);
}

#[test]
fn a_picture_that_failed_says_why_and_can_be_drawn_again() {
    let mut h = tall(draft().with_picture(switches()));
    let first = wanted(&mut h);
    answer(&mut h, &first, Err("the window is hidden".to_owned()));
    h.get_by_label("No picture in the report: the window is hidden");
    let report = read(save(&mut h).bytes()).expect("a report");
    assert_eq!(picture(&report), None);
    click(&mut h, Role::Button, "Draw it again");
    let second = wanted(&mut h);
    answer(&mut h, &second, Ok(b"no picture".to_vec()));
    h.get_by_label_contains("its picture is not a PNG file");
}

#[test]
fn a_wide_picture_fits_and_shows_in_full_size_after_a_click() {
    let mut h = tall(draft().with_picture(switches()));
    let first = wanted(&mut h);
    answer(&mut h, &first, Ok(png(3000, 20, [40, 200, 40])));
    let label = "Picture, 3000 × 20 pixels";
    assert!(h.get_by_label(label).rect().width() < 900.0);
    click(&mut h, Role::Button, label);
    let full = h.get_by_label(label).accesskit_node().raw_bounds();
    let full = full.expect("its place");
    assert!((full.x1 - full.x0) > 2900.0, "{full:?}");
}

#[test]
fn each_of_two_pictures_gets_its_own_and_one_can_go() {
    let mut h = tall(draft().with_picture(switches()));
    let first = wanted(&mut h);
    let draft = &mut h.state_mut().draft;
    draft.set_picture("picture-2", "Second area", switches());
    h.run_steps(4);
    let second = wanted(&mut h);
    assert_eq!(
        (first.part.as_str(), second.part.as_str()),
        (PICTURE, "picture-2")
    );
    let (red, blue) = (png(8, 8, [200, 0, 0]), png(9, 9, [0, 0, 200]));
    answer(&mut h, &second, Ok(blue.clone()));
    answer(&mut h, &first, Ok(red.clone()));
    let report = h.state().draft.report();
    let bodies = report.parts.iter().filter_map(|part| match &part.body {
        Body::Png(png) => Some(png.clone()),
        _ => None,
    });
    assert_eq!(bodies.collect::<Vec<_>>(), [red.clone(), blue]);
    let draft = &mut h.state_mut().draft;
    assert!(draft.remove_part("picture-2"));
    assert!(
        !draft.remove_part("words"),
        "the person's words are no part of the app"
    );
    let report = h.state().draft.report();
    assert_eq!(picture(&report), Some((Kind::Recorded, Body::Png(red))));
    assert!(!report.parts.iter().any(|part| part.id == "picture-2"));
}
