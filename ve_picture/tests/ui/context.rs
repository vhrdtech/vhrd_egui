//! What the widgets in an area tell of it (PIC-4).

use std::cell::Cell;
use std::rc::Rc;

use egui::{Color32, Id, Pos2, Rect, Ui, ViewportId, pos2, vec2};
use egui_kittest::Harness;
use ve_picture::{
    ANSWERS_MAX, ASKED_MAX, Answers, COLUMNS_MAX, Cells, FIELDS_MAX, Holds, Outline, PictureError,
    ROWS_MAX, Region, TEXT_MAX, Told, Tool, ask_about, tell, told,
};

/// The app's own type in an answer.
#[derive(Debug, PartialEq)]
struct Rows(Vec<usize>);

const ROW: f32 = 20.0;

/// A table of ten rows on the left, a note on the right, and on demand a window over the note.
#[derive(Default)]
struct App {
    runs: Rc<Cell<usize>>,
    is_over: bool,
    /// Asks egui for another pass, once.
    discard: bool,
}

fn table() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 10.0 * ROW))
}

fn note() -> Rect {
    Rect::from_min_size(pos2(220.0, 0.0), vec2(150.0, 100.0))
}

fn row(at: usize) -> Rect {
    #[expect(clippy::cast_precision_loss, reason = "ten rows")]
    let top = at as f32 * ROW;
    Rect::from_min_size(pos2(0.0, top), vec2(200.0, ROW)).shrink(1.0)
}

impl App {
    fn ui(&mut self, ui: &Ui) {
        let runs = Rc::clone(&self.runs);
        tell(ui, table(), Holds::Recorded, |area| {
            runs.set(runs.get() + 1);
            let rows: Vec<usize> = (0..10).filter(|at| area.touches(row(*at))).collect();
            let mut cells = Cells::new(["row"]);
            rows.iter().for_each(|at| cells.push([at.to_string()]));
            let line = format!("{} rows", rows.len());
            let told = Told::new("table", "Events").with_line(line);
            Some(told.with_cells(cells).with_value(Rows(rows)))
        });
        tell(ui, note(), Holds::Plain, |_| {
            Some(Told::new("note", "Note"))
        });
        if self.is_over {
            egui::Area::new(Id::unique("over"))
                .fixed_pos(note().min - vec2(10.0, 10.0))
                .constrain(false)
                .fade_in(false)
                .show(ui.ctx(), |ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(180.0, 130.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 0.0, Color32::RED);
                    tell(ui, rect, Holds::Plain, |_| {
                        Some(Told::new("window", "Over"))
                    });
                });
        }
        if std::mem::take(&mut self.discard) {
            ui.ctx().request_discard("a test");
        }
    }
}

fn app(state: App) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .build_ui_state(|ui, app: &mut App| app.ui(ui), state);
    h.run();
    h
}

fn answers(h: &mut Harness<'_, App>, region: Region) -> Answers {
    let question = ask_about(&h.ctx, ViewportId::ROOT, region).expect("room");
    for _ in 0..10 {
        if let Some(answers) = told(&h.ctx, question) {
            return answers.expect("the window is there");
        }
        h.step();
    }
    panic!("no answer in ten frames");
}

fn titles(answers: &Answers) -> Vec<&str> {
    answers.list.iter().map(|a| a.told.title()).collect()
}

#[test]
fn a_closure_runs_only_when_an_area_over_its_widget_is_asked_for() {
    let mut h = app(App::default());
    h.run_steps(5);
    assert_eq!(h.state().runs.get(), 0, "nobody asked");
    let found = answers(&mut h, Region::rect(note().shrink(10.0)));
    assert_eq!(titles(&found), ["Note"]);
    assert_eq!(h.state().runs.get(), 0, "asked about something else");
    answers(&mut h, Region::rect(table()));
    assert_eq!(h.state().runs.get(), 1);
    h.run_steps(5);
    assert_eq!(h.state().runs.get(), 1, "answered once");
}

