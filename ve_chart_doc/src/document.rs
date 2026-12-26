//! The document itself, and what is made of it.

use std::rc::Rc;

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use ve_chart::{Canvas, Chart, Layout, Measure, PlainFont, Scene, Svg, Words};

use crate::axes::PaneAxes;
use crate::data::Data;
use crate::error::{DocError, FileError, Why, shown};
use crate::kinds::{KINDS, Kind};
use crate::look::{LookSet, PictureLook, Theme, tell_apart};
use crate::read::Read;
use crate::take::{
    Around, At, COLUMN_FIELDS, FieldSpec, Measured, Shape, Take, Text, check_fields, given, inputs,
};
use crate::tree::Tree;

/// The version of documents that this crate reads and describes.
pub const VERSION: u32 = 1;

/// Where the files that a document names come from. The crate itself opens none.
pub trait Sources {
    /// The text of the file `name`, whatever the caller lets a document read. It is asked for once per use; a file
    /// longer than [`FILE_BYTES_MAX`](crate::limits::FILE_BYTES_MAX) should be refused before it is read.
    fn text(&self, name: &str) -> Result<String, FileError>;
}

/// No files: a document has to bring its numbers itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoFiles;

impl Sources for NoFiles {
    fn text(&self, name: &str) -> Result<String, FileError> {
        let name = shown(name);
        Err(FileError(format!(
            "no files can be read here, so not `{name}`"
        )))
    }
}

inputs! {
    /// A chart.
    struct Head {
        /// The version of the document: 1.
        chart: f64;
        /// The kind of chart.
        kind: Text;
        /// What the chart shows, for its caption; it is not drawn into the picture.
        title: Option<Text>;
        /// Where the data come from, for the caption.
        source: Option<Origin>;
        /// The table that columns are looked for in by their names.
        data: Option<Data>;
        /// The inputs of the kind. A column left out is the one of its name in `data`.
        input: Option<InputOf>;
        /// What is changed on the axes.
        axes: Option<Vec<PaneAxes>>;
        /// How it looks.
        look: Option<LookSet>;
    }

    /// Where data come from.
    struct Origin {
        /// The recording or the file.
        recording: Option<Text>;
        /// Which part of it.
        span: Option<Text>;
        /// The window or the averaging they went through.
        window: Option<Text>;
        /// Anything else.
        note: Option<Text>;
    }
}

/// The inputs, which the kind reads itself.
#[derive(Debug)]
pub(crate) struct InputOf;

impl Take for InputOf {
    const SHAPE: Shape = Shape::Input;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        match tree {
            Tree::Object(_) => Ok(Self),
            _ => Err(at.wrong("an object", tree)),
        }
    }
}

/// A chart as a document: its kind, its inputs, its looks. It is written back as it was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    tree: Tree,
}

impl Serialize for Document {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.tree.serialize(to)
    }
}

impl Document {
    /// Reads a document of JSON and checks its version, its kind and the names of its fields. The inputs are read by
    /// [`Self::make`].
    pub fn read(json: &str) -> Result<Self, DocError> {
        let tree = Tree::read(json)?;
        let around = Around::new(&NoFiles);
        let at = At::root("", &around);
        if !matches!(tree, Tree::Object(_)) {
            return Err(at.wrong("an object", &tree));
        }
        let version = at.field("chart", "");
        let version = given(tree.get("chart"), &version).and_then(|v| f64::take(v, &version))?;
        check_version(version, &at)?;
        check_fields(&tree, Head::FIELDS, &at)?;
        let kind = at.field("kind", "");
        given(tree.get("kind"), &kind)
            .and_then(|v| Text::take(v, &kind))
            .and_then(|name| named(&name, &at))?;
        Ok(Self { tree })
    }

    /// Makes the chart. `sources` gives the files that the document names.
    pub fn make(&self, sources: &dyn Sources) -> Result<Made, DocError> {
        let mut around = Around::new(sources);
        let (head, kind, table) = {
            let at = At::root("", &around);
            let mut head = Head::take(&self.tree, &at)?;
            let table = head.data.take().map(|d| d.read(&at.field("data", "")));
            check_version(head.chart, &at)?;
            let kind = named(&head.kind, &at)?;
            (head, kind, table.transpose()?)
        };
        if let Some((table, style)) = table {
            (around.data, around.style) = (Some(Rc::new(table)), style);
        }
        let empty = Tree::Object(Vec::new());
        let input = head.input.and_then(|InputOf| self.tree.get("input"));
        let (mut chart, read) = (kind.make)(input.unwrap_or(&empty), &At::root("input", &around))?;
        let root = At::root("", &around);
        let axes = root.field("axes", "");
        for (i, set) in head.axes.into_iter().flatten().enumerate() {
            set.apply(&mut chart, &axes.entry(i))?;
        }
        let notes = chart.notes.clone();
        let look = match head.look {
            Some(set) => {
                chart.fine_lines = set.fine_lines.unwrap_or(chart.fine_lines);
                if set.notes == Some(false) {
                    chart.notes.clear();
                }
                set.look(kind.size)?
            }
            None => PictureLook::of_size(kind.size),
        };
        let title = head.title.map(|t| t.0).unwrap_or_default();
        Ok(Made {
            kind,
            caption: caption(&title, head.source),
            title,
            read,
            notes,
            assumed: around.assumed.take(),
            look,
            chart,
        })
    }
}

fn check_version(version: f64, at: &At<'_>) -> Result<(), DocError> {
    if version == f64::from(VERSION) {
        return Ok(());
    }
    Err(at.field("chart", "").fail(Why::Version(version)))
}

