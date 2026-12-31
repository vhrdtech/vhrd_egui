//! The tag of the pointer on a ruler: how exact its value is, how it is written, and where it stands.

use crate::exact::Grid;
use crate::text::{APPROX, EXACT_DIGITS_MAX, THIN_SPACE, WallShape};

/// Between the pointer's time and its distance from the cursor, in points.
pub const BESIDE_GAP: f64 = 6.0;
/// The room the pointer's tag keeps from the cursor's flag, in points.
pub const FLAG_GAP: f64 = 2.0;
/// Seconds a point from which a time names the minute, and the day on a calendar.
const MINUTE_PX: f64 = 60.0;
const DAY_PX: f64 = 86_400.0;

/// The shape of the pointer's time: down to what `s_per_px` seconds a point tell apart.
pub fn shape(s_per_px: f64, g: &Grid, calendar: bool) -> WallShape {
    if calendar && s_per_px >= DAY_PX {
        WallShape::Day
    } else if s_per_px >= MINUTE_PX {
        WallShape::Minutes
    } else {
        WallShape::Fraction(digits(s_per_px, g))
    }
}

/// The last decimal place that tells two values `per_px` apart: a value read off a point is as exact as the point. `0.02`
/// gives -2.
pub fn last_place(per_px: f64) -> i32 {
    // a point of a round length keeps its digit whichever way its f64 was rounded
    let e = libm::log10(per_px.max(f64::MIN_POSITIVE) * (1.0 + 1e-9)).floor();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the decimal exponent of an f64"
    )]
    let place = e as i32;
    place
}

/// The decimals of a second that tell two points `s_per_px` seconds apart, down to what the clock counts.
pub fn digits(s_per_px: f64, g: &Grid) -> u32 {
    let most = g.digits().min(EXACT_DIGITS_MAX);
    u32::try_from(-last_place(s_per_px)).unwrap_or(0).min(most)
}

/// The reach of a tag `2 * half` long at `along`, held to the axis and beside `flag`, the
/// reach of the cursor's flag, where they would meet.
pub fn beside((along, half): (f64, f64), len: f64, flag: Option<(f64, f64)>) -> (f64, f64) {
    let hold = |at: f64| at.clamp(half, (len - half).max(half));
    let at = hold(along);
    let meets = flag.filter(|(a, b)| at + half + FLAG_GAP > *a && at - half - FLAG_GAP < *b);
    let at = meets.map_or(at, |(a, b)| {
        let (before, after) = (a - FLAG_GAP - half, b + FLAG_GAP + half);
        let sides = if along < f64::midpoint(a, b) {
            [before, after]
        } else {
            [after, before]
        };
        sides.into_iter().find(|s| hold(*s) == *s).unwrap_or(at)
    });
    (at - half, at + half)
}

/// `text` without the prefix `lead` (its own [APPROX] aside), keeping a leading [APPROX]; `None` where it does not
/// start with it.
pub fn past_lead(text: &str, lead: &str) -> Option<String> {
    let lead = lead.strip_prefix(APPROX).unwrap_or(lead);
    let (mark, rest) = match text.strip_prefix(APPROX) {
        Some(r) => ("~", r),
        None => ("", text),
    };
    Some(format!("{mark}{}", rest.strip_prefix(lead)?))
}

/// `text` on lines each of which `fits`, broken at spaces and thin spaces (dropped there) and, with `points`, after
/// a point; a piece too wide for any line stands on its own.
pub fn wrap(text: &str, fits: &dyn Fn(&str) -> bool, points: bool) -> String {
    let mut pieces: Vec<(String, Option<char>)> = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        match c {
            ' ' | THIN_SPACE => pieces.push((std::mem::take(&mut word), Some(c))),
            '.' if points => {
                word.push(c);
                pieces.push((std::mem::take(&mut word), None));
            }
            _ => word.push(c),
        }
    }
    if !word.is_empty() {
        pieces.push((word, None));
    }
    let (mut lines, mut line, mut sep): (Vec<String>, String, Option<char>) =
        (Vec::new(), String::new(), None);
    for (w, after) in pieces {
        let mut joined = line.clone();
        if let (false, Some(c)) = (joined.is_empty(), sep) {
            joined.push(c);
        }
        joined.push_str(&w);
        if line.is_empty() || fits(&joined) {
            line = joined;
        } else {
            lines.push(std::mem::replace(&mut line, w));
        }
        sep = after;
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.join("\n")
}