#[test]
fn a_table_names_the_rows_in_the_area() {
    let mut h = app(App::default());
    let area = Rect::from_min_max(pos2(10.0, 2.5 * ROW), pos2(60.0, 4.5 * ROW));
    let found = answers(&mut h, Region::rect(area));
    let [answer] = found.list.as_slice() else {
        panic!("the table alone: {:?}", titles(&found));
    };
    assert_eq!((answer.holds, answer.rect), (Holds::Recorded, table()));
    let told = &answer.told;
    assert_eq!(
        (told.kind(), told.title(), told.line()),
        ("table", "Events", "3 rows")
    );
    assert_eq!(told.value::<Rows>(), Some(&Rows(vec![2, 3, 4])));
    assert_eq!(told.value::<usize>(), None, "another type");
    let rows = told.cells().expect("cells").rows();
    assert_eq!(rows, [["2"], ["3"], ["4"]]);
}

/// The rows a path goes over, for a line that is open and the same one closed.
#[test]
fn a_path_picks_what_it_touches_and_a_closed_one_what_is_inside_too() {
    let mut h = app(App::default());
    let path = [
        pos2(100.0, 0.5 * ROW),
        pos2(300.0, 0.5 * ROW),
        pos2(300.0, 6.5 * ROW),
        pos2(100.0, 6.5 * ROW),
    ];
    let mut rows = |region| {
        let found = answers(&mut h, region);
        let rows = found.list.iter().find_map(|a| a.told.value::<Rows>());
        rows.map(|rows| rows.0.clone()).expect("the table")
    };
    assert_eq!(rows(Region::open(&path)), [0, 6]);
    assert_eq!(rows(Region::closed(&path)), [0, 1, 2, 3, 4, 5, 6]);
}

#[test]
fn a_region_knows_what_it_touches() {
    let rect = |x, y| Rect::from_min_size(pos2(x, y), vec2(10.0, 10.0));
    let around = [
        pos2(0.0, 0.0),
        pos2(100.0, 0.0),
        pos2(100.0, 100.0),
        pos2(0.0, 100.0),
    ];
    let (closed, open) = (Region::closed(&around), Region::open(&around));
    assert!(closed.touches(rect(40.0, 40.0)) && !open.touches(rect(40.0, 40.0)));
    assert!(closed.touches(rect(-5.0, 50.0)) && !open.touches(rect(-5.0, 50.0)));
    assert!(closed.touches(rect(95.0, 50.0)) && open.touches(rect(95.0, 50.0)));
    assert!(!closed.touches(rect(150.0, 50.0)));
    assert_eq!(closed.bounds(), Rect::from_min_max(around[0], around[2]));
    let backwards = Region::rect(Rect::from_min_max(around[2], around[0]));
    assert!(backwards.touches(rect(40.0, 40.0)));
    let nowhere: [Pos2; 0] = [];
    assert!(!Region::closed(&nowhere).touches(rect(0.0, 0.0)));
    let long: Vec<Pos2> = (0..9_000_u16).map(|x| pos2(f32::from(x), 5.0)).collect();
    assert!(
        Region::open(&long).touches(rect(8_000.0, 0.0)),
        "thinned out"
    );
}

#[test]
fn a_widget_wholly_under_something_opaque_is_not_told() {
    let mut h = app(App {
        is_over: true,
        ..App::default()
    });
    let found = answers(&mut h, Region::rect(note().shrink(20.0)));
    assert_eq!(titles(&found), ["Over"]);
}

/// egui may throw a pass away and draw again: the answers are those of the pass that is shown.
#[test]
fn a_pass_that_is_thrown_away_does_not_answer_twice() {
    let mut h = app(App::default());
    let question = ask_about(&h.ctx, ViewportId::ROOT, Region::rect(table())).expect("room");
    h.step();
    let first = told(&h.ctx, question);
    assert!(first.is_none() || h.state().runs.get() == 1);
    h.state_mut().discard = true;
    let found = answers(&mut h, Region::rect(table()));
    assert_eq!(titles(&found), ["Events"]);
}

