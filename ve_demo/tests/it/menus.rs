//! The menu parts (THM-55), the flyout menu (THM-56) and the side tabs (THM-57), driven by pointer and by keyboard,
//! and the menus page as snapshots in both themes.

use egui::accesskit::{Role, Toggled};
use egui::{Color32, Event, Frame, Key, PointerButton, Popup, Pos2, Rect, Ui, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _, by};
use egui_kittest::{Harness, SnapshotResults};
use ve_demo::pages::{Page as _, menus};
use ve_theme::menu::{
    ColorMap, ColorMapRow, ColorPick, ColorRow, CountField, DigitsPicker, FLYOUT_WIDTH, FlyoutMenu,
    FlyoutRow, Group, IconButton, Level, LevelBar, LinkButton, MENU_WIDTH, NotFor, Picture, Row,
    SideTab, SideTabs, SplitBar, StopSlider, Swatch, TABBED_WIDTH, Tile, Tiles, menu_panel,
};
use ve_theme::paint::Gradient;
use ve_theme::props::Segmented;

/// Frames at 60 a second: egui forgets a pointer's movement after a tenth of a second.
const STEP_DT: f32 = 1.0 / 60.0;

/// A few anti-aliased pixels differ between the PCs' wgpu renderers; a real change moves far more.
fn tolerant() -> egui_kittest::SnapshotOptions {
    egui_kittest::SnapshotOptions::new().max_failed_pixels(20)
}

fn picture() -> Picture {
    Picture::painted(vec2(12.0, 12.0), |painter, rect, ink| {
        painter.rect_filled(rect, 0.0, ink);
    })
}

/// `state` under a menu drawn by `draw` in a window `width` points wide.
fn window<S: 'static>(
    width: f32,
    state: S,
    draw: impl Fn(&mut Ui, &mut S) + 'static,
) -> Harness<'static, S> {
    let mut h = Harness::builder()
        .with_size(vec2(width, 400.0))
        .with_step_dt(STEP_DT)
        .build_ui_state(
            move |ui, state| {
                ve_theme::setup(ui.ctx());
                draw(ui, state);
            },
            state,
        );
    h.run_steps(3);
    h
}

/// `state` on one part drawn by `draw`, 300 points wide.
fn part<S: 'static>(state: S, draw: impl Fn(&mut Ui, &mut S) + 'static) -> Harness<'static, S> {
    window(400.0, state, move |ui, state| {
        ui.set_max_width(300.0);
        draw(ui, state);
    })
}

/// Rests the pointer at `pos` until a tooltip has had its time. egui shows none after a click until the pointer moves.
fn rest_at<S>(h: &mut Harness<'_, S>, pos: Pos2) {
    h.hover_at(pos + vec2(1.0, 0.0));
    h.run_steps(60);
}

/// Presses and lets go at `pos`.
fn click_at<S>(h: &mut Harness<'_, S>, pos: Pos2) {
    h.hover_at(pos);
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    h.run_steps(2);
}

/// Drags from `from` to `to` in small steps and lets go there.
fn drag<S>(h: &mut Harness<'_, S>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    for i in 1..=8_u8 {
        h.hover_at(from.lerp(to, f32::from(i) / 8.0));
        h.step();
    }
    h.drop_at(to);
    h.run_steps(2);
}

fn press<S>(h: &mut Harness<'_, S>, key: Key) {
    h.key_press(key);
    h.run_steps(3);
}

/// The place `part` along the width of the slider called `name`.
fn along<S>(h: &Harness<'_, S>, name: &str, part: f32) -> Pos2 {
    let rect = h.get(by().role(Role::Slider).label(name)).rect();
    Pos2::new(rect.left() + rect.width() * part, rect.center().y)
}

fn focused<S>(h: &Harness<'_, S>, label: &str) -> bool {
    h.query_all_by_label(label)
        .any(|n| n.accesskit_node().is_focused())
}

