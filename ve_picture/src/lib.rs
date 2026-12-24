//! Pictures of an egui app, taken from its own frame, for an agent or a bug report.
//!
//! - [`take`] asks for a window's next frame, [`answer`] gives it as a [`Shot`]: the pixels with the widgets on
//!   them, by name and rectangle, from the accessibility tree. The desktop is never read.
//! - [`Shot::picture`] cuts the window, one [`Place`] of it (a tile, a part of one) or a lasso's shape out of it.
//!   Password fields are blanked, and what floats over a tile is blanked in the tile's picture.
//! - [`arm_lasso`] lets the person draw around anything in any window of the app; [`lasso_drawn`] gives the
//!   [`Outline`]. [`Mark`] keeps showing it faintly with its name.
//! - [`tell`]: a widget says while it draws where it is, what it [`Holds`] and, when [`ask_about`] asks for an area,
//!   what is in there. [`Shot::picture_without`] blanks by it.
//!
//! No OS clock, thread or file: it runs in the browser too.

mod blank;
mod camera;
mod context;
mod cut;
mod error;
mod lasso;
mod mark;
mod place;
mod shot;

pub use blank::Blank;
pub use camera::{ASKED_MAX, Ticket, WAIT_SECS, answer, take};
pub use context::{
    ANSWERS_MAX, Answer, Answers, COLUMNS_MAX, Cells, FIELDS_MAX, Holds, Question,
    REGION_POINTS_MAX, ROWS_MAX, Region, SPOTS_MAX, Told, ask_about, tell, told,
};
pub use cut::{Blanked, Picture, What, Why};
pub use error::PictureError;
pub use lasso::{MARGIN, Outline, POINTS_MAX, arm_lasso, cancel_lasso, lasso_armed, lasso_drawn};
pub use mark::Mark;
pub use place::Place;
pub use shot::{PARTS_MAX, Part, Shot, TEXT_MAX};
