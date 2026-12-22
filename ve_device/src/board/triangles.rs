//! Fills an outline of any shape: egui fills only convex ones.

use egui::Pos2;

/// The corners of `outline` in threes, each a triangle inside it; `None` if it cannot be filled or encloses nothing.
///
/// Cuts one ear after the other, which is quadratic: an outline has some hundred corners.
pub(super) fn fill(outline: &[Pos2]) -> Option<Vec<u32>> {
    let doubled: f32 = (0..outline.len())
        .map(|k| {
            let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    if outline.len() < 3 || doubled.abs() < f32::EPSILON {
        return None;
    }
    let side = doubled.signum();
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut triangles = Vec::with_capacity(3 * outline.len());
    while left.len() > 2 {
        let count = left.len();
        let ear = (0..count).find(|&k| {
            let corners = [
                left[(k + count - 1) % count],
                left[k],
                left[(k + 1) % count],
            ];
            let [a, b, c] = corners.map(|i| outline[i]);
            let turn = side * cross(a, b, c);
            // a corner on a straight line is an ear with nothing in it
            turn >= 0.0
                && !left.iter().any(|i| {
                    let p = outline[*i];
                    ![a, b, c].contains(&p) && is_inside(p, [a, b, c], side)
                })
        })?;
        let corners = [
            left[(ear + count - 1) % count],
            left[ear],
            left[(ear + 1) % count],
        ];
        triangles.extend(corners.iter().filter_map(|i| u32::try_from(*i).ok()));
        left.remove(ear);
    }
    Some(triangles)
}

/// Twice the area of the triangle, positive where it turns clockwise on a screen.
fn cross(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn is_inside(p: Pos2, [a, b, c]: [Pos2; 3], side: f32) -> bool {
    side * cross(a, b, p) >= 0.0 && side * cross(b, c, p) >= 0.0 && side * cross(c, a, p) >= 0.0
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    fn area(outline: &[Pos2]) -> Option<f32> {
        let triangles = fill(outline)?;
        let of = |t: &[u32]| {
            cross(
                outline[t[0] as usize],
                outline[t[1] as usize],
                outline[t[2] as usize],
            )
        };
        Some(triangles.chunks(3).map(|t| of(t).abs() / 2.0).sum())
    }

    #[test]
    fn an_outline_with_a_notch_keeps_its_area() {
        // 10 by 10 without a notch of 4 by 5 in its left side, both ways round
        let mut outline = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [0.0, 10.0],
            [0.0, 8.0],
            [4.0, 8.0],
            [4.0, 3.0],
            [0.0, 3.0],
        ]
        .map(|[x, y]| pos2(x, y));
        assert_eq!(area(&outline), Some(80.0));
        outline.reverse();
        assert_eq!(area(&outline), Some(80.0));
    }

    #[test]
    fn a_line_has_no_inside() {
        assert_eq!(fill(&[pos2(0.0, 0.0), pos2(5.0, 0.0)]), None);
        let flat = [pos2(0.0, 0.0), pos2(5.0, 0.0), pos2(9.0, 0.0)];
        assert_eq!(fill(&flat), None);
    }
}
