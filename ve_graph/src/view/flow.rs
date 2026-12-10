//! Edge flow (GRAPH-5): dots that move along an edge from `from` to `to`, faster and denser with its rate.

use std::collections::HashMap;

use egui::{Pos2, Rect};

use super::paint::Geometry;
use crate::model::{EdgeId, Graph, Resolved};

/// Events a minute from which the flow no longer gets faster or denser.
pub const FLOW_RATE_CAP: f32 = 1000.0;

/// Cycles at which a phase wraps, to keep its precision.
const PHASE_WRAP: f32 = 4096.0;

/// How the dots of an edge with `rate` events a minute move: points a second and points between dots. Both go
/// on a log scale of the rate, capped at [`FLOW_RATE_CAP`]; a rate of 0, below it or no number has no flow.
pub fn flow_motion(rate: f32) -> Option<(f32, f32)> {
    if rate.is_nan() || rate <= 0.0 {
        return None;
    }
    let n = (rate.min(FLOW_RATE_CAP).ln_1p() / FLOW_RATE_CAP.ln_1p()).clamp(0.0, 1.0);
    Some((18.0 + 72.0 * n, 30.0 - 20.0 * n))
}

/// The phases of the edges that flow, in cycles of one dot spacing, kept across frames.
#[derive(Debug, Default)]
pub(super) struct Flow {
    phases: HashMap<EdgeId, f32>,
}

impl Flow {
    /// Moves the phases by `dt` and returns, for each drawn edge, its phase (`None` without flow), and whether
    /// an edge in view flows, so the canvas must draw again.
    pub fn advance(
        &mut self,
        dt: f32,
        graph: &Graph,
        r: &Resolved,
        geometry: &Geometry,
        rect: Rect,
    ) -> (Vec<Option<f32>>, bool) {
        let mut next = HashMap::new();
        let mut animating = false;
        let phases = r
            .edges
            .iter()
            .enumerate()
            .map(|(k, &(e, _, _))| {
                let (speed, spacing) = flow_motion(graph.edges()[e].flow)?;
                let id = Resolved::edge_id(graph, e);
                let mut phase = self.phases.get(&id).copied().unwrap_or(0.0);
                if in_view(&geometry.edges[k], rect) {
                    phase = (phase + dt * speed / spacing) % PHASE_WRAP;
                    animating = true;
                }
                next.insert(id, phase);
                Some(phase)
            })
            .collect();
        self.phases = next;
        (phases, animating)
    }

    /// The phase of edge `id`, in cycles; `None` when it has no flow.
    pub fn phase(&self, id: &EdgeId) -> Option<f32> {
        self.phases.get(id).copied()
    }
}

fn in_view(line: &[Pos2], rect: Rect) -> bool {
    line.iter().any(|p| rect.contains(*p))
        || line
            .windows(2)
            .any(|w| Rect::from_two_pos(w[0], w[1]).intersects(rect))
}

/// Calls `dot` with the position of each dot along `line` for an edge flowing at `rate`, moving from the line's
/// start to its end, `phase` cycles into the motion.
pub(super) fn dots(line: &[Pos2], rate: f32, phase: f32, mut dot: impl FnMut(Pos2)) {
    let Some((_, spacing)) = flow_motion(rate) else {
        return;
    };
    let mut s = phase.rem_euclid(1.0) * spacing;
    let mut walked = 0.0;
    for w in line.windows(2) {
        let len = w[0].distance(w[1]);
        while s <= walked + len {
            let t = if len > 0.0 { (s - walked) / len } else { 0.0 };
            dot(w[0].lerp(w[1], t));
            s += spacing;
        }
        walked += len;
    }
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    #[test]
    fn the_motion_grows_with_the_rate_up_to_a_cap() {
        assert_eq!(flow_motion(0.0), None);
        assert_eq!(flow_motion(f32::NAN), None);
        let (s1, d1) = flow_motion(1.0).unwrap();
        let (s2, d2) = flow_motion(60.0).unwrap();
        let (s3, d3) = flow_motion(FLOW_RATE_CAP).unwrap();
        assert!(s1 < s2 && s2 < s3);
        assert!(d1 > d2 && d2 > d3);
        assert_eq!(flow_motion(FLOW_RATE_CAP * 50.0), Some((s3, d3)));
        assert!(s2 / d2 > s1 / d1, "cycles a second grow too");
    }

    #[test]
    fn dots_sit_a_spacing_apart_and_move_on_with_the_phase() {
        let line = [pos2(0.0, 0.0), pos2(100.0, 0.0)];
        let (_, spacing) = flow_motion(10.0).unwrap();
        let mut at = Vec::new();
        dots(&line, 10.0, 0.0, |p| at.push(p.x));
        assert_eq!(at[0], 0.0);
        assert!((at[1] - spacing).abs() < 1e-3);
        let mut later = Vec::new();
        dots(&line, 10.0, 0.25, |p| later.push(p.x));
        assert!((later[0] - spacing * 0.25).abs() < 1e-3);
    }
}
