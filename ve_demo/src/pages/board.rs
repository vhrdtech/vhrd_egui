//! ve_board_ui's demo: a bench's readouts and controls on a grid, the same freely in points, two boards at once, and one
//! as an old file left it (BOARD-6).

use std::collections::BTreeMap;

use egui::{Ui, Vec2, vec2};
use ve_board_ui::ve_board::{
    Area, Block, BlockId, Board, Change, Event, Frame, Free, Grid, Kind, Kinds, Repair, Size,
};
use ve_board_ui::{BoardResponse, BoardView, Editor, Shown as InBlock, repair_text};
use ve_theme::props::Segmented;
use ve_theme::{Tokens, UiExt as _};

/// What the page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    /// Blocks on the grid of 24 columns.
    #[default]
    Grid,
    /// Blocks freely in points.
    Free,
    /// Two boards side by side.
    Two,
    /// A board from a file with an unknown kind and blocks over each other.
    Mended,
}

/// What the demo keeps in a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Data {
    /// What the block calls itself.
    pub name: String,
}

fn data(name: &str) -> Data {
    Data {
        name: name.to_owned(),
    }
}

/// The kinds of blocks of the demo.
pub fn kinds() -> Kinds<Data> {
    Kinds::new([
        Kind::new("readout", "Readout", data("Voltage"))
            .about("One live number with its unit")
            .least(3, 2)
            .size(5, 2)
            .size(8, 3)
            .points(Size::new(90, 60), Size::new(170, 80)),
        Kind::new("switch", "Switch", data("Output"))
            .about("Turns an output on and off")
            .least(4, 2)
            .size(5, 2)
            .points(Size::new(110, 60), Size::new(150, 80)),
        Kind::new("chart", "Chart", data("Current"))
            .about("The last seconds of a signal")
            .least(6, 3)
            .size(12, 5)
            .size(24, 7)
            .points(Size::new(160, 100), Size::new(340, 200)),
        Kind::new("note", "Note", data("Mind the polarity"))
            .about("A line of text")
            .least(3, 1)
            .size(6, 2)
            .points(Size::new(80, 32), Size::new(180, 50))
            .without_settings(),
    ])
}

/// A bench on the grid.
pub fn grid() -> Board<Data> {
    let block = |id: &str, kind: &str, at: [u32; 4], name: &str| {
        Block::new(id, kind, Area::new(at[0], at[1], at[2], at[3]), data(name))
    };
    let mut warning = block("warning", "note", [15, 0, 9, 2], "Mind the polarity");
    warning.locked = true;
    Board::Grid(Grid {
        blocks: vec![
            block("volts", "readout", [0, 0, 5, 2], "Voltage"),
            block("amps", "readout", [5, 0, 5, 2], "Current"),
            block("out", "switch", [10, 0, 5, 2], "Output"),
            warning,
            block("trace", "chart", [0, 2, 15, 5], "Current"),
            block("temp", "readout", [15, 2, 6, 3], "Temperature"),
        ],
        ..Grid::default()
    })
}

/// The same bench freely in points.
pub fn free() -> Board<Data> {
    let block = |id: &str, kind: &str, at: [i32; 4], name: &str| {
        Block::new(id, kind, Frame::new(at[0], at[1], at[2], at[3]), data(name))
    };
    let mut page = Free::new(Size::new(900, 520));
    page.blocks = vec![
        block("trace", "chart", [40, 40, 480, 280], "Current"),
        block("volts", "readout", [64, 340, 170, 80], "Voltage"),
        block("out", "switch", [560, 40, 150, 80], "Output"),
        block("hint", "note", [330, 60, 170, 50], "Over the chart"),
    ];
    Board::Free(page)
}

/// A board as an older app and a slip of the hand left it.
fn broken() -> Board<Data> {
    let block = |id: &str, kind: &str, at: [u32; 4], name: &str| {
        Block::new(id, kind, Area::new(at[0], at[1], at[2], at[3]), data(name))
    };
    Board::Grid(Grid {
        blocks: vec![
            block("volts", "readout", [0, 0, 5, 2], "Voltage"),
            block("field", "gauss_meter", [5, 0, 8, 3], "Field"),
            block("over", "chart", [2, 1, 12, 5], "Current"),
            block("outside", "readout", [30, 0, 5, 2], "Power"),
        ],
        ..Grid::default()
    })
}

/// One board with its view.
#[derive(Clone, Debug)]
pub struct Desk {
    /// The hand and the picture.
    pub view: BoardView,
    /// The board.
    pub board: Editor<Data>,
    /// What had to be put right when it was opened.
    pub repairs: Vec<Repair>,
    /// Which outputs are on.
    pub on: BTreeMap<BlockId, bool>,
    /// The size each chart was given last, and how often it was another one.
    pub sizes: BTreeMap<BlockId, (Vec2, u32)>,
    /// What was different on the board last.
    pub events: Vec<Event>,
    /// The block whose name is being changed.
    asked: Option<(BlockId, String)>,
}

impl Desk {
    /// `board` as opened from a file.
    pub fn new(id_salt: &str, title: &str, board: Board<Data>) -> Self {
        let (board, repairs) = Editor::open(kinds(), board);
        Self {
            view: BoardView::new(id_salt).title(title),
            board,
            repairs,
            on: BTreeMap::new(),
            sizes: BTreeMap::new(),
            events: Vec::new(),
            asked: None,
        }
    }

