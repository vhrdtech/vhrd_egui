//! What the pointer rests on, calmly: the item sticks while the pointer stays near it, and the dimming of the
//! rest starts after a delay and fades in and out.

use std::time::Duration;

/// Seconds the pointer rests on one item before the rest dims.
pub const HOVER_DELAY: f32 = 0.15;

/// Seconds the dimming takes to fade in and out.
pub const HOVER_FADE: f32 = 0.12;

/// Screen points off a node or edge within which the pointer keeps it hovered.
pub const HOVER_STICK: f32 = 10.0;

/// The hovered item, the one shown lit and how far the dimming has faded in.
///
/// `T` names an item of the canvas.
#[derive(Debug)]
pub struct Hover<T> {
    stuck: Option<T>,
    since: f64,
    shown: Option<T>,
    level: f32,
}

impl<T> Default for Hover<T> {
    fn default() -> Self {
        Self {
            stuck: None,
            since: 0.0,
            shown: None,
            level: 0.0,
        }
    }
}

/// What to draw this frame.
#[derive(Debug)]
pub struct Lit<'a, T> {
    /// The item lit with its neighbours.
    pub item: Option<&'a T>,
    /// How much of the dimming shows, 0 to 1.
    pub level: f32,
    /// When to draw again: now while the dimming fades, after the rest of the delay while it waits.
    pub repaint: Option<Duration>,
}

impl<T: Clone + PartialEq> Hover<T> {
    /// How far the dimming has faded in, 0 to 1.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Takes what the pointer is on (`raw`) and returns the hovered item: the earlier one while the pointer is
    /// still `near` it, else `raw`. `on_canvas`: the pointer is over the canvas. `near` is false for an item that
    /// holds others inside (a cluster), so it gives way to them at once.
    pub fn track(
        &mut self,
        now: f64,
        raw: Option<T>,
        on_canvas: bool,
        near: impl Fn(&T) -> bool,
    ) -> Option<T> {
        let keep = match &self.stuck {
            Some(s) if raw.as_ref() == Some(s) => true,
            Some(s) => on_canvas && near(s),
            None => false,
        };
        if !keep {
            self.stuck = raw;
            self.since = now;
        }
        self.stuck.clone()
    }

    /// Moves the dimming on by `dt`. `lit` shows at once and always (a caller's highlight); the hovered item
    /// shows after `delay` seconds of rest. Fading takes `fade` seconds.
    pub fn lit(
        &mut self,
        now: f64,
        dt: f32,
        delay: f32,
        fade: f32,
        highlight: Option<T>,
    ) -> Lit<'_, T> {
        let rest = (now - self.since) as f32;
        let mut wait = None;
        let target = match (highlight, &self.stuck) {
            (Some(h), _) => Some(h),
            (None, Some(s)) if rest >= delay => Some(s.clone()),
            (None, Some(_)) => {
                wait = Some(Duration::from_secs_f32((delay - rest).max(0.0)));
                None
            }
            (None, None) => None,
        };
        let step = if fade > 0.0 { dt / fade } else { 1.0 };
        let moving = if let Some(t) = target {
            self.shown = Some(t);
            self.level = (self.level + step).min(1.0);
            self.level < 1.0
        } else {
            self.level = (self.level - step).max(0.0);
            if self.level == 0.0 {
                self.shown = None;
            }
            self.level > 0.0
        };
        Lit {
            item: self.shown.as_ref(),
            level: self.level,
            repaint: if moving { Some(Duration::ZERO) } else { wait },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Item;

    fn node(s: &str) -> Option<Item> {
        Some(Item::Node(s.into()))
    }

    #[test]
    fn the_pointer_between_two_nodes_keeps_the_first() {
        let mut h = Hover::default();
        assert_eq!(h.track(0.0, node("a"), true, |_| true), node("a"));
        // Off both nodes, still near `a`.
        assert_eq!(h.track(0.1, None, true, |_| true), node("a"));
        // On `b` while near `a`: stays `a`.
        assert_eq!(h.track(0.2, node("b"), true, |_| true), node("a"));
        // Far from `a`: `b` takes over.
        assert_eq!(h.track(0.3, node("b"), true, |_| false), node("b"));
        // Leaving the canvas clears it.
        assert_eq!(h.track(0.4, None, false, |_| true), None);
    }

    #[test]
    fn a_cluster_gives_way_at_once() {
        let mut h = Hover::default();
        let near = |item: &Item| !matches!(item, Item::Cluster(_));
        h.track(0.0, Some(Item::Cluster("pc".into())), true, near);
        assert_eq!(h.track(0.1, node("a"), true, near), node("a"));
    }

    #[test]
    fn no_dimming_before_the_delay_then_a_fade() {
        let mut h = Hover::default();
        h.track(0.0, node("a"), true, |_| true);
        let l = h.lit(0.05, 0.016, 0.15, 0.12, None);
        assert_eq!((l.item, l.level), (None, 0.0));
        assert!(
            l.repaint.is_some_and(|d| d > Duration::ZERO),
            "waits for the rest of the delay"
        );
        let l = h.lit(0.16, 0.06, 0.15, 0.12, None);
        assert_eq!(l.item, node("a").as_ref());
        assert!((l.level - 0.5).abs() < 1e-5);
        let l = h.lit(0.3, 0.1, 0.15, 0.12, None);
        assert_eq!(l.level, 1.0);
        assert_eq!(l.repaint, None, "a full fade needs no frames");
        // The pointer leaves: it fades out and the item goes at 0.
        h.track(0.4, None, false, |_| false);
        let l = h.lit(0.4, 0.06, 0.15, 0.12, None);
        assert!(l.item.is_some() && (l.level - 0.5).abs() < 1e-5);
        let l = h.lit(0.5, 0.1, 0.15, 0.12, None);
        assert_eq!((l.item, l.level), (None, 0.0));
    }

    #[test]
    fn a_highlight_shows_without_the_delay() {
        let mut h = Hover::default();
        let l = h.lit(0.0, 0.2, 0.15, 0.12, node("a"));
        assert_eq!((l.item, l.level), (node("a").as_ref(), 1.0));
    }
}