#[test]
fn a_stop_slider_rests_on_stops_by_pointer_and_keys() {
    let mut h = part(1, |ui, stop| {
        ui.add(StopSlider::new(
            "Gap",
            stop,
            ["1 ms", "2 ms", "5 ms", "10 ms"],
        ));
    });
    let rail = h.get(by().role(Role::Slider).label("Gap")).rect();
    // The handle is 12 points wide; its middle stops that far inside the rail.
    let stop = |i: f32| {
        let (left, right) = (rail.left() + 6.0, rail.right() - 6.0);
        Pos2::new(left + (right - left) * i / 3.0, rail.center().y)
    };
    for beside in [stop(0.0), stop(2.0), stop(3.0)] {
        click_at(&mut h, beside);
        assert_eq!(*h.state(), 1, "a press beside the handle moves nothing");
    }
    drag(&mut h, stop(1.0), stop(0.1));
    assert_eq!(*h.state(), 0, "the handle rests on the nearest stop");
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowRight);
    assert_eq!(*h.state(), 2, "the drag gave it the keyboard");
    for _ in 0..3 {
        press(&mut h, Key::ArrowRight);
    }
    assert_eq!(*h.state(), 3, "the last stop is the end");
}

/// The value beside the rail opens the list of the stops: a pick takes that stop, one that is off says why.
#[test]
fn a_stop_slider_s_value_opens_the_list_of_its_stops() {
    let mut h = part(1, |ui, stop| {
        let off = [None, None, None, Some("Longer than the lane".to_owned())];
        ui.add(StopSlider::new("Size", stop, ["256", "512", "1024", "2048"]).stops_off(off));
    });
    h.get_by_label("Size: 512").click();
    h.run_steps(3);
    assert_eq!(*h.state(), 1, "the click moves nothing");
    let on = |h: &Harness<'_, usize>, label: &str| {
        h.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
    };
    assert!(on(&h, "512") && !on(&h, "256"), "the list marks the value");
    assert!(h.get_by_label("2048").accesskit_node().is_disabled());
    let off = h.get_by_label("2048").rect().center();
    rest_at(&mut h, off);
    h.get_by_label("Longer than the lane");
    h.get_by_label("1024").click();
    h.run_steps(3);
    assert_eq!(*h.state(), 2);
    assert!(h.query_by_label("256").is_none(), "a pick closes the list");
    h.get_by_label("Size: 1024");
}

#[test]
fn a_split_bar_keeps_its_range() {
    let mut h = part(32.0, |ui, left| {
        ui.add(SplitBar::new("Sizes", left, 100.0, 20.0..=60.0).text("a", "b"));
    });
    let near = along(&h, "Sizes", 0.4);
    click_at(&mut h, near);
    assert_eq!(*h.state(), 40.0);
    press(&mut h, Key::ArrowLeft);
    assert_eq!(*h.state(), 39.0);
    let far = along(&h, "Sizes", 0.95);
    click_at(&mut h, far);
    assert_eq!(*h.state(), 60.0, "the range ends the bar");
}

#[test]
fn a_click_on_a_digit_ends_the_number_there() {
    // Characters are 9 points wide, the number centred: "0.0512" has its third significant digit at the end.
    let mut h = part(1, |ui, digits| {
        ui.add(DigitsPicker::new("Digits", digits, "0.0512").range(1..=4));
    });
    let middle = along(&h, "Digits", 0.5);
    click_at(&mut h, middle + vec2(9.0 * 2.5, 0.0));
    assert_eq!(*h.state(), 3);
    click_at(&mut h, middle - vec2(9.0 * 2.5, 0.0));
    assert_eq!(*h.state(), 3, "a leading zero is no digit");
    press(&mut h, Key::ArrowLeft);
    assert_eq!(*h.state(), 2);
    h.get_by_label("Digits +").click();
    h.run_steps(2);
    h.get_by_label("Digits +").click();
    h.run_steps(2);
    assert_eq!(*h.state(), 4);
    let more = h.get_by_label("Digits +");
    assert!(more.accesskit_node().is_disabled(), "4 is the end");
}

#[test]
fn a_count_steps_by_its_buttons_and_the_arrows() {
    let mut h = part(2_u32, |ui, count| {
        ui.add(CountField::new("Rows", count, 1..=9));
    });
    h.get_by_label("Rows −").click();
    h.run_steps(2);
    assert_eq!(*h.state(), 1);
    assert!(h.get_by_label("Rows −").accesskit_node().is_disabled());
    h.get(by().role(Role::Slider).label("Rows")).focus();
    h.run_steps(2);
    press(&mut h, Key::ArrowRight);
    assert_eq!(*h.state(), 2);
}

