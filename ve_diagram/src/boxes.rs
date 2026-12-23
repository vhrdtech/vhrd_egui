//! What a node looks like inside: its size, its texts cut to fit, where its lines and ports sit.

use std::sync::Arc;

use egui::{Vec2, vec2};
use ve_device::State;

use crate::model::{LINES_MAX, Node, PortPlace, Side};
use crate::style::Style;

/// Stands for a value nobody has read, as on a device panel.
const NOTHING: &str = "–";

/// The kinds of text in a diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Font {
    /// A node's title.
    Title,
    /// The label of a row, a port or a frame.
    Label,
    /// A row's value, in tabular digits.
    Value,
}

impl Font {
    /// Its size.
    pub fn size(self, style: &Style) -> f32 {
        match self {
            Self::Title => style.title_text,
            Self::Label | Self::Value => style.text,
        }
    }
}

/// Says how wide a text is, in points at 100 % zoom. Any `FnMut(&str, Font) -> f32` is one.
pub trait Measure {
    /// The width of `text` in `font`.
    fn width(&mut self, text: &str, font: Font) -> f32;
}

impl<F: FnMut(&str, Font) -> f32> Measure for F {
    fn width(&mut self, text: &str, font: Font) -> f32 {
        self(text, font)
    }
}

/// A text cut to the widest it may get.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fitted {
    pub text: Arc<str>,
    pub width: f32,
}

impl Fitted {
    pub fn new(text: &Arc<str>, font: Font, style: &Style, measure: &mut impl Measure) -> Self {
        let width = measure.width(text, font);
        if width <= style.text_max {
            return Self {
                text: text.clone(),
                width,
            };
        }
        // The longest start that fits with its ellipsis, by halving.
        let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        let cut = |n: usize| -> Arc<str> { format!("{}…", text[..ends[n]].trim_end()).into() };
        let (mut fits, mut over) = (0, ends.len().saturating_sub(1));
        while over > fits + 1 {
            let mid = fits.midpoint(over);
            if measure.width(&cut(mid), font) <= style.text_max {
                fits = mid;
            } else {
                over = mid;
            }
        }
        let text = cut(fits);
        let width = measure.width(&text, font);
        Self { text, width }
    }
}

/// A port as drawn: `y` is its height below the node's top.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PortBox {
    pub port: usize,
    pub y: f32,
    /// `None` at the title and at a row.
    pub label: Option<Fitted>,
}

/// A row as drawn: `y` is its middle below the node's top.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RowBox {
    pub y: f32,
    pub label: Fitted,
    pub value: Fitted,
}

/// A node as drawn, without its place.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NodeBox {
    pub size: Vec2,
    pub is_folded: bool,
    pub title: Fitted,
    /// One for each port of the node within the limits, folded or not.
    pub ports: Vec<PortBox>,
    /// None of a folded node.
    pub rows: Vec<RowBox>,
}

