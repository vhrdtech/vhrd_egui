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
            let text = visible_text(&text);
            let fence = "`".repeat(fence_ticks(&text));
            let end = if text.ends_with('\n') { "" } else { "\n" };
            write!(section, "{fence}text\n{text}{end}{fence}\n")
                .expect("a String takes every write");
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

/// How many backticks fence `text`: more than any run in it.
fn fence_ticks(text: &str) -> usize {
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    (longest + 1).max(3)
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
    use super::{escaped, section};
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
    fn a_title_stays_text() {
        assert_eq!(escaped("<b> [x](y) v1.2"), r"\<b\> \[x\]\(y\) v1.2");
    }
}