#[test]
fn a_level_bar_steps_along_the_scale_not_the_list() {
    let mut h = part(0, |ui, pick| {
        // Listed from the right: Left goes down the scale all the same.
        let levels = [
            Level::new("60", 0.5),
            Level::new("80", 0.3),
            Level::new("120", 0.0),
        ];
        let map = Gradient::even(&[Color32::BLACK, Color32::WHITE]);
        ui.add(LevelBar::new("Levels", pick, &levels, &map));
    });
    let on_scale = |h: &Harness<'_, usize>, at| along(h, "Levels", at) - vec2(0.0, 6.0);
    let (from, near) = (on_scale(&h, 0.5), on_scale(&h, 0.28));
    click_at(&mut h, near);
    assert_eq!(*h.state(), 0, "a press on the scale moves nothing");
    drag(&mut h, from, near);
    assert_eq!(*h.state(), 1, "the handle rests on the nearest stop");
    h.get_by_label("60").click();
    h.run_steps(2);
    assert_eq!(*h.state(), 0, "a stop's name picks it");
    h.get_by_label("80").click();
    h.run_steps(2);
    press(&mut h, Key::ArrowLeft);
    assert_eq!(*h.state(), 2);
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowRight);
    assert_eq!(*h.state(), 0);
}

#[test]
fn a_colour_and_a_map_are_picked_by_click_and_by_key() {
    let mut h = part((ColorPick::Listed(0), 0), |ui, (color, map)| {
        let palette = [
            Swatch::new("blue", Color32::BLUE),
            Swatch::new("red", Color32::RED),
        ];
        let maps = [
            ColorMap::new("grey", Gradient::even(&[Color32::BLACK, Color32::WHITE])),
            ColorMap::new("fire", Gradient::even(&[Color32::BLACK, Color32::RED])),
        ];
        ColorRow::new(color, &palette).show(ui);
        ColorMapRow::new(map, &maps).show(ui);
    });
    h.get_by_label("red").click();
    h.run_steps(2);
    assert_eq!(h.state().0, ColorPick::Listed(1));
    h.get_by_label("fire").focus();
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().1, 1);
}

#[test]
fn a_tile_starts_by_click_and_by_key_and_an_off_one_does_not() {
    let mut h = part(Vec::new(), |ui, started| {
        let tiles = Tiles::new(2)
            .tile(Tile::new(picture(), "Rate"))
            .tile(Tile::new(picture(), "Split").disabled_because(Some("One channel")));
        started.extend(tiles.show(ui));
    });
    h.get_by_label("Rate").click();
    h.run_steps(2);
    h.get_by_label("Rate").focus();
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert_eq!(*h.state(), [0, 0]);
    let off = h.get_by_label("Split").rect().center();
    click_at(&mut h, off);
    assert_eq!(h.state().len(), 2, "an off tile starts nothing");
    rest_at(&mut h, off);
    h.get_by_label("Off: One channel");
}

/// What every off part is held to: it says why under the pointer and with the keyboard on it, and does nothing.
#[test]
fn an_off_row_says_why_by_pointer_and_by_keyboard() {
    let draw = |ui: &mut Ui, on: &mut bool| {
        Row::new("Channels")
            .disabled_because(Some("One value per sample"))
            .show(ui, |ui| {
                Segmented::new(on)
                    .in_menu()
                    .item(false, "Auto", "")
                    .item(true, "Stacked", "")
                    .show(ui);
            });
    };
    let mut h = part(false, draw);
    let stacked = h.get_by_label("Stacked").rect().center();
    click_at(&mut h, stacked);
    assert!(!*h.state(), "its control is off with it");
    rest_at(&mut h, stacked);
    h.get_by_label("Off: One value per sample");

    let mut h = part(false, draw);
    press(&mut h, Key::Tab);
    h.get_by_label("Off: One value per sample");
}

/// egui shows one tooltip a pass: the reason goes before what the control says of itself.
#[test]
fn an_off_row_and_an_off_group_say_why_over_a_control_with_a_tooltip() {
    const WHY: &str = "One value per sample";
    fn control(ui: &mut Ui, on: &mut bool) {
        Segmented::new(on)
            .in_menu()
            .item(false, "Auto", "Picks by itself")
            .item(true, "Stacked", "One above the other")
            .show(ui);
    }
    let row = |ui: &mut Ui, on: &mut bool, why: Option<&str>| {
        Row::new("Channels")
            .disabled_because(why)
            .show(ui, |ui| control(ui, on));
    };
    let of_row = part(false, move |ui, on| row(ui, on, Some(WHY)));
    let of_group = part(false, move |ui, on| {
        Group::new("Look")
            .disabled_because(Some(WHY))
            .show(ui, |ui| row(ui, on, None));
    });
    for (what, mut h) in [("row", of_row), ("group", of_group)] {
        let stacked = h.get_by_label("Stacked").rect().center();
        rest_at(&mut h, stacked);
        assert!(
            h.query_by_label("Off: One value per sample").is_some(),
            "{what}"
        );
        assert!(h.query_by_label("One above the other").is_none(), "{what}");
    }
    let mut on = part(false, move |ui, on| row(ui, on, None));
    let stacked = on.get_by_label("Stacked").rect().center();
    rest_at(&mut on, stacked);
    on.get_by_label("One above the other");
}

