//! Pictures of an egui app, taken from its own frame, for an agent or a bug report.
//!
//! - [`take`] asks for a window's next frame, [`answer`] gives it as a [`Shot`]: the pixels with the widgets on
//!   them, by name and rectangle, from the accessibility tree. The desktop is never read.
//! - [`Shot::picture`] cuts the window, one [`Place`] of it (a tile, a part of one) or a drawn shape out of it.
//!   Password fields are blanked, and what floats over a tile is blanked in the tile's picture.
//! - [`reel`] films a window: every frame it draws, read with [`next_frame`] on any thread.
//! - [`arm_tool`] lets the person draw a rectangle, a lasso or a stroke over any window of the app; [`tool_ended`]
//!   gives the [`Outline`] or the tool back. [`beside`] places its menu, [`Mark`] keeps showing it faintly with its
//!   name. An app with a context per window shares one [`Drawing`].
//! - [`tell`]: a widget says while it draws where it is, what it [`Holds`] and, when [`ask_about`] asks for an area,
//!   what is in there. [`Shot::picture_without`] blanks by it.
//!
//! No OS clock, thread or file: it runs in the browser too.

mod beside;
mod blank;
mod camera;
mod context;
mod cut;
mod drawing;
mod error;
mod mark;
mod outline;
mod owner;
mod place;
mod reel;
mod shot;

pub use beside::{GAP, beside};
pub use blank::Blank;
pub use camera::{ASKED_MAX, Ticket, WAIT_SECS, answer, take};
pub use context::{
    ANSWERS_MAX, Answer, Answers, COLUMNS_MAX, Cells, FIELDS_MAX, Holds, Question,
    REGION_POINTS_MAX, ROWS_MAX, Region, SPOTS_MAX, Told, ask_about, tell, told,
};
pub use cut::{Blanked, Picture, What, Why};
pub use drawing::{
    Arm, Drawing, Drawn, Ended, FOCUS_GRACE_SECS, GivenBack, Reason, arm_tool, armed_tool,
    give_tool_back, tool_ended,
};
pub use error::PictureError;
pub use mark::Mark;
pub use outline::{DRAG_MIN, MARGIN, Outline, POINTS_MAX, SIDE_MIN, Tool};
pub use owner::FloatsOf;
pub use place::Place;
pub use reel::{REEL_FRAMES_MAX, REELS_MAX, Reel, ReelFrame, end_reel, next_frame, reel};
pub use shot::{Float, PARTS_MAX, Part, Shot, TEXT_MAX};
