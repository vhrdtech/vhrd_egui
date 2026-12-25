//! A newer release on its way: the download beside the version, and the newest release's row in the menu.

use std::time::Duration;

use egui::{Align, Button, Color32, Id, Layout, ProgressBar, RichText, Ui, WidgetText, vec2};
use ve_basics::trim::bytes_text;
use ve_release::view::{Fate, Line, Newest, Releases, UpdateState, Updates};
use ve_theme::Tokens;

use crate::bar::{RESTART, SWITCH};

/// The button that pauses a download.
pub const PAUSE: &str = "Pause";
/// The button that goes on with a paused download.
pub const RESUME: &str = "Resume";
/// The button that goes on with a broken download without the wait.
pub const TRY_NOW: &str = "Try now";
/// The menu's button that downloads the newest release without the wait for the next check.
pub const DOWNLOAD_NOW: &str = "Download now";
/// The bar's button that installs a newer release kept already.
pub const SWITCH_NEWEST: &str = "Switch";
/// The menu's button that ends the hold of a chosen older release.
pub const FOLLOW: &str = "Follow updates";

/// The width of the download's progress bar, in points.
const PROGRESS_WIDTH: f32 = 96.0;
/// How often a text that counts seconds is drawn again.
const TICK: Duration = Duration::from_secs(1);
const MIN_S: i64 = 60;
const HOUR_S: i64 = 60 * MIN_S;

/// What a download's numbers say, in one tone.
struct Said {
    text: String,
    color: Color32,
    hover: String,
}

/// The download in the bar: its version, a progress bar, the numbers and what a person can do.
pub(crate) fn download(
    ui: &mut Ui,
    releases: &dyn Releases,
    state: &UpdateState,
    (id, now): (Id, i64),
) {
    let (version, done, total, line) = match state {
        UpdateState::Downloading {
            version,
            done,
            total,
            line,
        } => (version, *done, *total, Some(line)),
        UpdateState::Paused {
            version,
            done,
            total,
        } => (version, *done, *total, None),
        _ => return,
    };
    let tokens = Tokens::of_ui(ui);
    let verb = if line.is_some() {
        format!("Downloading {version}")
    } else {
        format!("{version} paused")
    };
    let size = format!("{} of {}.", bytes_text(done), bytes_text(total));
    ui.label(RichText::new(verb).weak()).on_hover_text(&size);
    let fill = if line.is_some() {
        tokens.colors.status.info.line
    } else {
        tokens.colors.status.neutral.line
    };
    ui.add(
        ProgressBar::new(fraction(done, total))
            .desired_width(PROGRESS_WIDTH)
            .fill(fill),
    )
    .on_hover_text(&size);
    let percent = percent(done, total);
    let said = line.map(|line| said(line, &tokens, now));
    let (text, color, hover) = match &said {
        Some(s) if !s.text.is_empty() => (
            format!("{percent} % · {}", s.text),
            s.color,
            format!("{size} {}", s.hover),
        ),
        _ => (format!("{percent} %"), tokens.colors.text_muted, size),
    };
    // one width per kind of text, so the buttons after it hold still while the numbers change
    let kind = line.map(std::mem::discriminant);
    steady(ui, id.with((version, kind)), &text, color, &hover);
    if matches!(line, Some(Line::Stalled(_) | Line::Retrying { .. })) {
        ui.ctx().request_repaint_after(TICK);
    }
    controls(ui, releases, line);
}

/// [`PAUSE`] or [`RESUME`], and [`TRY_NOW`] while a broken download waits.
fn controls(ui: &mut Ui, releases: &dyn Releases, line: Option<&Line>) {
    if matches!(line, Some(Line::Retrying { .. }))
        && ui
            .button(TRY_NOW)
            .on_hover_text("Goes on with the download now, without the wait.")
            .clicked()
    {
        releases.download();
    }
    if line.is_some() {
        let b = ui.button(PAUSE).on_hover_text(
            "Stops the download and keeps what arrived, until you press Resume, after a restart too.",
        );
        if b.clicked() {
            releases.pause();
        }
    } else {
        let b = ui
            .button(RESUME)
            .on_hover_text("Goes on with the download from where it was paused.");
        if b.clicked() {
            releases.download();
        }
    }
}

