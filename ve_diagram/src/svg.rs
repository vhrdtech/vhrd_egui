//! The picture as an SVG file (DIAG-4).

use std::fmt::Write as _;

use egui::{Color32, Pos2, Rect};

use crate::boxes::Font;
use crate::picture::{Align, Picture, Round, Shape};

/// The room around the picture.
const MARGIN: f32 = 16.0;

impl Picture {
    /// The picture as an SVG document: the same shapes, colours and texts as on the canvas. Texts keep the width
    /// they were laid out with, whatever font the reader has.
    pub fn to_svg(&self) -> String {
        let b = self.bounds.expand(MARGIN);
        let mut out = String::new();
        let size = format!("width=\"{}\" height=\"{}\"", n(b.width()), n(b.height()));
        let _ = writeln!(
            out,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" {size} viewBox=\"{} {} {} {}\">",
            n(b.min.x),
            n(b.min.y),
            n(b.width()),
            n(b.height()),
        );
        let ground = Shape::Rect {
            rect: b,
            radius: 0.0,
            round: Round::All,
            fill: Some(self.ground),
            line: None,
        };
        for s in std::iter::once(&ground).chain(&self.shapes) {
            write_shape(&mut out, s);
        }
        out.push_str("</svg>\n");
        out
    }
}

fn write_shape(out: &mut String, shape: &Shape) {
    // Writing into a `String` cannot fail.
    let _ = match shape {
        Shape::Rect {
            rect,
            radius,
            round,
            fill,
            line,
        } => {
            let fill = fill.map_or_else(|| " fill=\"none\"".to_owned(), |c| paint("fill", c));
            let line = line.map_or_else(String::new, |(width, c)| {
                format!("{} stroke-width=\"{}\"", paint("stroke", c), n(width))
            });
            match round {
                Round::All => writeln!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\"{fill}{line}/>",
                    n(rect.min.x),
                    n(rect.min.y),
                    n(rect.width()),
                    n(rect.height()),
                    n(*radius),
                ),
                Round::Top => writeln!(out, "<path d=\"{}\"{fill}{line}/>", tab(*rect, *radius)),
            }
        }
        Shape::Line {
            points,
            width,
            color,
            dash,
        } => {
            let dash = dash.map_or_else(String::new, |(on, off)| {
                format!(" stroke-dasharray=\"{} {}\"", n(on), n(off))
            });
            writeln!(
                out,
                "<polyline points=\"{}\" fill=\"none\"{} stroke-width=\"{}\"{dash}/>",
                list(points),
                paint("stroke", *color),
                n(*width),
            )
        }
        Shape::Triangle { points, color } => writeln!(
            out,
            "<polygon points=\"{}\"{}/>",
            list(points),
            paint("fill", *color)
        ),
        Shape::Dot {
            center,
            radius,
            color,
        } => writeln!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"{}/>",
            n(center.x),
            n(center.y),
            n(*radius),
            paint("fill", *color),
        ),
        Shape::Text { text, .. } if text.is_empty() => Ok(()),
        Shape::Text {
            at,
            align,
            text,
            font,
            size,
            width,
            color,
        } => {
            let family = match font {
                Font::Title | Font::Label => "IBM Plex Sans, sans-serif",
                Font::Value => "IBM Plex Mono, monospace",
            };
            let anchor = match align {
                Align::Left => "",
                Align::Right => " text-anchor=\"end\"",
            };
            // The middle of the capitals on the line's middle.
            let base = at.y + 0.35 * size;
            writeln!(
                out,
                "<text x=\"{}\" y=\"{}\" font-family=\"{family}\" font-size=\"{}\"{anchor} \
                 textLength=\"{}\" lengthAdjust=\"spacingAndGlyphs\"{}>{}</text>",
                n(at.x),
                n(base),
                n(*size),
                n(*width),
                paint("fill", *color),
                escape(text),
            )
        }
    };
}

/// A rectangle with the upper corners round.
fn tab(rect: Rect, radius: f32) -> String {
    let r = radius.min(rect.width() / 2.0).min(rect.height());
    format!(
        "M{} {}V{}A{r} {r} 0 0 1 {} {}H{}A{r} {r} 0 0 1 {} {}V{}Z",
        n(rect.min.x),
        n(rect.max.y),
        n(rect.min.y + r),
        n(rect.min.x + r),
        n(rect.min.y),
        n(rect.max.x - r),
        n(rect.max.x),
        n(rect.min.y + r),
        n(rect.max.y),
        r = n(r),
    )
}

/// A number with two decimals at most.
fn n(v: f32) -> String {
    let v = (f64::from(v) * 100.0).round() / 100.0;
    // Never a minus zero.
    format!("{}", v + 0.0)
}

fn list(points: &[Pos2]) -> String {
    let points: Vec<String> = points
        .iter()
        .map(|p| format!("{},{}", n(p.x), n(p.y)))
        .collect();
    points.join(" ")
}

/// ` name="#rrggbb"`, with an opacity when the colour lets light through.
fn paint(name: &str, color: Color32) -> String {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    let opacity = if a == u8::MAX {
        String::new()
    } else {
        format!(" {name}-opacity=\"{}\"", n(f32::from(a) / 255.0))
    };
    format!(" {name}=\"#{r:02x}{g:02x}{b:02x}\"{opacity}")
}

/// `text` as XML text: its signs escaped, the control characters XML forbids replaced.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' | '\r' => out.push(' '),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => out.push('\u{fffd}'),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Diagram, Edge, Frame, Node, Port, Row};
    use crate::{Layout, Style};

    fn picture() -> Picture {
        let mut d = Diagram::new();
        d.frame(Frame::new("f", "a <frame> & more"))
            .node(Node::new("a", "a\u{1}\"b\"").port(Port::right("out")))
            .node(
                Node::new("b", "b")
                    .frame("f")
                    .row(Row::new("current", "12 mA")),
            )
            .edge(Edge::new(("a", "out"), "b").dashed());
        let style = Style::default();
        let mut measure = |text: &str, _: Font| text.chars().count() as f32 * 7.0;
        let layout = Layout::new(&d, &style, &mut measure);
        Picture::new(&d, &layout, &style, &ve_theme::Tokens::dark())
    }

    #[test]
    fn the_svg_holds_every_shape_with_its_text_escaped() {
        let picture = picture();
        let svg = picture.to_svg();
        assert_eq!(
            svg.lines().count(),
            picture.shapes.len() + 3,
            "a line for each shape, the ground and the two of the document"
        );
        assert!(
            svg.contains(">a &lt;frame&gt; &amp; more</text>"),
            "signs are escaped: {svg}"
        );
        assert!(
            svg.contains(">a\u{fffd}\"b\"</text>"),
            "a control character is replaced: {svg}"
        );
        assert!(svg.contains("stroke-dasharray=\"5 5\""), "dashes: {svg}");
        assert_eq!(svg, self::picture().to_svg(), "the same on every run");
    }

    #[test]
    fn numbers_and_colours_are_short() {
        assert_eq!(n(12.0), "12", "no decimals without need");
        assert_eq!(n(0.456), "0.46", "two at most");
        assert_eq!(n(-0.001), "0", "no minus zero");
        assert_eq!(
            paint("fill", Color32::from_rgb(1, 2, 255)),
            " fill=\"#0102ff\"",
            "whole colours need no opacity"
        );
    }
}
