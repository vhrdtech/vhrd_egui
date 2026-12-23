//! A frame of a full 200 by 60 screen on the CPU: feed, snapshot, layout and tessellation (TERM-2). The goal is a
//! median under 1 ms with every row changed. The time without the feed is printed beside it.
//!
//! `cargo bench -p ve_terminal`

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use egui::{Context, RawInput, Rect, Vec2, vec2};
use ve_terminal::{Access, NoLinks, SharedTerminal, Size, TerminalView};

const FRAMES: usize = 200;
const WARM: usize = 20;

/// What a program prints for a frame.
type Screen = fn(usize) -> String;

/// A screen of coloured words, another one for each `frame`.
fn screen(frame: usize) -> String {
    let mut text = String::from("\x1b[H");
    for row in 0..60 {
        for word in 0..25 {
            let colour = 31 + (row + word + frame) % 7;
            let value = (row * 31 + word * 7 + frame) % 1000;
            write!(text, "\x1b[{colour}mword{value:<4}").expect("writing to a string");
        }
        if row < 59 {
            text.push_str("\r\n");
        }
    }
    text
}

/// A screen of what is harder to draw: grounds, attributes, box characters and wide ones.
fn mixed(frame: usize) -> String {
    let mut text = String::from("\x1b[H");
    for row in 0..60 {
        for part in 0..10 {
            let colour = 1 + (row + part + frame) % 7;
            let value = (row * 31 + part * 7 + frame) % 1000;
            write!(
                text,
                "\x1b[4{colour}m{value:<4}\x1b[0;1;4mbold\x1b[0;2;3mdim\x1b[0m├──┤█▌漢字"
            )
            .expect("writing to a string");
        }
        if row < 59 {
            text.push_str("\r\n");
        }
    }
    text
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

#[expect(
    clippy::disallowed_methods,
    reason = "a benchmark, which never runs on the web"
)]
fn main() {
    let cases: [(&str, Screen, usize); 3] = [
        ("every row changes", screen, 1),
        ("every row changes, mixed", mixed, 1),
        ("nothing changes", screen, 0),
    ];
    for (label, screen, step) in cases {
        let ctx = Context::default();
        ve_theme::setup(&ctx);
        let terminal = SharedTerminal::new(Size::CONSOLE, Access::DEVICE);
        let mut view = TerminalView::new("bench");
        let mut times = Vec::with_capacity(FRAMES);
        let mut drawn = Vec::with_capacity(FRAMES);
        for frame in 0..WARM + FRAMES {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
                time: Some(frame as f64 / 60.0),
                ..RawInput::default()
            };
            let text = screen(frame * step);
            let began = Instant::now();
            if step > 0 || frame == 0 {
                assert_eq!(terminal.feed(text.as_bytes()), []);
            }
            let fed = Instant::now();
            let output = ctx.run_ui(input, |ui| {
                view.show(ui, &terminal, &NoLinks);
            });
            std::hint::black_box(ctx.tessellate(output.shapes, output.pixels_per_point));
            if frame >= WARM {
                times.push(began.elapsed());
                drawn.push(fed.elapsed());
            }
        }
        let size = terminal.with(|terminal| terminal.size());
        let (columns, rows) = (size.columns, size.rows);
        let (all, drawing) = (median(times), median(drawn));
        println!("{label}, {columns} by {rows}: {all:?}, without the feed {drawing:?}");
    }
}

/// Room for about 200 columns and 60 rows of the style's monospace font.
const SCREEN: Vec2 = vec2(1600.0, 1000.0);