#[test]
fn what_never_applies_is_named_with_its_reason() {
    let mut h = part((), |ui, ()| {
        NotFor::new("Not for a series:")
            .item("Rows", "Only items that overlap take rows")
            .item("Levels", "Only a heat map has levels")
            .show(ui);
    });
    h.get_by_label("Levels").hover();
    h.run_steps(60);
    h.get_by_label("Off: Only a heat map has levels");
    assert!(
        h.query_by_label("Only items that overlap take rows")
            .is_none()
    );
}

#[test]
fn header_tools_and_a_group_fold_answer_to_keys() {
    let mut h = part((0, false), |ui, (clicks, open)| {
        if ui.add(IconButton::new(picture(), "Pin").on(true)).clicked() {
            *clicks += 1;
        }
        let off = LinkButton::new("Reset").disabled_because(Some("The size is the default"));
        if ui.add(off).clicked() {
            *clicks += 100;
        }
        Group::new("Analyse")
            .more("for events", open)
            .show(ui, |_| {});
    });
    for label in ["Pin", "Reset", "for events"] {
        h.get_by_label(label).focus();
        h.run_steps(2);
        press(&mut h, Key::Enter);
    }
    assert_eq!(*h.state(), (1, true));
}

// ---- the flyout menu ----

/// A menu's settings and the popup it stands in.
#[derive(Default)]
struct Menu {
    axis: usize,
    color: Option<ColorPick>,
}

fn rows(ui: &mut Ui, menu: &mut Menu) {
    FlyoutMenu::new("menu").show(ui, |rows| {
        rows.row(FlyoutRow::new(picture(), "Axis").value("auto"), |ui| {
            Segmented::new(&mut menu.axis)
                .in_menu()
                .item(0, "Auto", "")
                .item(1, "Fixed", "")
                .show(ui);
        });
        rows.row(
            FlyoutRow::new(picture(), "Rows").disabled_because(Some("A series has no rows")),
            |ui| ui.label("never shown"),
        );
        rows.separator();
        rows.row(FlyoutRow::new(picture(), "Colour"), |ui| {
            let mut pick = menu.color.unwrap_or(ColorPick::Listed(0));
            let palette = [Swatch::new("blue", Color32::BLUE)];
            ColorRow::new(&mut pick, &palette)
                .own("A colour of its own")
                .show(ui);
            menu.color = Some(pick);
        });
    });
}

/// The menu on the page, in a window with room beside it.
fn menu() -> Harness<'static, Menu> {
    window(800.0, Menu::default(), rows)
}

/// The menu in a popup under a button "Open", opened.
fn popup() -> Harness<'static, Menu> {
    let mut h = window(800.0, Menu::default(), |ui, menu| {
        let button = ui.button("Open");
        Popup::menu(&button)
            .frame(Frame::NONE)
            .show(|ui| rows(ui, menu));
    });
    h.get_by_label("Open").click();
    h.run_steps(4);
    h
}

fn row<S>(h: &Harness<'_, S>, name: &str) -> Rect {
    h.get(by().role(Role::DisclosureTriangle).label_contains(name))
        .rect()
}

/// Moves the pointer onto the row and lets it rest there. A hand moves in steps, and the first place egui hears of is
/// no movement yet.
fn rest_on<S>(h: &mut Harness<'_, S>, name: &str) {
    let at = row(h, name).center();
    h.hover_at(at - vec2(10.0, 0.0));
    h.step();
    h.hover_at(at);
    h.run_steps(30);
}

fn shows<S>(h: &Harness<'_, S>, label: &str) -> bool {
    h.query_by_label(label).is_some()
}

#[test]
fn hovering_a_row_opens_its_flyout_beside_it() {
    let mut h = menu();
    assert!(!shows(&h, "Fixed"));
    rest_on(&mut h, "Axis");
    let fixed = h.get_by_label("Fixed").rect();
    assert!(fixed.left() > row(&h, "Axis").right(), "beside the menu");
    assert!((fixed.center().y - row(&h, "Axis").center().y).abs() < 8.0);
    h.get_by_label("Fixed").click();
    h.run_steps(3);
    assert_eq!(h.state().axis, 1);
    assert!(shows(&h, "Fixed"), "a pick leaves the flyout open");
}

