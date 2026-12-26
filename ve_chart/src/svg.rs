//! A scene as SVG: the same shapes a painter gets, with the colours of a palette.

use std::fmt::{self, Write as _};

use crate::chart::Symbol;
use crate::data::GapWhy;
use crate::palette::{Palette, Rgb};
use crate::place::Rect;
use crate::scene::{Form, Part, Run, Scene, Shape, Stroke, Text};

/// The faces a reader looks for; the text keeps its measured width in any of them.
const FONTS: &str = "IBM Plex Sans, Helvetica, Arial, sans-serif";

/// A number with two decimals at most.
struct Short(f32);

impl fmt::Display for Short {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // whole hundredths, written digit by digit: the same text on every target
        let all = (f64::from(self.0) * 100.0).round() as i64;
        let (whole, part) = (all.abs() / 100, all.abs() % 100);
        let sign = if all < 0 { "-" } else { "" };
        match part {
            0 => write!(f, "{sign}{whole}"),
            _ if part % 10 == 0 => write!(f, "{sign}{whole}.{}", part / 10),
            _ => write!(f, "{sign}{whole}.{part:02}"),
        }
    }
}

struct Hex(Rgb);

impl fmt::Display for Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "#{r:02x}{g:02x}{b:02x}")
    }
}

/// Text between tags or in an attribute. Characters that XML does not have are left out.
struct Escaped<'a>(&'a str);

impl fmt::Display for Escaped<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for c in self.0.chars() {
            match c {
                '&' => f.write_str("&amp;")?,
                '<' => f.write_str("&lt;")?,
                '>' => f.write_str("&gt;")?,
                '"' => f.write_str("&quot;")?,
                c if (c.is_control() && c != '\n' && c != '\t')
                    || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
                c => f.write_char(c)?,
            }
        }
        Ok(())
    }
}

/// `scene` as an SVG document, `title` for a reader who cannot see it.
pub fn svg(scene: &Scene, palette: &Palette, title: &str) -> String {
    let mut out = String::new();
    // Writing into a `String` cannot fail.
    let _ = write(&mut out, scene, palette, title);
    out
}

fn write(out: &mut String, scene: &Scene, palette: &Palette, title: &str) -> fmt::Result {
    let [w, h] = scene.size().map(Short);
    writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"{FONTS}\" role=\"img\">"
    )?;
    writeln!(out, "<title>{}</title>", Escaped(title))?;
    writeln!(out, "<defs>")?;
    for (at, pane) in scene.panes().iter().enumerate() {
        write!(out, "<clipPath id=\"p{at}\">")?;
        rect(out, &pane.rect, "")?;
        writeln!(out, "</clipPath>")?;
    }
    // one pattern for each reason of a gap, told apart without a colour
    for (id, path) in [
        ("nr", "M0 6L6 0"),
        ("nt", "M0 6L6 0M0 0L6 6"),
        ("lo", "M1 3H2"),
    ] {
        writeln!(
            out,
            "<pattern id=\"{id}\" width=\"6\" height=\"6\" patternUnits=\"userSpaceOnUse\"><path d=\"{path}\" stroke=\"{}\" fill=\"none\"/></pattern>",
            Hex(palette.quiet)
        )?;
    }
    writeln!(out, "</defs>")?;
    writeln!(
        out,
        "<rect width=\"{w}\" height=\"{h}\" fill=\"{}\"/>",
        Hex(palette.ground)
    )?;
    write_shapes(out, scene, palette)?;
    writeln!(out, "</svg>")
}

/// The shapes, those of layers cut at their pane.
fn write_shapes(out: &mut String, scene: &Scene, palette: &Palette) -> fmt::Result {
    let mut clipped = None;
    for shape in scene.shapes() {
        let clip = matches!(shape.part, Part::Layer(_)).then_some(shape.pane);
        if clip != clipped {
            if clipped.is_some() {
                writeln!(out, "</g>")?;
            }
            if let Some(pane) = clip {
                writeln!(out, "<g clip-path=\"url(#p{pane})\">")?;
            }
            clipped = clip;
        }
        write_shape(out, scene, palette, shape)?;
    }
    if clipped.is_some() {
        writeln!(out, "</g>")?;
    }
    Ok(())
}

