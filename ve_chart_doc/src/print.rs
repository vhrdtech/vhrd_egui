//! A drawing as PNG and PDF, in pure Rust. The fonts come from the caller, so a picture is the same on every machine.

use std::fmt;
use std::sync::Arc;

use resvg::{tiny_skia, usvg};

use crate::document::Drawing;

/// The most dots of a PNG.
pub const DOTS_MAX: u32 = 64_000_000;

/// Fonts for the texts of a PNG or a PDF.
#[derive(Clone, Debug)]
pub struct Fonts {
    faces: Arc<usvg::fontdb::Database>,
    family: String,
}

/// Why a drawing could not be printed.
#[derive(Debug)]
#[non_exhaustive]
pub enum PrintError {
    /// None of the fonts given is one.
    NoFont,
    /// The PNG would have more than [`DOTS_MAX`] dots, or none.
    Dots,
    /// The picture could not be read back.
    Svg(usvg::Error),
    /// The PNG could not be written.
    Png(String),
    /// The PDF could not be written.
    Pdf(String),
}

impl fmt::Display for PrintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFont => write!(f, "no font to write the texts with"),
            Self::Dots => write!(f, "a picture without a dot, or of more than {DOTS_MAX}"),
            Self::Svg(e) => write!(f, "the picture: {e}"),
            Self::Png(e) => write!(f, "PNG: {e}"),
            Self::Pdf(e) => write!(f, "PDF: {e}"),
        }
    }
}

impl std::error::Error for PrintError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Svg(e) => Some(e),
            _ => None,
        }
    }
}

impl Fonts {
    /// The fonts in `files`, TrueType or OpenType. The first is the one for a face that is not among them.
    pub fn new(files: impl IntoIterator<Item = Vec<u8>>) -> Result<Self, PrintError> {
        let mut faces = usvg::fontdb::Database::new();
        files
            .into_iter()
            .for_each(|file| faces.load_font_data(file));
        let first = faces.faces().next().and_then(|f| f.families.first());
        let family = first.ok_or(PrintError::NoFont)?.0.clone();
        faces.set_sans_serif_family(&family);
        faces.set_serif_family(&family);
        faces.set_monospace_family(&family);
        Ok(Self {
            faces: Arc::new(faces),
            family,
        })
    }

    /// IBM Plex Sans, the font of the app.
    #[cfg(feature = "plex")]
    pub fn plex() -> Result<Self, PrintError> {
        Self::new([include_bytes!("../../ve_theme/fonts/IBMPlexSans-Regular.ttf").to_vec()])
    }

    fn read(&self, drawing: &Drawing) -> Result<usvg::Tree, PrintError> {
        let options = usvg::Options {
            fontdb: Arc::clone(&self.faces),
            font_family: self.family.clone(),
            ..usvg::Options::default()
        };
        usvg::Tree::from_str(&drawing.svg(), &options).map_err(PrintError::Svg)
    }
}

impl Drawing {
    /// It as PNG with `dots` to the inch.
    pub fn png(&self, dots: f32, fonts: &Fonts) -> Result<Vec<u8>, PrintError> {
        let tree = fonts.read(self)?;
        let sides = self.look.size_mm.map(|mm| (mm / 25.4 * dots).round());
        let is_in = sides.iter().all(|s| *s >= 1.0) && sides[0] * sides[1] <= DOTS_MAX as f32;
        if !is_in {
            return Err(PrintError::Dots);
        }
        let mut picture =
            tiny_skia::Pixmap::new(sides[0] as u32, sides[1] as u32).ok_or(PrintError::Dots)?;
        let size = tree.size();
        let grow =
            tiny_skia::Transform::from_scale(sides[0] / size.width(), sides[1] / size.height());
        resvg::render(&tree, grow, &mut picture.as_mut());
        picture
            .encode_png()
            .map_err(|e| PrintError::Png(e.to_string()))
    }

    /// It as a PDF of one page, as large as the picture, with its fonts in it.
    pub fn pdf(&self, fonts: &Fonts) -> Result<Vec<u8>, PrintError> {
        let tree = fonts.read(self)?;
        // usvg counts 96 to the inch
        let page = svg2pdf::PageOptions { dpi: 96.0 };
        svg2pdf::to_pdf(&tree, svg2pdf::ConversionOptions::default(), page)
            .map_err(|e| PrintError::Pdf(e.to_string()))
    }
}