#[test]
fn a_window_that_draws_nothing_is_late_and_questions_are_few() {
    let mut h = app(App::default());
    let hidden = ViewportId(Id::unique("hidden"));
    let ask = |h: &Harness<'_, App>| ask_about(&h.ctx, hidden, Region::rect(table()));
    let first = ask(&h).expect("room");
    for _ in 1..ASKED_MAX {
        ask(&h).expect("room");
    }
    assert_eq!(ask(&h), Err(PictureError::Busy));
    let late = (0..60).find_map(|_| {
        h.step();
        h.step();
        told(&h.ctx, first)
    });
    assert_eq!(late.map(|a| a.map(|_| ())), Some(Err(PictureError::Late)));
}

#[test]
fn an_answer_keeps_to_its_limits_and_counts_the_rest() {
    let long = "ä".repeat(TEXT_MAX + 5);
    let mut cells = Cells::new((0..COLUMNS_MAX + 2).map(|at| at.to_string()));
    for _ in 0..ROWS_MAX + 3 {
        cells.push(["only one"]);
    }
    cells.leave_out(10);
    assert!(cells.is_full());
    assert_eq!(
        (cells.columns().len(), cells.columns_left_out()),
        (COLUMNS_MAX, 2)
    );
    assert_eq!((cells.rows().len(), cells.rows_left_out()), (ROWS_MAX, 13));
    assert!(cells.rows().iter().all(|row| row.len() == COLUMNS_MAX));
    let mut told = Told::new(&long, "title").with_cells(cells);
    for at in 0..FIELDS_MAX + 4 {
        told = told.with_field(at.to_string(), &long);
    }
    assert_eq!(told.kind().chars().count(), TEXT_MAX + 1, "and the dots");
    assert_eq!(
        (told.fields().len(), told.fields_left_out()),
        (FIELDS_MAX, 4)
    );
    assert!(
        told.fields()
            .iter()
            .all(|(_, v)| v.chars().count() == TEXT_MAX + 1)
    );
}

#[test]
fn only_so_many_widgets_answer() {
    let mut h = Harness::builder()
        .with_size(vec2(100.0, 100.0))
        .build_ui_state(
            |ui, _: &mut App| {
                for _ in 0..ANSWERS_MAX + 3 {
                    tell(ui, ui.max_rect(), Holds::Plain, |_| {
                        Some(Told::new("a", "b"))
                    });
                }
            },
            App::default(),
        );
    h.run();
    let found = answers(&mut h, Region::rect(Rect::EVERYTHING));
    assert_eq!((found.list.len(), found.left_out), (ANSWERS_MAX, 3));
}

#[test]
fn a_drawing_asks_about_what_it_picks() {
    let line = [pos2(0.0, 0.0), pos2(100.0, 0.0), pos2(100.0, 100.0)];
    let at = |x, y| Rect::from_min_size(pos2(x, y), vec2(4.0, 4.0));
    // inside the rectangle only, inside the lasso too, on every line
    let places = [at(20.0, 80.0), at(70.0, 30.0), at(98.0, 40.0)];
    for (tool, picked) in [
        (Tool::Rectangle, [true, true, true]),
        (Tool::Lasso, [false, true, true]),
        (Tool::Stroke, [false, false, true]),
    ] {
        let outline = Outline::new(ViewportId::ROOT, tool, &line).expect("a drawing");
        let region = Region::from(&outline);
        assert_eq!(places.map(|p| region.touches(p)), picked, "{tool:?}");
        assert_eq!(places.map(|p| outline.touches(p)), picked, "{tool:?}");
    }
}

#[test]
fn a_region_gives_back_the_tool_and_the_line_that_made_it() {
    let line = [pos2(1.0, 2.0), pos2(30.0, 4.0), pos2(5.0, 60.0)];
    let rect = Rect::from_min_max(line[0], pos2(9.0, 8.0));
    assert_eq!(
        Region::rect(rect).path(),
        (Tool::Rectangle, vec![rect.min, rect.max])
    );
    assert_eq!(Region::closed(&line).path(), (Tool::Lasso, line.to_vec()));
    assert_eq!(Region::open(&line).path(), (Tool::Stroke, line.to_vec()));
}