/// The newer release that is kept and waits for a switch, in the bar.
pub(crate) fn ready(ui: &mut Ui, releases: &dyn Releases, updates: &Updates) {
    let Some(Newest {
        version,
        fate: Fate::Ready(id),
    }) = &updates.newest
    else {
        return;
    };
    let why = if updates.held.is_some() {
        "It is downloaded and checked. It waits because you chose an older release."
    } else {
        "It is downloaded and checked, and waits for a switch."
    };
    ui.label(RichText::new(format!("{version} is ready")).color(Tokens::of_ui(ui).colors.good))
        .on_hover_text(why);
    let b = ui.button(SWITCH_NEWEST).on_hover_text(format!(
        "Installs {version} in place of the installed release; {RESTART} then runs it."
    ));
    if b.clicked() {
        releases.switch(id);
    }
}

/// The menu's row of a newer release that is not kept yet: what happens to it, and what a person can do. A kept one
/// says "ready" in its own row.
pub(crate) fn newest_row(ui: &mut Ui, releases: &dyn Releases, updates: &Updates, now: i64) {
    let tokens = Tokens::of_ui(ui);
    let of_state = in_state(&updates.state, &tokens, now);
    let (version, said) = match (of_state, &updates.newest) {
        (Some(row), _) => row,
        (None, Some(newest)) => match of_fate(newest, updates, &tokens, now) {
            Some(said) => (newest.version.clone(), said),
            None => return,
        },
        (None, None) => return,
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(&version).strong())
            .on_hover_text("The newest release, not installed yet.");
        ui.label(RichText::new(&said.text).color(said.color))
            .on_hover_text(&said.hover);
    });
    ui.horizontal(|ui| match &updates.state {
        UpdateState::Downloading { line, .. } => controls(ui, releases, Some(line)),
        UpdateState::Paused { .. } => controls(ui, releases, None),
        UpdateState::Verifying { .. } => {}
        _ if matches!(&updates.newest, Some(n) if n.fate == Fate::FailedTrial) => {}
        _ => {
            let hover = match &updates.check {
                Ok(()) => format!("Downloads {version} without the wait and checks it."),
                Err(why) => why.clone(),
            };
            let b = ui
                .add_enabled(updates.check.is_ok(), Button::new(DOWNLOAD_NOW))
                .on_hover_text(&hover)
                .on_disabled_hover_text(&hover);
            if b.clicked() {
                releases.download();
            }
        }
    });
    ui.separator();
}

/// The menu's line on a chosen older release, with [`FOLLOW`].
pub(crate) fn held(ui: &mut Ui, releases: &dyn Releases, updates: &Updates, chosen: &str) {
    ui.add(
        egui::Label::new(format!(
            "You chose {chosen}: newer releases wait for your switch."
        ))
        .wrap(),
    );
    let first = match &updates.newest {
        Some(n) if n.fate != Fate::FailedTrial => format!(", {} first", n.version),
        _ => String::new(),
    };
    let b = ui.button(FOLLOW).on_hover_text(format!(
        "Newer releases are installed as they come again{first}; {RESTART} then runs them."
    ));
    if b.clicked() {
        releases.follow();
    }
}

