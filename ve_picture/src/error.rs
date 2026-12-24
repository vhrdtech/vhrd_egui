/// Why there is no picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureError {
    /// [`crate::ASKED_MAX`] pictures or questions are on their way already.
    Busy,
    /// The window drew no frame in [`crate::WAIT_SECS`]: it is hidden, minimised or closed.
    Late,
    /// Nothing of what was asked for is inside the window.
    Empty,
    /// The PNG stays over the limit, however small the picture is made.
    TooBig,
    /// The PNG could not be written.
    Encode,
}

impl std::fmt::Display for PictureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Busy => "too much is being asked of the app's windows at once",
            Self::Late => "the window drew no frame in time: it is hidden, minimised or closed",
            Self::Empty => "nothing of it is inside the window",
            Self::TooBig => "the picture does not fit the limit, however small it is made",
            Self::Encode => "the PNG could not be written",
        })
    }
}

impl std::error::Error for PictureError {}