    /// The bar and the board in the rest of the space.
    pub fn ui(&mut self, ui: &mut Ui) {
        let mut events = self.view.bar(ui, &mut self.board);
        ui.add_space(4.0);
        let r = self.board_ui(ui);
        events.extend(r.events);
        if let Some(id) = r.settings
            && let Some(block) = self.board.board().block(&id)
        {
            self.asked = Some((id, block.data.name.clone()));
        }
        events.extend(self.ask_name(ui));
        if !events.is_empty() {
            self.events = events;
        }
    }

    fn board_ui(&mut self, ui: &mut Ui) -> BoardResponse {
        let Self {
            view,
            board,
            on,
            sizes,
            ..
        } = self;
        view.show(ui, board, |ui, block| match block.kind.as_str() {
            "switch" => switch(ui, &block, on.entry(block.id.clone()).or_default()),
            "chart" => {
                let now = block.rect.size();
                let (last, count) = sizes.entry(block.id.clone()).or_insert((Vec2::ZERO, 0));
                if *last != now {
                    (*last, *count) = (now, *count + 1);
                }
                chart(ui, &block, *count);
            }
            "note" => {
                ui.label(&block.data.name);
            }
            _ => readout(ui, &block),
        })
    }

    /// The settings of a block: its name.
    fn ask_name(&mut self, ui: &Ui) -> Vec<Event> {
        let Some((id, name)) = &mut self.asked else {
            return Vec::new();
        };
        let mut is_open = true;
        let mut is_done = false;
        egui::Window::new("Settings of the block")
            .id(ui.scope_id().with("settings"))
            .collapsible(false)
            .resizable(false)
            .open(&mut is_open)
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    let label = ui.label("Name");
                    ui.text_edit_singleline(name).labelled_by(label.id);
                });
                is_done = ui
                    .primary_button("Apply", "Gives the block this name; Undo takes it back")
                    .clicked();
            });
        let change = Change::SetData {
            id: id.clone(),
            data: Data { name: name.clone() },
        };
        if is_done || !is_open {
            self.asked = None;
        }
        if is_done {
            self.view.change(ui, &mut self.board, &change)
        } else {
            Vec::new()
        }
    }
}

fn readout(ui: &mut Ui, block: &InBlock<'_, Data>) {
    let (value, unit) = match block.data.name.as_str() {
        "Voltage" => ("12.04", "V"),
        "Current" => ("1.318", "A"),
        "Temperature" => ("41.6", "°C"),
        _ => ("15.87", "W"),
    };
    ui.muted_label(&block.data.name);
    ui.horizontal(|ui| {
        ui.heading(value);
        ui.muted_label(unit);
    });
}

fn switch(ui: &mut Ui, block: &InBlock<'_, Data>, on: &mut bool) {
    ui.muted_label(&block.data.name);
    ui.check(on, if *on { "On" } else { "Off" })
        .on_hover_text("Turns the output on and off");
}

/// A wave over the whole block, with the size it was given.
fn chart(ui: &mut Ui, block: &InBlock<'_, Data>, count: u32) {
    let tokens = Tokens::of_ui(ui);
    ui.horizontal(|ui| {
        ui.muted_label(&block.data.name);
        ui.muted_label(format!(
            "{:.0} × {:.0} pt, size {count}",
            block.rect.width(),
            block.rect.height()
        ));
    });
    let rest = ui.available_rect_before_wrap();
    let points: Vec<_> = (0..=120_u8)
        .map(|i| {
            let x = f32::from(i) / 120.0;
            let y = 0.5 + 0.3 * (x * 19.0).sin() + 0.12 * (x * 61.0).sin();
            rest.min + vec2(x * rest.width(), y * rest.height())
        })
        .collect();
    let stroke = egui::Stroke::new(tokens.stroke.medium, tokens.colors.status.info.solid);
    ui.painter().line(points, stroke);
}

/// The page.
#[derive(Clone, Debug)]
pub struct Page {
    /// What is shown.
    pub shown: Shown,
    /// The bench on a grid.
    pub grid: Desk,
    /// The bench freely in points.
    pub free: Desk,
    /// A second board beside the first.
    pub second: Desk,
    /// The board that had to be put right.
    pub mended: Desk,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            shown: Shown::Grid,
            grid: Desk::new("grid", "Bench", grid()),
            free: Desk::new("free", "Free bench", free()),
            second: Desk::new("second", "Second bench", free()),
            mended: Desk::new("mended", "Bench from an older file", broken()),
        }
    }
}

impl Page {
    /// Draws the page.
    pub fn ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            Segmented::new(&mut self.shown)
                .id_salt("board-shown")
                .item(
                    Shown::Grid,
                    "Grid",
                    "Blocks on a grid of 24 columns; none lies over another",
                )
                .item(
                    Shown::Free,
                    "Free",
                    "Blocks anywhere in points, over each other too",
                )
                .item(
                    Shown::Two,
                    "Two boards",
                    "Each has its own mode, undo and picked block",
                )
                .item(
                    Shown::Mended,
                    "From an old file",
                    "A block of an unknown kind, and blocks that had to be moved",
                )
                .show(ui);
        });
        ui.add_space(4.0);
        match self.shown {
            Shown::Grid => self.grid.ui(ui),
            Shown::Free => self.free.ui(ui),
            Shown::Two => ui.columns_const(|[left, right]| {
                left.push_id("left", |ui| self.grid.ui(ui));
                right.push_id("right", |ui| self.second.ui(ui));
            }),
            Shown::Mended => {
                for repair in &self.mended.repairs {
                    ui.muted_label(repair_text(repair));
                }
                self.mended.ui(ui);
            }
        }
    }
}

impl crate::pages::Page for Page {
    fn ui(&mut self, ui: &mut Ui) {
        Page::ui(self, ui);
    }
}