#[test]
fn an_off_row_opens_no_flyout_and_says_why() {
    let mut h = menu();
    rest_on(&mut h, "Axis");
    rest_on(&mut h, "Rows");
    h.run_steps(60);
    assert!(shows(&h, "Off: A series has no rows"));
    assert!(!shows(&h, "never shown"));
    assert!(!shows(&h, "Fixed"), "the other row's flyout is gone");
}

/// The way from a row to a tall flyout crosses other rows: they stay closed until the pointer rests on one.
#[test]
fn a_pointer_on_its_way_to_the_flyout_does_not_switch_rows() {
    let mut h = window(800.0, (), |ui, ()| {
        FlyoutMenu::new("menu").show(ui, |rows| {
            rows.row(FlyoutRow::new(picture(), "First"), |ui| {
                for line in 0..12 {
                    ui.label(format!("line {line}"));
                }
            });
            for name in ["Second", "Third"] {
                rows.row(FlyoutRow::new(picture(), name), |ui| {
                    ui.label(format!("of {name}"))
                });
            }
        });
    });
    rest_on(&mut h, "First");
    let from = row(&h, "First").center();
    let to = row(&h, "Second").center() + vec2(60.0, 0.0);
    for step in 1..=6 {
        h.hover_at(from + (to - from) * (step as f32 / 6.0));
        h.step();
    }
    assert!(shows(&h, "line 0"), "still the row it came from");
    h.run_steps(60);
    assert!(shows(&h, "of Second"), "it rests on the second row");
}

#[test]
fn the_flyout_turns_to_the_left_where_the_window_ends() {
    let width = FLYOUT_WIDTH + MENU_WIDTH + 40.0;
    let mut h = window(width, Menu::default(), |ui, menu| {
        ui.horizontal(|ui| {
            ui.add_space(FLYOUT_WIDTH + 10.0);
            ui.vertical(|ui| rows(ui, menu));
        });
    });
    rest_on(&mut h, "Axis");
    let fixed = h.get_by_label("Fixed").rect();
    assert!(fixed.right() < row(&h, "Axis").left(), "left of the menu");
    assert!(fixed.left() > 0.0, "inside the window");
}

#[test]
fn the_keyboard_enters_a_flyout_and_comes_back() {
    let mut h = menu();
    press(&mut h, Key::Tab);
    press(&mut h, Key::ArrowRight);
    h.run_steps(3);
    assert!(
        focused(&h, "Auto"),
        "the flyout's first part has the keyboard"
    );
    press(&mut h, Key::Tab);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().axis, 1);
    press(&mut h, Key::Escape);
    assert!(!shows(&h, "Fixed"), "Escape closes the flyout");
    assert!(focused(&h, "Axis: auto"), "its row has the keyboard again");
    press(&mut h, Key::Enter);
    h.run_steps(3);
    assert!(focused(&h, "Auto"), "Enter opens it too");
}

#[test]
fn up_and_down_take_an_open_flyout_along() {
    let mut h = menu();
    rest_on(&mut h, "Axis");
    h.get(by().role(Role::DisclosureTriangle).label_contains("Axis"))
        .focus();
    h.run_steps(2);
    press(&mut h, Key::ArrowDown);
    assert!(
        shows(&h, "Off: A series has no rows"),
        "the off row is a stop"
    );
    assert!(!shows(&h, "Fixed"));
}

#[test]
fn escape_closes_the_flyout_before_the_popup() {
    let mut h = popup();
    h.get(by().role(Role::DisclosureTriangle).label_contains("Axis"))
        .focus();
    h.run_steps(2);
    press(&mut h, Key::ArrowRight);
    h.run_steps(3);
    press(&mut h, Key::Escape);
    assert!(!shows(&h, "Fixed"));
    assert!(shows(&h, "Axis: auto"), "the menu stays");
    press(&mut h, Key::Escape);
    assert!(!shows(&h, "Axis: auto"), "a second Escape closes it");
}

#[test]
fn a_popup_menu_stays_for_clicks_in_its_flyout_and_closes_for_one_outside() {
    let mut h = popup();
    rest_on(&mut h, "Axis");
    let fixed = h.get_by_label("Fixed").rect().center();
    click_at(&mut h, fixed);
    assert_eq!(h.state().axis, 1);
    assert!(shows(&h, "Axis: auto") && shows(&h, "Fixed"));
    click_at(&mut h, Pos2::new(780.0, 390.0));
    assert!(!shows(&h, "Axis: auto") && !shows(&h, "Fixed"));
}