impl NodeBox {
    pub fn new(node: &Node, style: &Style, measure: &mut impl Measure) -> Self {
        let title = Fitted::new(&node.title, Font::Title, style, measure);
        // The fold mark takes a line's height at the header's right.
        let mark = if node.folded.is_some() {
            style.line
        } else {
            0.0
        };
        let mut width = lead(node, style) + title.width + mark;
        let at_title = style.header / 2.0;
        let ports = node.ports.iter().take(LINES_MAX);
        if node.is_folded() {
            let ports = ports.enumerate().map(|(port, _)| PortBox {
                port,
                y: at_title,
                label: None,
            });
            return Self {
                size: vec2(round_up(width + 2.0 * style.pad, style), style.header),
                is_folded: true,
                title,
                ports: ports.collect(),
                rows: Vec::new(),
            };
        }
        let rows_len = node.rows.len().min(LINES_MAX);
        let own_line = |place: PortPlace| match place {
            PortPlace::Line => true,
            PortPlace::Title => false,
            PortPlace::Row(row) => row >= rows_len,
        };
        let on_lines = |side: Side| {
            let ports = node.ports.iter().take(LINES_MAX);
            ports
                .filter(|p| p.side == side && own_line(p.place))
                .count()
        };
        let lines = on_lines(Side::Left).max(on_lines(Side::Right));
        let line_y = |line: usize| {
            style.header + (style.pad / 2.0).round() + (line as f32 + 0.5) * style.line
        };
        let mut taken = [0_usize; 2];
        let mut widths = vec![[0.0_f32; 2]; lines];
        let ports: Vec<PortBox> = ports
            .enumerate()
            .map(|(i, p)| {
                if !own_line(p.place) {
                    let y = match p.place {
                        PortPlace::Row(row) => line_y(lines + row),
                        PortPlace::Line | PortPlace::Title => at_title,
                    };
                    return PortBox {
                        port: i,
                        y,
                        label: None,
                    };
                }
                let side = usize::from(p.side == Side::Right);
                let label = Fitted::new(&p.name, Font::Label, style, measure);
                widths[taken[side]][side] = label.width;
                taken[side] += 1;
                PortBox {
                    port: i,
                    y: line_y(taken[side] - 1),
                    label: Some(label),
                }
            })
            .collect();
        let is_unread = matches!(node.state, State::Unread(_));
        let nothing = Fitted::new(&NOTHING.into(), Font::Value, style, measure);
        // The value as shown, and the room it takes: a dash keeps that of what it stands for.
        let mut value = |text| {
            let value = Fitted::new(text, Font::Value, style, measure);
            let room = value.width;
            (if is_unread { nothing.clone() } else { value }, room)
        };
        let (values, rooms): (Vec<Fitted>, Vec<f32>) = node.rows[..rows_len]
            .iter()
            .map(|r| value(&r.value))
            .unzip();
        let rows: Vec<RowBox> = node.rows[..rows_len]
            .iter()
            .zip(values)
            .enumerate()
            .map(|(i, (r, value))| RowBox {
                y: line_y(lines + i),
                label: Fitted::new(&r.label, Font::Label, style, measure),
                value,
            })
            .collect();
        let both = |a: f32, b: f32| {
            a + b
                + if a > 0.0 && b > 0.0 {
                    style.text_gap
                } else {
                    0.0
                }
        };
        for [a, b] in widths {
            width = width.max(both(a, b));
        }
        for (r, room) in rows.iter().zip(rooms) {
            width = width.max(both(r.label.width, room));
        }
        let body = lines + rows.len();
        let height = if body == 0 {
            style.header
        } else {
            style.header + 2.0 * (style.pad / 2.0).round() + body as f32 * style.line
        };
        Self {
            size: vec2(round_up(width + 2.0 * style.pad, style), height.ceil()),
            is_folded: false,
            title,
            ports,
            rows,
        }
    }
}

/// The room before a node's title for the light of its flow or the mark of its state.
pub(crate) fn lead(node: &Node, style: &Style) -> f32 {
    let is_marked = !matches!(node.state, State::Ready | State::NotNow(_) | State::Gone(_));
    if node.flow.is_some() || is_marked {
        style.mark + style.pad / 2.0
    } else {
        0.0
    }
}

/// `width` in whole steps of the style's.
pub(crate) fn round_up(width: f32, style: &Style) -> f32 {
    let step = style.width_step.max(1.0).round();
    (width / step).ceil() * step
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Port, Row};

    fn seven(text: &str, _: Font) -> f32 {
        text.chars().count() as f32 * 7.0
    }

    #[test]
    fn lines_and_ports_stack_under_the_header_and_fold_into_it() {
        let style = Style::default();
        let node = Node::new("n", "node")
            .port(Port::left("in"))
            .port(Port::right("out"))
            .port(Port::right("sense").at(PortPlace::Row(0)))
            .port(Port::right("lost").at(PortPlace::Row(7)))
            .row(Row::new("load", "12 A"));
        let b = NodeBox::new(&node, &style, &mut seven);
        let ys: Vec<f32> = b.ports.iter().map(|p| p.y).collect();
        assert_eq!(
            ys,
            [37.0, 37.0, 73.0, 55.0],
            "in and out share a line, sense is at the row, lost has a line of its own"
        );
        assert_eq!(b.rows[0].y, 73.0, "the row is under the ports' lines");
        assert_eq!(b.size.y, 24.0 + 8.0 + 3.0 * 18.0, "three lines tall");
        let b = NodeBox::new(&node.folded(true), &style, &mut seven);
        assert_eq!(b.size.y, 24.0, "folded: the header alone");
        assert!(
            b.ports.iter().all(|p| p.y == 12.0),
            "folded: every port at the title"
        );
    }

    #[test]
    fn a_long_text_is_cut_with_an_ellipsis() {
        let style = Style {
            text_max: 70.0,
            ..Style::default()
        };
        let f = Fitted::new(&"twelve letters".into(), Font::Label, &style, &mut seven);
        assert_eq!(&*f.text, "twelve le…", "nine letters and the ellipsis");
        assert!(f.width <= style.text_max, "it fits");
    }
}
