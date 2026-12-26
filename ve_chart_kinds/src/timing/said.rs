//! A sentence in a chart, where a number cannot be.

use ve_chart::{Layer, Look, Mark, Name, Role};

/// The longest line, in characters.
const LINE_MAX: usize = 40;

/// `text` in short lines in the middle of a pane; `at` gives the place for a share of its height, from the bottom.
pub(super) fn said(text: &str, at: impl Fn(f64) -> [f64; 2]) -> Layer {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + word.chars().count() < LINE_MAX => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    let count = lines.len() as f64;
    let names = lines.into_iter().enumerate().map(|(i, line)| {
        let share = 0.5 + 0.11 * ((count - 1.0) / 2.0 - i as f64);
        Name::new(at(share), line)
    });
    let look = Look::role(Role::Warning).unnamed();
    Layer::new("why", Mark::Names(names.collect()), look)
}