/// The release the check's state speaks of, and what it says.
fn in_state(state: &UpdateState, tokens: &Tokens, now: i64) -> Option<(String, Said)> {
    let info = tokens.colors.status.info.solid;
    match state {
        UpdateState::Downloading {
            version,
            done,
            total,
            line,
        } => {
            let line = said(line, tokens, now);
            let mut text = format!("downloading {} %", percent(*done, *total));
            if !line.text.is_empty() {
                text.push_str(" · ");
                text.push_str(&line.text);
            }
            let size = format!("{} of {}.", bytes_text(*done), bytes_text(*total));
            Some((
                version.clone(),
                Said {
                    text,
                    color: line.color,
                    hover: format!("{size} {}", line.hover),
                },
            ))
        }
        UpdateState::Paused {
            version,
            done,
            total,
        } => Some((
            version.clone(),
            Said {
                text: format!("paused at {} %", percent(*done, *total)),
                color: tokens.colors.text_muted,
                hover: format!(
                    "{} of {} are kept. {RESUME} goes on from there.",
                    bytes_text(*done),
                    bytes_text(*total)
                ),
            },
        )),
        UpdateState::Verifying { version } => Some((
            version.clone(),
            Said {
                text: "being checked and unpacked".to_owned(),
                color: info,
                hover: "The download is complete.".to_owned(),
            },
        )),
        UpdateState::Available { version, size } => Some((
            version.clone(),
            Said {
                text: format!("available, {}", bytes_text(*size)),
                color: info,
                hover: "Downloads come on a click: updates.mode is notify in the settings."
                    .to_owned(),
            },
        )),
        UpdateState::Idle
        | UpdateState::Checking { .. }
        | UpdateState::UpToDate { .. }
        | UpdateState::Failed { .. } => None,
    }
}

/// What happens to the newest release while the check's state does not speak of it; `None` for a kept one.
fn of_fate(newest: &Newest, updates: &Updates, tokens: &Tokens, now: i64) -> Option<Said> {
    let muted = tokens.colors.text_muted;
    Some(match &newest.fate {
        Fate::DownloadsAt(at) => Said {
            text: format!("downloads {}", in_text(at.saturating_sub(now))),
            color: tokens.colors.status.info.solid,
            hover: if updates.held.is_some() {
                "The next check downloads it by itself. It then waits for your switch.".to_owned()
            } else {
                format!("The next check downloads it by itself. {RESTART} then runs it.")
            },
        },
        Fate::Waits => Said {
            text: "not downloaded".to_owned(),
            color: muted,
            hover: "It is not downloaded by itself.".to_owned(),
        },
        Fate::FailedTrial => Said {
            text: "failed its trial here".to_owned(),
            color: tokens.colors.crit,
            hover: "It did not start well on this machine, so it is not installed again. A newer one will be."
                .to_owned(),
        },
        Fate::Ready(_) => return None,
    })
}

/// Whether the menu counts seconds, so it is drawn again each second.
pub(crate) fn counts_seconds(updates: &Updates, now: i64) -> bool {
    let line = matches!(
        &updates.state,
        UpdateState::Downloading {
            line: Line::Stalled(_) | Line::Retrying { .. },
            ..
        }
    );
    let soon = matches!(&updates.newest, Some(Newest { fate: Fate::DownloadsAt(at), .. })
        if at.saturating_sub(now) < 2 * MIN_S);
    line || soon
}

/// The tooltip of the word "ready" on a kept newer release's row.
pub(crate) fn ready_hover() -> String {
    format!("Downloaded and checked: \"{SWITCH}\" installs it.")
}

fn said(line: &Line, tokens: &Tokens, now: i64) -> Said {
    let info = tokens.colors.status.info.solid;
    let warning = tokens.colors.status.warning.solid;
    match line {
        Line::Starting => Said {
            text: String::new(),
            color: info,
            hover: "The speed shows after a few seconds.".to_owned(),
        },
        Line::Moving {
            bytes_per_s,
            left_s,
        } => Said {
            text: format!("{} · {}", speed_text(*bytes_per_s), left_text(*left_s)),
            color: info,
            hover: "The average of the last 10 seconds. A quit keeps what arrived; the next start goes on from there."
                .to_owned(),
        },
        Line::Stalled(since) => Said {
            text: format!("stalled, nothing for {}", span_text(now.saturating_sub(*since))),
            color: warning,
            hover: "The connection is open but nothing arrives. If it stays so, the download connects again and goes on from there."
                .to_owned(),
        },
        Line::Retrying { at_unix, reason } => Said {
            text: format!("broke off, goes on {}", in_text(at_unix.saturating_sub(now))),
            color: warning,
            hover: format!("What arrived is kept. The last try ended: {reason}."),
        },
    }
}