/// The kind called `name`.
fn named(name: &Text, at: &At<'_>) -> Result<&'static Kind, DocError> {
    Kind::named(&name.0).ok_or_else(|| {
        at.field("kind", "").fail(Why::Unknown {
            got: shown(&name.0),
            known: KINDS.iter().map(|k| k.name.to_owned()).collect(),
        })
    })
}

fn caption(title: &str, source: Option<Origin>) -> String {
    let source = source.map(|s| [s.recording, s.span, s.window, s.note]);
    let parts = source.into_iter().flatten().flatten().map(|t| t.0);
    let source = parts.collect::<Vec<_>>().join(", ");
    let sentences = [title.to_owned(), source].into_iter();
    let ended = sentences.filter(|s| !s.is_empty()).map(|s| {
        let end = if s.ends_with(['.', '?', '!']) {
            ""
        } else {
            "."
        };
        format!("{s}{end}")
    });
    ended.collect::<Vec<_>>().join(" ")
}

/// A chart made from a document, before it is drawn.
#[derive(Debug)]
#[non_exhaustive]
pub struct Made {
    /// Its kind.
    pub kind: &'static Kind,
    /// Its title.
    pub title: String,
    /// The title and where the data come from, for under the picture.
    pub caption: String,
    /// What was read from the data.
    pub read: Read,
    /// What was read in sentences, as they stand under the chart or in a caption.
    pub notes: Vec<String>,
    /// What the document left open, and what was taken for it.
    pub assumed: Vec<String>,
    /// How the document wants it to look.
    pub look: PictureLook,
    /// The chart.
    pub chart: Chart,
}

impl Made {
    /// Draws it as the document wants it, for a font as wide as common sans-serif ones.
    pub fn draw(&self) -> Result<Drawing, DocError> {
        self.draw_as(&self.look, &PlainFont)
    }

    /// Draws it in another look, or in a font that `measure` knows.
    pub fn draw_as(&self, look: &PictureLook, measure: &dyn Measure) -> Result<Drawing, DocError> {
        /// The font that the core's lines and gaps are made for.
        const FONT: f32 = 12.0;
        /// The dots of a point of print, to which data are reduced: 300 to the inch.
        const DOTS: f32 = 300.0 / 72.0;
        look.check()?;
        // Laid out at the font of the screen and then shrunk as a whole: all stays in proportion.
        let grow = FONT / look.font_pt;
        let words = Words::default();
        let mut canvas = Canvas::new(look.size_mm.map(|mm| mm * 72.0 / 25.4 * grow), &words);
        canvas.pixels = (DOTS / grow).max(1.0);
        canvas.measure = measure;
        let mut layout = Layout::new();
        let told_apart;
        let chart = if look.theme == Theme::Paper {
            let mut chart = self.chart.clone();
            tell_apart(&mut chart);
            told_apart = chart;
            &told_apart
        } else {
            &self.chart
        };
        let scene = layout.update(chart, &canvas);
        let scene = scene.map_err(|e| DocError::new("", Why::Kind(e.into())))?;
        Ok(Drawing {
            scene: scene.clone(),
            look: look.clone(),
            title: self.title.clone(),
            description: ve_chart::describe(&self.chart),
        })
    }
}

/// A picture of a chart.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Drawing {
    /// Its shapes, in units of a twelfth of the font: [`Self::point_mm`] tells how large one is.
    pub scene: Scene,
    /// How it looks.
    pub look: PictureLook,
    /// Its title.
    pub title: String,
    /// The chart in words: its axes, and what each layer is and reaches.
    pub description: String,
}

impl Drawing {
    /// How many millimetres a point of the scene is.
    pub fn point_mm(&self) -> f32 {
        self.look.font_pt / 12.0 * 25.4 / 72.0
    }

    /// How many names had no room.
    pub fn names_left_out(&self) -> usize {
        self.scene.left_out().len()
    }

    /// It as SVG, as large as it is printed.
    pub fn svg(&self) -> String {
        self.written(true)
    }

    /// It as SVG without its texts, for a caller that sets [`Scene::texts`] itself.
    pub fn svg_without_texts(&self) -> String {
        self.written(false)
    }

    fn written(&self, has_texts: bool) -> String {
        let palette = self.look.palette();
        let mut svg = Svg::new(&palette, &self.title)
            .size_mm(self.look.size_mm)
            .line_width(self.look.line_width());
        if let Some(face) = &self.look.face {
            svg = svg.fonts(face);
        }
        svg.has_texts = has_texts;
        svg.write(&self.scene)
    }
}

/// All that a document can say: its fields, those of a column, and every kind with its inputs and an example. It
/// serializes to one object.
#[derive(Clone, Copy, Debug, Default)]
pub struct Schema;

impl Serialize for Schema {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        /// The two types that are more than JSON says.
        #[derive(Serialize)]
        struct Types {
            column: Column,
            #[serde(rename = "measured column")]
            measured: Column,
            length: &'static str,
            number: &'static str,
        }
        #[derive(Serialize)]
        struct Column {
            text: &'static str,
            fields: &'static [FieldSpec],
        }
        let types = Types {
            column: Column {
                text: "a list of numbers, null for a missing one; or the name of a column of `data`; or an object",
                fields: COLUMN_FIELDS,
            },
            measured: Column {
                text: "a column, or an object that also says what its numbers count",
                fields: Measured::FIELDS,
            },
            length: "a text with a unit: `80 mm`, `3.5 in`, `9 pt`",
            number: "a number in the unit of the field, or a text with another unit: `3.3 kHz`",
        };
        let mut out = to.serialize_map(None)?;
        out.serialize_entry("chart", &VERSION)?;
        out.serialize_entry("document", Head::FIELDS)?;
        out.serialize_entry("types", &types)?;
        out.serialize_entry("kinds", KINDS)?;
        out.end()
    }
}

/// Every kind that a document can name.
pub fn kinds() -> &'static [Kind] {
    KINDS
}
