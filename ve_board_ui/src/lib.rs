//! The hand and the picture of a [`ve_board`] board in egui.
//!
//! [`BoardView`] draws an [`Editor`]'s board into the space it is given, and the app draws what is in each block through a
//! closure. Using and editing are two modes. In use every click goes to what is in the blocks and nothing moves. While
//! editing a block is dragged by any place of it and stretched by its sides and corners, by mouse or keyboard; its
//! neighbours glide aside before it is let go, exactly as they will stand after.
//!
//! ```no_run
//! # fn ui(ui: &mut egui::Ui, view: &mut ve_board_ui::BoardView, board: &mut ve_board_ui::Editor<String>) {
//! view.bar(ui, board);
//! let r = view.show(ui, board, |ui, block| {
//!     ui.label(block.data);
//! });
//! if let Some(id) = r.settings {
//!     // The gear of block `id`: ask the person, then `board.change(&Change::SetData { id, data })`.
//! }
//! for event in r.events {
//!     // What is different now: save the board.
//! }
//! # }
//! ```
//!
//! What costs nothing: only blocks in sight are drawn, and a board that is out of sight or at rest asks for no frame.
//! What is in a block is given its new size once, when a drag has ended and the block has come to rest.

ve_i18n::locales!();

mod bar;
mod hand;
mod look;
mod paint;
mod tools;
mod view;
mod words;

pub use look::Style;
pub use ve_board::{self, Editor};
pub use view::{BoardResponse, BoardView, Shown};
pub use words::repair_text;