/// The colour picker is a third popup on the menu's and the flyout's.
#[test]
fn the_colour_picker_closes_alone() {
    let mut h = popup();
    rest_on(&mut h, "Colour");
    let own = h.get_by_label("A colour of its own").rect().center();
    let open = |h: &Harness<'_, Menu>| h.query_all(by().role(Role::SpinButton)).count() > 0;
    click_at(&mut h, own);
    h.run_steps(3);
    assert_eq!(h.state().color, Some(ColorPick::Own(Color32::BLUE)));
    assert!(open(&h), "the picker is open");
    press(&mut h, Key::Escape);
    assert!(!open(&h));
    assert!(shows(&h, "blue"), "the flyout under it stays");
}

// ---- the tabs ----

#[test]
fn a_tabbed_panel_keeps_its_size_and_an_off_tab_is_not_shown() {
    let mut h = window(420.0, 0, |ui, tab| {
        let shown = menu_panel(ui, TABBED_WIDTH, |ui| {
            SideTabs::new(tab)
                .tab(SideTab::new(0, picture(), "Look"))
                .tab(SideTab::new(1, picture(), "Numbers"))
                .tab(SideTab::new(2, picture(), "Settings").disabled_because(Some("No settings")))
                .show(ui, |ui, tab| {
                    for i in 0..(1 + 40 * tab) {
                        ui.label(format!("line {i}"));
                    }
                });
        });
        ui.label(format!("{:.0} high", shown.response.rect.height()));
    });
    let height = |h: &Harness<'_, i32>| {
        let label = h.get_by_label_contains(" high");
        label
            .accesskit_node()
            .label()
            .or(label.accesskit_node().value())
    };
    let before = height(&h);
    h.get_by_label("Numbers").focus();
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert_eq!(*h.state(), 1);
    assert_eq!(height(&h), before, "forty lines scroll");
    let off = h.get_by_label("Settings").rect().center();
    click_at(&mut h, off);
    assert_eq!(*h.state(), 1);
    rest_at(&mut h, off);
    assert!(shows(&h, "Off: No settings"));
}

// ---- the page ----

/// The menus page on the lane kind called `kind`.
fn page(kind: &str, theme: egui::Theme) -> Harness<'static, menus::Page> {
    let mut h = Harness::builder()
        .with_size(vec2(1060.0, 560.0))
        .with_pixels_per_point(1.5)
        .build_ui_state(
            move |ui, page: &mut menus::Page| {
                ve_theme::setup(ui.ctx());
                ui.ctx().set_theme(theme);
                let ground = ui.visuals().panel_fill;
                ui.painter().with_clip_rect(Rect::EVERYTHING).rect_filled(
                    Rect::EVERYTHING,
                    0.0,
                    ground,
                );
                page.ui(ui);
            },
            menus::Page::on(kind),
        );
    h.run_steps(4);
    h
}

#[test]
fn both_turns_the_row_sizes_on() {
    let mut h = page("Sound", egui::Theme::Dark);
    let sizes = |h: &Harness<'_, menus::Page>| {
        let bar = h.get(by().role(Role::Slider).label("Row sizes"));
        bar.accesskit_node().is_disabled()
    };
    assert!(sizes(&h), "only icons over data have two rows");
    h.get_by_label("Both").click();
    h.run_steps(3);
    assert!(!sizes(&h));
}

#[test]
fn snapshot_page() {
    let kinds = [
        ("Sound", "sound"),
        ("Heat map", "heat_map"),
        ("Events", "events"),
    ];
    let mut results = SnapshotResults::new();
    for (theme, theme_name) in [(egui::Theme::Dark, "dark"), (egui::Theme::Light, "light")] {
        for (kind, name) in kinds {
            let mut h = page(kind, theme);
            h.snapshot_options(format!("menus_{name}_{theme_name}"), &tolerant());
            results.extend_harness(&mut h);
        }
    }
}

/// The short menu with a flyout open, over the tabs beside it.
#[test]
fn snapshot_flyout() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [
        (egui::Theme::Dark, "menus_flyout_dark"),
        (egui::Theme::Light, "menus_flyout_light"),
    ] {
        let mut h = page("Heat map", theme);
        rest_on(&mut h, "Colours and levels");
        h.snapshot_options(name, &tolerant());
        results.extend_harness(&mut h);
    }
}
