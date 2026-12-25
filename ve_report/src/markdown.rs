//! `report.md`: the report for people without the app.

use std::fmt::Write as _;

use crate::wire::Entry;
use crate::{Body, Kind, Part, Report, visible_line, visible_text};

/// The top of the file: the app and the time.
pub(crate) fn head(report: &Report) -> String {
    let line = |text: &str| escaped(&visible_line(text));
    format!(
        "# Report of {}\n\n- Version: {}\n- Commit: {}\n- Time: {}\n",
        line(&report.app.id),
        line(&report.app.version),
        line(&report.app.commit),
        report.time
    )
}

/// The section of the part at `index`.
pub(crate) fn section(index: usize, part: &Part) -> String {
    let title = escaped(&visible_line(&part.title));
    let holds = match part.kind {
        Kind::Plain => "facts",
        Kind::Recorded => "recorded data",
        Kind::Terminal => "terminal text",
    };
    let mut section = format!("\n## {title}\n\nHolds {holds}.\n\n");
    match part.body.text() {
        Some(text) => {
            writeln!(section, "{}", fenced(&text)).expect("a String takes every write");
        }
        None => writeln!(section, "![{title}]({})", Entry::PNG.name(index))
            .expect("a String takes every write"),
    }
    if matches!(part.body, Body::Own { .. }) {
        writeln!(section, "\nIts data: `{}`", Entry::OWN.name(index))
            .expect("a String takes every write");
    }
    section
}

/// `text` as a block of Markdown in which it stays text: no link, mention or HTML of it works, and its hidden characters
/// are visible.
pub fn fenced(text: &str) -> String {
    let text = visible_text(text);
    let fence = "`".repeat(longest_ticks(&text).max(2) + 1);
    let end = if text.ends_with('\n') { "" } else { "\n" };
    format!("{fence}text\n{text}{end}{fence}")
}

/// `line` as a piece of Markdown in which it stays text, as [`fenced`] does for a whole text.
pub fn code(line: &str) -> String {
    let line = visible_line(line);
    let ticks = "`".repeat(longest_ticks(&line) + 1);
    // a tick at an end would join the fence, and an empty one is none
    let is_bare = !line.is_empty() && !line.starts_with(['`', ' ']) && !line.ends_with(['`', ' ']);
    let room = if is_bare { "" } else { " " };
    format!("{ticks}{room}{line}{room}{ticks}")
}

/// The longest run of backticks in `text`.
fn longest_ticks(text: &str) -> usize {
    text.split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default()
}

/// `line` with Markdown's own characters escaped, so it stays text.
fn escaped(line: &str) -> String {
    let mut escaped = String::with_capacity(line.len());
    for c in line.chars() {
        if c.is_ascii_punctuation() && !matches!(c, '.' | ',' | '-' | ':' | '/' | '\'') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::{code, escaped, section};
    use crate::{Body, Kind, Part};

    #[test]
    fn text_cannot_leave_its_fence() {
        let part = Part::new(
            "log",
            "Log",
            Kind::Plain,
            Body::Text("a\n````\n# not a heading".to_owned()),
        );
        let section = section(0, &part);
        assert!(
            section.ends_with("`````text\na\n````\n# not a heading\n`````\n"),
            "{section}"
        );
    }

    #[test]
    fn code_cannot_be_left() {
        assert_eq!(code("a1b2"), "`a1b2`");
        assert_eq!(code("a` @b `c"), "``a` @b `c``");
        assert_eq!(code("`a``"), "``` `a`` ```");
        assert_eq!(code("a\n\u{202e}b"), "`a␊\\u{202e}b`");
    }

    #[test]
    fn a_title_stays_text() {
        assert_eq!(escaped("<b> [x](y) v1.2"), r"\<b\> \[x\]\(y\) v1.2");
    }
}
