#![doc = include_str!("../README.md")]

mod fonts;
#[cfg(target_arch = "wasm32")]
mod plugin;

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use ve_chart_doc::{Document, FileError, Made, Read, Schema, Sources};

pub use fonts::{LetterError, Letters};

/// The files that a page gives to a document: a page reads them itself, as a plugin cannot.
#[derive(Clone, Debug, Default)]
pub struct Files(BTreeMap<String, String>);

impl Files {
    /// Reads `{"loop.csv": "its text"}`.
    pub fn read(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json).map(Self)
    }
}

impl Sources for Files {
    fn text(&self, name: &str) -> Result<String, FileError> {
        self.0.get(name).cloned().ok_or_else(|| {
            FileError(format!(
                "the page has not given it: files: (\"{name}\": read(\"{name}\"))"
            ))
        })
    }
}

/// Why a page gets no chart, in one line that Typst shows.
#[derive(Debug)]
pub enum PageError {
    /// The document.
    Document(ve_chart_doc::DocError),
    /// The widths of the letters.
    Letters(LetterError),
    /// The files.
    Files(serde_json::Error),
    /// The answer could not be written.
    Answer(serde_json::Error),
}

impl std::fmt::Display for PageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Document(e) => write!(f, "{e}"),
            Self::Letters(e) => write!(f, "the widths of the letters: {e}"),
            Self::Files(e) => write!(f, "files: {e}"),
            Self::Answer(e) => write!(f, "the answer: {e}"),
        }
    }
}

impl std::error::Error for PageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Document(e) => Some(e),
            Self::Letters(e) => Some(e),
            Self::Files(e) | Self::Answer(e) => Some(e),
        }
    }
}

impl From<ve_chart_doc::DocError> for PageError {
    fn from(e: ve_chart_doc::DocError) -> Self {
        Self::Document(e)
    }
}

/// A chart for a page: its picture without texts, and the texts that the page sets in its own font.
#[derive(Serialize)]
struct Picture {
    svg: String,
    width_mm: f32,
    height_mm: f32,
    /// The colour of the ground, `#ffffff`.
    ground: String,
    /// The chart in words, for a reader that cannot see it.
    description: String,
    texts: Vec<Label>,
}

/// A text of a picture. Its sizes are in points of print.
#[derive(Serialize)]
struct Label {
    /// Its middle.
    x: f32,
    /// Its baseline.
    y: f32,
    size: f32,
    text: String,
    colour: String,
    /// Whether marks may lie under it, so that it needs an edge of the ground's colour.
    halo: bool,
}

/// What a page can say about a chart.
#[derive(Serialize)]
struct Answer<'a> {
    kind: &'static str,
    title: &'a str,
    caption: &'a str,
    /// What was read, in lines.
    text: String,
    #[serde(flatten)]
    read: &'a Read,
    notes: &'a [String],
    assumed: &'a [String],
}

fn made(document: &str, files: &str) -> Result<Made, PageError> {
    let files = Files::read(files).map_err(PageError::Files)?;
    Ok(Document::read(document)?.make(&files)?)
}

fn json(value: &impl Serialize) -> Result<Vec<u8>, PageError> {
    serde_json::to_vec(value).map_err(PageError::Answer)
}

/// Every character that a chart of `document` may write, once: the page measures them in its font.
pub fn letters(document: &str) -> String {
    /// What charts write beside the words of their data: numbers, units, signs.
    const ALWAYS: &str = "−±×·°µΩθφΔσχλαβγ²³⁻¹⁴⁵⁶⁷⁸⁹⁰₀₁₂…–%‰∞≤≥≈√∥πÅ′″\u{2009}\u{2007}\u{a0}";
    let ascii = (' '..='~').collect::<BTreeSet<_>>();
    let all = document.chars().chain(ALWAYS.chars());
    let all = all.filter(|c| !c.is_control()).collect::<BTreeSet<_>>();
    ascii.union(&all).collect()
}

/// Draws `document` for a page. `letters` are the widths of the page's font, `files` the files it gives; the answer
/// is JSON.
pub fn draw(document: &str, letters: &str, files: &str) -> Result<Vec<u8>, PageError> {
    let made = made(document, files)?;
    let letters = Letters::read(letters).map_err(PageError::Letters)?;
    let drawing = made.draw_as(&made.look, &letters)?;
    let palette = drawing.look.palette();
    let point = drawing.look.font_pt / 12.0;
    let label = |text: &ve_chart::Text| Label {
        x: text.at[0] * point,
        // as SVG sets it: the middle of the digits at the middle of the text
        y: (text.at[1] + text.size * 0.35) * point,
        size: text.size * point,
        text: drawing.scene.text(text.run).to_owned(),
        colour: hex(palette.of(text.ink)),
        halo: text.halo,
    };
    let [width_mm, height_mm] = drawing.look.size_mm;
    json(&Picture {
        width_mm,
        height_mm,
        ground: hex(palette.ground),
        texts: drawing.scene.texts().map(|(_, text)| label(text)).collect(),
        svg: drawing.svg_without_texts(),
        description: drawing.description,
    })
}

/// What was read from the data of `document`, and what was assumed, as JSON.
pub fn answer(document: &str, files: &str) -> Result<Vec<u8>, PageError> {
    let made = made(document, files)?;
    json(&Answer {
        kind: made.kind.name,
        title: &made.title,
        caption: &made.caption,
        text: made.read.text(),
        read: &made.read,
        notes: &made.notes,
        assumed: &made.assumed,
    })
}

/// All that a document can say, as JSON.
pub fn schema() -> Result<Vec<u8>, PageError> {
    json(&Schema)
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}