/// `text` in the widest space any text under `id` took, with `hover`.
fn steady(ui: &mut Ui, id: Id, text: &str, color: Color32, hover: &str) {
    let rich = RichText::new(text).color(color);
    let galley = WidgetText::from(rich.clone()).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let last = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
    let width = last.max(galley.size().x.ceil());
    if width > last {
        ui.data_mut(|d| d.insert_temp(id, width));
    }
    let size = vec2(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(width);
        ui.add(egui::Label::new(rich).extend()).on_hover_text(hover);
    });
}

fn fraction(done: u64, total: u64) -> f32 {
    if total == 0 {
        return 0.0;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "a fraction for a progress bar; exact to far beyond any download"
    )]
    let fraction = done as f32 / total as f32;
    fraction.clamp(0.0, 1.0)
}

fn percent(done: u64, total: u64) -> u64 {
    done.saturating_mul(100)
        .checked_div(total)
        .unwrap_or(0)
        .min(100)
}

/// A speed in two digits, so its last one does not flicker: `25 KiB/s`, `1.2 MiB/s`.
fn speed_text(bytes_per_s: u64) -> String {
    const KIB: u64 = 1024;
    const UNITS: [&str; 3] = ["KiB/s", "MiB/s", "GiB/s"];
    if bytes_per_s < KIB {
        return "under 1 KiB/s".to_owned();
    }
    let mut unit = 0;
    let mut scale = KIB;
    while unit + 1 < UNITS.len() && bytes_per_s / scale >= KIB {
        scale = scale.saturating_mul(KIB);
        unit += 1;
    }
    let name = UNITS.get(unit).copied().unwrap_or("KiB/s");
    let tenths = bytes_per_s.saturating_mul(10) / scale;
    if tenths < 100 {
        return format!("{}.{} {name}", tenths / 10, tenths % 10);
    }
    let whole = tenths / 10;
    let step = if whole >= 100 { 10 } else { 1 };
    format!("{} {name}", whole / step * step)
}

/// The time left, coarser the longer it is: `about 50 min left`.
fn left_text(left_s: u64) -> String {
    let minutes = left_s.div_ceil(60);
    match minutes {
        0 | 1 => "under a minute left".to_owned(),
        2..=10 => format!("about {minutes} min left"),
        11..=55 => format!("about {} min left", minutes.div_ceil(5) * 5),
        _ => {
            let tens = minutes.div_ceil(10);
            match (tens / 6, tens % 6 * 10) {
                (h, 0) => format!("about {h} h left"),
                (h, m) => format!("about {h} h {m} min left"),
            }
        }
    }
}

/// `in 20 s`, `in 5 min`, `in 23 h`, or `in a moment` once it is due.
fn in_text(left_s: i64) -> String {
    if left_s <= 0 {
        "in a moment".to_owned()
    } else {
        format!("in {}", span_text(left_s))
    }
}

fn span_text(s: i64) -> String {
    let s = s.max(0);
    if s < MIN_S {
        format!("{s} s")
    } else if s < HOUR_S {
        format!("{} min", s / MIN_S)
    } else {
        format!("{} h", s / HOUR_S)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speed_has_two_digits() {
        for (bytes, want) in [
            (0, "under 1 KiB/s"),
            (1024, "1.0 KiB/s"),
            (25_300, "24 KiB/s"),
            (245_000, "230 KiB/s"),
            (1_300_000, "1.2 MiB/s"),
            (3 << 30, "3.0 GiB/s"),
        ] {
            assert_eq!(speed_text(bytes), want, "{bytes}");
        }
    }

    #[test]
    fn the_time_left_is_coarse() {
        for (s, want) in [
            (0, "under a minute left"),
            (60, "under a minute left"),
            (61, "about 2 min left"),
            (600, "about 10 min left"),
            (2905, "about 50 min left"),
            (3301, "about 1 h left"),
            (3601, "about 1 h 10 min left"),
            (7200, "about 2 h left"),
        ] {
            assert_eq!(left_text(s), want, "{s}");
        }
    }
}
