//! The limits of a report. The writer refuses what is over one, the reader stops at it while it unpacks.

/// Most bytes of the zip.
pub const ZIPPED_BYTES_MAX: usize = 4 << 20;

/// Most bytes of all entries together, unpacked.
pub const UNPACKED_BYTES_MAX: usize = 16 << 20;

/// Most parts.
pub const PARTS_MAX: usize = 32;

/// Most bytes of one part's text, as [`Body::text`](crate::Body::text) gives it.
pub const TEXT_BYTES_MAX: usize = 256 << 10;

/// Most lines or fields of one part: each costs memory of its own, however short it is.
pub const ROWS_MAX: usize = 8192;

/// Most bytes of a picture's PNG file.
pub const PNG_BYTES_MAX: usize = 1 << 20;

/// Most pixels of a picture.
pub const PNG_PIXELS_MAX: u64 = 2_400_000;

/// Most bytes of an app's own type in one part.
pub const OWN_BYTES_MAX: usize = 1 << 20;

/// Most bytes of an app's or a part's id.
pub const ID_BYTES_MAX: usize = 64;

/// Most bytes of a part's title.
pub const TITLE_BYTES_MAX: usize = 256;

/// Most bytes of an app's version and of its commit, each.
pub const VERSION_BYTES_MAX: usize = 64;

/// Most bytes of `manifest.ww`: room for [`PARTS_MAX`] of the longest ids and titles.
pub const MANIFEST_BYTES_MAX: usize = 32 << 10;

/// Most bytes of an issue's address, encoded.
pub const ISSUE_ADDRESS_BYTES_MAX: usize = 6 << 10;

const _: () = assert!(
    PARTS_MAX * (ID_BYTES_MAX + TITLE_BYTES_MAX + 16) + 3 * VERSION_BYTES_MAX + 64
        <= MANIFEST_BYTES_MAX,
    "the largest manifest fits its limit"
);