// spirit-level: allow(function-complexity) one flat arm a form, most of the count is `?` after a write
fn write_shape(out: &mut String, scene: &Scene, palette: &Palette, shape: &Shape) -> fmt::Result {
    match &shape.form {
        Form::Line { points, stroke } => {
            write!(out, "<path d=\"")?;
            path(out, scene.points(*points).iter())?;
            write_stroke(out, palette, stroke)
        }
        Form::Segments { points, stroke } => {
            write!(out, "<path d=\"")?;
            for pair in scene.points(*points).as_chunks::<2>().0 {
                path(out, pair.iter())?;
            }
            write_stroke(out, palette, stroke)
        }
        Form::Strip {
            points,
            ink,
            strength,
        } => {
            let pairs = scene.points(*points);
            write!(out, "<path d=\"")?;
            path(
                out,
                pairs
                    .iter()
                    .step_by(2)
                    .chain(pairs.iter().skip(1).step_by(2).rev()),
            )?;
            writeln!(
                out,
                "Z\" fill=\"{}\" fill-opacity=\"{}\"/>",
                Hex(palette.of(*ink)),
                Short(*strength)
            )
        }
        Form::Fill {
            points,
            ink,
            strength,
        } => {
            write!(out, "<path d=\"")?;
            path(out, scene.points(*points).iter())?;
            writeln!(
                out,
                "Z\" fill-rule=\"evenodd\" fill=\"{}\" fill-opacity=\"{}\"/>",
                Hex(palette.of(*ink)),
                Short(*strength)
            )
        }
        Form::Rects {
            points,
            ink,
            strength,
        } => {
            write!(out, "<path d=\"")?;
            for [a, b] in scene.points(*points).as_chunks::<2>().0 {
                write!(
                    out,
                    "M{} {}H{}V{}H{}Z",
                    Short(a[0]),
                    Short(a[1]),
                    Short(b[0]),
                    Short(b[1]),
                    Short(a[0])
                )?;
            }
            writeln!(
                out,
                "\" fill=\"{}\" fill-opacity=\"{}\"/>",
                Hex(palette.of(*ink)),
                Short(*strength)
            )
        }
        Form::Symbols {
            points,
            symbol,
            size,
            ink,
        } => write_symbols(
            out,
            scene.points(*points),
            (*symbol, *size),
            palette.of(*ink),
        ),
        Form::Hatch { rect: at, why } => {
            let id = match why {
                GapWhy::NotRecorded => "nr",
                GapWhy::NotTrusted => "nt",
                GapWhy::LeftOut => "lo",
            };
            rect(out, at, &format!(" fill=\"url(#{id})\" opacity=\"0.6\""))?;
            writeln!(out)
        }
        Form::Raster {
            rect: at,
            size,
            bytes,
        } => write_raster(out, scene, palette, (at, *size, *bytes)),
        Form::Text(text) => write_text(out, scene, palette, text),
    }
}

fn path<'a>(out: &mut String, points: impl Iterator<Item = &'a [f32; 2]>) -> fmt::Result {
    for (i, [x, y]) in points.enumerate() {
        let mark = if i == 0 { 'M' } else { 'L' };
        write!(out, "{mark}{} {}", Short(*x), Short(*y))?;
    }
    Ok(())
}

fn rect(out: &mut String, at: &Rect, more: &str) -> fmt::Result {
    let [w, h] = at.size().map(Short);
    let [x, y] = at.min.map(Short);
    write!(
        out,
        "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\"{more}/>"
    )
}

fn write_stroke(out: &mut String, palette: &Palette, stroke: &Stroke) -> fmt::Result {
    write!(
        out,
        "\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"",
        Hex(palette.of(stroke.ink)),
        Short(stroke.width)
    )?;
    let dashes = stroke.dash.pattern();
    if !dashes.is_empty() {
        write!(out, " stroke-dasharray=\"")?;
        for (i, dash) in dashes.iter().enumerate() {
            let space = if i == 0 { "" } else { " " };
            write!(out, "{space}{}", Short(dash * stroke.width))?;
        }
        write!(out, "\"")?;
    }
    writeln!(out, "/>")
}

fn write_symbols(
    out: &mut String,
    points: &[[f32; 2]],
    (symbol, size): (Symbol, f32),
    colour: Rgb,
) -> fmt::Result {
    let is_open = matches!(symbol, Symbol::Plus | Symbol::Cross | Symbol::Ring);
    write!(out, "<path d=\"")?;
    for at in points {
        write_symbol(out, *at, symbol, size / 2.0)?;
    }
    let colour = Hex(colour);
    if is_open {
        writeln!(
            out,
            "\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"1.3\"/>"
        )
    } else {
        writeln!(out, "\" fill=\"{colour}\"/>")
    }
}

