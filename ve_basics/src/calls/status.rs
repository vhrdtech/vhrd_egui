//! One promise drawn in the house style: a spinner once it takes long, its progress, its retries, a failure with
//! Retry.

use im_promise::{Failure, MaybeSend, Promise, Report, State, Unit, Waiting};
use std::fmt::Display;
use std::time::Duration;
use ve_i18n::t;

/// How [`status_with`] draws a promise.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusStyle {
    /// A call that answers sooner shows nothing, so quick calls don't flicker a spinner.
    pub spinner_after: Duration,
}

impl Default for StatusStyle {
    fn default() -> Self {
        Self {
            spinner_after: Duration::from_millis(200),
        }
    }
}

/// [`status_with`] in the default style.
pub fn status<T: MaybeSend + 'static, E: Display + MaybeSend + 'static>(
    ui: &mut egui::Ui,
    promise: &mut Promise<T, E>,
    label: &str,
) -> bool {
    status_with(ui, promise, label, &StatusStyle::default())
}

/// Draws where `promise` is, `label` saying what it does ("Opening cube_18"): nothing while it is young, done or
/// empty; then a spinner with its time and progress, or when it waits to try again; a failure in the error colour
/// with its reason and a Retry button. Returns whether Retry was pressed and the call runs again.
pub fn status_with<T: MaybeSend + 'static, E: Display + MaybeSend + 'static>(
    ui: &mut egui::Ui,
    promise: &mut Promise<T, E>,
    label: &str,
    style: &StatusStyle,
) -> bool {
    match promise.state() {
        State::Empty | State::Done(_) => false,
        State::Waiting(waiting) => {
            running(ui, &waiting, label, style);
            false
        }
        State::Failed(failure) => {
            let reason = reason(failure);
            failed(ui, promise, label, &reason)
        }
    }
}

fn running(ui: &mut egui::Ui, waiting: &Waiting, label: &str, style: &StatusStyle) {
    if waiting.since < style.spinner_after {
        ui.ctx()
            .request_repaint_after(style.spinner_after.saturating_sub(waiting.since));
        return;
    }
    let seconds = waiting.since.as_secs();
    let text = match (&waiting.next_try_in, &waiting.progress) {
        (Some(next), _) => t!(
            "calls-retrying",
            label = label,
            seconds = next.as_secs() + u64::from(next.subsec_nanos() > 0),
            attempt = waiting.attempt
        ),
        (None, Some(report)) => progress_text(report, label, seconds),
        (None, None) => t!("calls-running", label = label, seconds = seconds),
    };
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(text);
        if let Some(fraction) = waiting.progress.as_ref().and_then(Report::fraction) {
            ui.add(egui::ProgressBar::new(fraction).desired_width(80.0));
        }
    });
    // the seconds shown move without a wake
    ui.ctx().request_repaint_after(Duration::from_secs(1));
}

fn progress_text(report: &Report, label: &str, seconds: u64) -> String {
    let counted = report.unit.map(|unit| {
        (
            amount(report.done, unit),
            report.total.map(|total| amount(total, unit)),
        )
    });
    match (counted, &report.step) {
        (Some((done, Some(total))), _) => {
            t!(
                "calls-running-count",
                label = label,
                done = done,
                total = total,
                seconds = seconds
            )
        }
        (Some((done, None)), _) => t!(
            "calls-running-done",
            label = label,
            done = done,
            seconds = seconds
        ),
        (None, Some(step)) => t!(
            "calls-running-step",
            label = label,
            step = step.as_str(),
            seconds = seconds
        ),
        (None, None) => t!("calls-running", label = label, seconds = seconds),
    }
}

/// A count in its unit: things as they are, bytes in B, KB, MB or GB (1024 each).
fn amount(n: u64, unit: Unit) -> String {
    const STEPS: [&str; 4] = ["B", "KB", "MB", "GB"];
    match unit {
        Unit::Items => n.to_string(),
        Unit::Bytes => {
            #[expect(clippy::cast_precision_loss, reason = "a size to read, not a count")]
            let mut value = n as f64;
            let mut step = 0;
            while value >= 1024.0 && step + 1 < STEPS.len() {
                value /= 1024.0;
                step += 1;
            }
            match step {
                0 => format!("{n} B"),
                _ if value < 10.0 => format!("{value:.1} {}", STEPS[step]),
                _ => format!("{value:.0} {}", STEPS[step]),
            }
        }
    }
}

fn reason<E: Display>(failure: &Failure<E>) -> String {
    match failure {
        Failure::Failed { error, .. } => error.to_string(),
        Failure::TimedOut { after, attempts } => {
            t!(
                "calls-timed-out",
                seconds = after.as_secs_f64(),
                attempts = *attempts
            )
        }
        Failure::Full(full) => t!("calls-full", max = full.max),
        Failure::Lost => t!("calls-lost"),
    }
}

fn failed<T: MaybeSend + 'static, E: MaybeSend + 'static>(
    ui: &mut egui::Ui,
    promise: &mut Promise<T, E>,
    label: &str,
    reason: &str,
) -> bool {
    let mut retried = false;
    ui.horizontal(|ui| {
        let error = ui.visuals().error_fg_color;
        ui.colored_label(error, t!("calls-failed", label = label, reason = reason));
        let can = promise.can_retry();
        let retry = ui
            .add_enabled(can, egui::Button::new(t!("calls-retry")))
            .on_hover_text(t!("calls-retry.tooltip", label = label))
            .on_disabled_hover_text(t!("calls-retry.disabled", label = label));
        if retry.clicked() {
            retried = promise.retry();
        }
    });
    retried
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_their_unit() {
        assert_eq!(amount(12, Unit::Items), "12");
        assert_eq!(amount(512, Unit::Bytes), "512 B");
        assert_eq!(amount(1536, Unit::Bytes), "1.5 KB");
        assert_eq!(amount(744 * 1024 * 1024, Unit::Bytes), "744 MB");
        assert_eq!(
            amount(3 * 1024 * 1024 * 1024 * 1024, Unit::Bytes),
            "3072 GB"
        );
    }
}
