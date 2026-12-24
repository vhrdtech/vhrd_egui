//! The entries of the zip and what `manifest.ww` and a part's rows hold, in shrink_wrap's wire format.
//!
//! A field can be added at the end with a `#[default = ..]`: an older reader skips it. Anything it must not skip
//! raises [`FORMAT_VERSION`](crate::FORMAT_VERSION).

use shrink_wrap::prelude::*;

use crate::Kind;
use crate::limits::{OWN_BYTES_MAX, PNG_BYTES_MAX, ROWS_MAX, TEXT_BYTES_MAX};

/// The first entry.
pub(crate) const MANIFEST: &str = "manifest.ww";

/// The second entry, for people without the app; the reader skips it.
pub(crate) const REPORT: &str = "report.md";

/// Most bytes of a part's rows: their text, and the lengths of at most two strings and a field each.
const ROWS_BYTES_MAX: usize = TEXT_BYTES_MAX + 16 * ROWS_MAX;

/// The start of every manifest, of any version.
#[derive_shrink_wrap(borrowed, derive(Debug))]
pub(crate) struct Head {
    pub format: u16,
}

/// `manifest.ww`.
#[derive_shrink_wrap(borrowed, owned, derive(Debug))]
pub(crate) struct Manifest<'i> {
    pub format: u16,
    pub app_id: &'i str,
    pub app_version: &'i str,
    pub app_commit: &'i str,
    /// Seconds since 1970, UTC.
    pub time: u64,
    pub parts: RefVec<'i, PartHead<'i>>,
}

/// A part without its body, whose entries follow from its place and its shape.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone))]
pub(crate) struct PartHead<'i> {
    pub id: &'i str,
    pub title: &'i str,
    pub kind: WireKind,
    pub shape: Shape,
}

/// [`Kind`] on the wire.
#[derive_shrink_wrap(borrowed, owned, ww_repr = u8, no_future_version, derive(Debug, Clone, Copy))]
pub(crate) enum WireKind {
    Plain,
    Recorded,
    Terminal,
}

/// Which [`Body`](crate::Body) a part has.
#[derive_shrink_wrap(borrowed, owned, ww_repr = u8, no_future_version, derive(Debug, Clone, Copy))]
pub(crate) enum Shape {
    Text,
    Lines,
    Fields,
    Png,
    Own,
}

/// The entry of a part with [`Shape::Lines`].
#[derive_shrink_wrap(borrowed, owned, derive(Debug))]
pub(crate) struct Lines<'i> {
    pub lines: RefVec<'i, &'i str>,
}

/// The entry of a part with [`Shape::Fields`].
#[derive_shrink_wrap(borrowed, owned, derive(Debug))]
pub(crate) struct Fields<'i> {
    pub fields: RefVec<'i, WireField<'i>>,
}

/// [`Field`](crate::Field) on the wire.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone))]
pub(crate) struct WireField<'i> {
    pub name: &'i str,
    pub value: &'i str,
}

/// One kind of entry a part can have: the end of its name and its limit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Entry {
    ending: &'static str,
    pub bytes_max: usize,
}

impl Entry {
    pub const TEXT: Self = Self {
        ending: "txt",
        bytes_max: TEXT_BYTES_MAX,
    };
    pub const ROWS: Self = Self {
        ending: "ww",
        bytes_max: ROWS_BYTES_MAX,
    };
    pub const PNG: Self = Self {
        ending: "png",
        bytes_max: PNG_BYTES_MAX,
    };
    pub const OWN: Self = Self {
        ending: "bin",
        bytes_max: OWN_BYTES_MAX,
    };

    /// The only name this entry may have for the part at `index` in the file.
    pub fn name(self, index: usize) -> String {
        format!("parts/{index:02}.{}", self.ending)
    }
}

impl From<Kind> for WireKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Plain => Self::Plain,
            Kind::Recorded => Self::Recorded,
            Kind::Terminal => Self::Terminal,
        }
    }
}

impl From<WireKind> for Kind {
    fn from(kind: WireKind) -> Self {
        match kind {
            WireKind::Plain => Self::Plain,
            WireKind::Recorded => Self::Recorded,
            WireKind::Terminal => Self::Terminal,
        }
    }
}

#[cfg(test)]
mod tests {
    use shrink_wrap::prelude::*;

    use super::{Head, Manifest, PartHeadOwned, Shape, WireKind};

    /// [`Manifest`] of a later release: one field more.
    #[derive_shrink_wrap(owned, derive(Debug))]
    struct LaterOwned {
        format: u16,
        app_id: String,
        app_version: String,
        app_commit: String,
        time: u64,
        parts: Vec<PartHeadOwned>,
        host: String,
    }

    #[test]
    fn a_field_added_later_is_skipped() {
        let later = LaterOwned {
            format: 1,
            app_id: "app".to_owned(),
            app_version: "2.0.0".to_owned(),
            app_commit: "a1b2c3d".to_owned(),
            time: 7,
            parts: vec![PartHeadOwned {
                id: "log".to_owned(),
                title: "Log".to_owned(),
                kind: WireKind::Plain,
                shape: Shape::Text,
            }],
            host: "new".to_owned(),
        };
        let bytes = later.to_ww_bytes_owned().expect("it encodes");
        assert_eq!(Head::from_ww_bytes(&bytes).expect("a head").format, 1);
        let manifest = Manifest::from_ww_bytes(&bytes).expect("a manifest");
        assert_eq!((manifest.app_id, manifest.time), ("app", 7));
        let ids: Vec<&str> = manifest
            .parts
            .iter()
            .map(|part| part.expect("a part").id)
            .collect();
        assert_eq!(ids, ["log"]);
    }
}