/// One symbol about `x` and `y`, `r` from its middle to its side.
fn write_symbol(out: &mut String, [x, y]: [f32; 2], symbol: Symbol, r: f32) -> fmt::Result {
    let to = |corners: &[[f32; 2]]| -> Vec<[f32; 2]> {
        corners
            .iter()
            .map(|[dx, dy]| [x + dx * r, y + dy * r])
            .collect()
    };
    let (lines, end): (&[&[[f32; 2]]], &str) = match symbol {
        Symbol::Dot | Symbol::Ring => {
            let (d, half) = (Short(r * 2.0), Short(r));
            let (left, y) = (Short(x - r), Short(y));
            return write!(
                out,
                "M{left} {y}a{half} {half} 0 1 0 {d} 0a{half} {half} 0 1 0 -{d} 0Z"
            );
        }
        Symbol::Square => (
            &[&[[-0.9, -0.9], [0.9, -0.9], [0.9, 0.9], [-0.9, 0.9]]],
            "Z",
        ),
        Symbol::Triangle => (&[&[[0.0, -1.1], [1.1, 0.9], [-1.1, 0.9]]], "Z"),
        Symbol::Diamond => (&[&[[0.0, -1.2], [1.2, 0.0], [0.0, 1.2], [-1.2, 0.0]]], "Z"),
        Symbol::Plus => (
            &[&[[-1.1, 0.0], [1.1, 0.0]], &[[0.0, -1.1], [0.0, 1.1]]],
            "",
        ),
        Symbol::Cross => (
            &[&[[-0.9, -0.9], [0.9, 0.9]], &[[-0.9, 0.9], [0.9, -0.9]]],
            "",
        ),
    };
    for line in lines {
        path(out, to(line).iter())?;
    }
    out.write_str(end)
}

/// A raster as rows of rectangles, each as long as its colour stays.
fn write_raster(
    out: &mut String,
    scene: &Scene,
    palette: &Palette,
    (at, size, bytes): (&Rect, [u32; 2], Run),
) -> fmt::Result {
    let [w, h] = at.size();
    writeln!(
        out,
        "<svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" preserveAspectRatio=\"none\" shape-rendering=\"crispEdges\">",
        Short(at.min[0]),
        Short(at.min[1]),
        Short(w),
        Short(h),
        size[0],
        size[1]
    )?;
    let rows = scene.bytes(bytes).chunks_exact((size[0] as usize).max(1));
    let mut rows = rows.enumerate().peekable();
    while let Some((y, row)) = rows.next() {
        let mut high = 1;
        while rows.next_if(|(_, next)| *next == row).is_some() {
            high += 1;
        }
        let mut x = 0;
        for part in row.chunk_by(|a, b| a == b) {
            if part[0] != 0 {
                let colour = Hex(palette.heat_at(part[0]));
                write!(
                    out,
                    "<path d=\"M{x} {y}h{}v{high}H{x}z\" fill=\"{colour}\"/>",
                    part.len()
                )?;
            }
            x += part.len();
        }
        writeln!(out)?;
    }
    writeln!(out, "</svg>")
}

fn write_text(out: &mut String, scene: &Scene, palette: &Palette, text: &Text) -> fmt::Result {
    let words = scene.text(text.run);
    if words.is_empty() {
        return Ok(());
    }
    let left = text.at[0] - text.width / 2.0;
    // the middle of the figures is 0.35 of the size over their base line
    let base = text.at[1] + text.size * 0.35;
    write!(
        out,
        "<text x=\"{}\" y=\"{}\" font-size=\"{}\" textLength=\"{}\" lengthAdjust=\"spacingAndGlyphs\" fill=\"{}\"",
        Short(left),
        Short(base),
        Short(text.size),
        Short(text.width),
        Hex(palette.of(text.ink))
    )?;
    if text.halo {
        let ground = Hex(palette.ground);
        write!(
            out,
            " stroke=\"{ground}\" stroke-width=\"3\" stroke-linejoin=\"round\" paint-order=\"stroke\""
        )?;
    }
    writeln!(out, ">{}</text>", Escaped(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short_and_text_is_escaped() {
        assert_eq!(Short(1.0).to_string(), "1");
        assert_eq!(Short(-0.004).to_string(), "0");
        assert_eq!(Short(-2.5).to_string(), "-2.5");
        assert_eq!(Short(3.049).to_string(), "3.05");
        assert_eq!(
            Escaped("a<b & \"c\"\u{1}").to_string(),
            "a&lt;b &amp; &quot;c&quot;"
        );
    }
}
