//! Box, block, sextant and braille characters and powerline separators as shapes, so that they join between cells
//! whatever the font (TERM-2, TERM-9).
//!
//! Every edge lies on a whole pixel of its cell, and two cells side by side compute the same edge. Only round
//! and slanted edges are smoothed.

use egui::{Color32, Mesh, Pos2, Rangef, Rect, Vec2, pos2, vec2};

/// The weight of a line that ends at one edge of its cell, as in [`ARMS`].
const NONE: u8 = 0;
const HEAVY: u8 = 2;
const DOUBLE: u8 = 3;

/// The arms of U+2500 to U+257F, a hex digit each: left, right, up, down. 1 is light, 2 heavy, 3 double. Zero is a
/// character that is not made of arms: a dashed line, a round corner or a diagonal.
#[rustfmt::skip]
const ARMS: [u16; 128] = [
    0x1100, 0x2200, 0x0011, 0x0022, 0x0000, 0x0000, 0x0000, 0x0000, // ─ ━ │ ┃ ┄ ┅ ┆ ┇
    0x0000, 0x0000, 0x0000, 0x0000, 0x0101, 0x0201, 0x0102, 0x0202, // ┈ ┉ ┊ ┋ ┌ ┍ ┎ ┏
    0x1001, 0x2001, 0x1002, 0x2002, 0x0110, 0x0210, 0x0120, 0x0220, // ┐ ┑ ┒ ┓ └ ┕ ┖ ┗
    0x1010, 0x2010, 0x1020, 0x2020, 0x0111, 0x0211, 0x0121, 0x0112, // ┘ ┙ ┚ ┛ ├ ┝ ┞ ┟
    0x0122, 0x0221, 0x0212, 0x0222, 0x1011, 0x2011, 0x1021, 0x1012, // ┠ ┡ ┢ ┣ ┤ ┥ ┦ ┧
    0x1022, 0x2021, 0x2012, 0x2022, 0x1101, 0x2101, 0x1201, 0x2201, // ┨ ┩ ┪ ┫ ┬ ┭ ┮ ┯
    0x1102, 0x2102, 0x1202, 0x2202, 0x1110, 0x2110, 0x1210, 0x2210, // ┰ ┱ ┲ ┳ ┴ ┵ ┶ ┷
    0x1120, 0x2120, 0x1220, 0x2220, 0x1111, 0x2111, 0x1211, 0x2211, // ┸ ┹ ┺ ┻ ┼ ┽ ┾ ┿
    0x1121, 0x1112, 0x1122, 0x2121, 0x1221, 0x2112, 0x1212, 0x2221, // ╀ ╁ ╂ ╃ ╄ ╅ ╆ ╇
    0x2212, 0x2122, 0x1222, 0x2222, 0x0000, 0x0000, 0x0000, 0x0000, // ╈ ╉ ╊ ╋ ╌ ╍ ╎ ╏
    0x3300, 0x0033, 0x0301, 0x0103, 0x0303, 0x3001, 0x1003, 0x3003, // ═ ║ ╒ ╓ ╔ ╕ ╖ ╗
    0x0310, 0x0130, 0x0330, 0x3010, 0x1030, 0x3030, 0x0311, 0x0133, // ╘ ╙ ╚ ╛ ╜ ╝ ╞ ╟
    0x0333, 0x3011, 0x1033, 0x3033, 0x3301, 0x1103, 0x3303, 0x3310, // ╠ ╡ ╢ ╣ ╤ ╥ ╦ ╧
    0x1130, 0x3330, 0x3311, 0x1133, 0x3333, 0x0000, 0x0000, 0x0000, // ╨ ╩ ╪ ╫ ╬ ╭ ╮ ╯
    0x0000, 0x0000, 0x0000, 0x0000, 0x1000, 0x0010, 0x0100, 0x0001, // ╰ ╱ ╲ ╳ ╴ ╵ ╶ ╷
    0x2000, 0x0020, 0x0200, 0x0002, 0x1200, 0x0012, 0x2100, 0x0021, // ╸ ╹ ╺ ╻ ╼ ╽ ╾ ╿
];

/// The quarters of U+2596 to U+259F: 1 upper left, 2 upper right, 4 lower left, 8 lower right.
const QUARTERS: [u8; 10] = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14];

/// Straight pieces in a round corner.
const ARC_STEPS: u8 = 8;

/// Straight pieces in the half circle of a separator.
const HALF_CIRCLE_STEPS: u8 = 24;

/// Draws `symbol` into `cell` when it is one of the characters drawn as shapes, and says whether it did.
///
/// The shapes are untextured, so they may share `mesh` with the glyphs of a galley.
pub(crate) fn draw(
    mesh: &mut Mesh,
    cell: Rect,
    symbol: char,
    ink: Color32,
    pixels_per_point: f32,
) -> bool {
    if !matches!(symbol,
        '\u{23BF}'
            | '\u{2500}'..='\u{259F}'
            | '\u{2800}'..='\u{28FF}'
            | '\u{E0B0}'..='\u{E0BF}'
            | '\u{1FB00}'..='\u{1FB3B}')
    {
        return false;
    }
    let size = (cell.size() * pixels_per_point).round();
    let mut pen = Pen {
        mesh,
        corner: cell.min,
        size,
        point: 1.0 / pixels_per_point,
        light: (size.y / 14.0).round().max(1.0),
        ink,
    };
    // Every block below holds at most 256 characters, so an offset in it fits a byte.
    let from = |first: u32| u8::try_from(u32::from(symbol).saturating_sub(first)).unwrap_or(0);
    match symbol {
        '\u{23BF}' => pen.foot(),
        '\u{2500}'..='\u{257F}' => pen.line(from(0x2500)),
        '\u{2580}'..='\u{259F}' => pen.block(from(0x2580)),
        '\u{2800}'..='\u{28FF}' => pen.braille(from(0x2800)),
        '\u{E0B0}'..='\u{E0BF}' => pen.separator(from(0xE0B0)),
        _ => pen.sextant(from(0x1FB00)),
    }
    true
}

/// Draws into one cell, in whole pixels from its top left.
struct Pen<'a> {
    mesh: &'a mut Mesh,
    /// The cell's top left, in points.
    corner: Pos2,
    /// The cell's size, in pixels.
    size: Vec2,
    /// The points of one pixel.
    point: f32,
    /// The width of a light line, in pixels.
    light: f32,
    ink: Color32,
}

/// One arm of a line character, and the arms it meets in the middle of the cell. `near` is the crossing arm at the
/// low end across it: the upper one of a level arm, the left one of an upright arm.
#[derive(Clone, Copy)]
struct Arm {
    weight: u8,
    near: u8,
    far: u8,
    opposite: u8,
    /// Whether it runs from the middle to the right or lower edge.
    is_forward: bool,
}

/// Where the one or two lines of an arm of `weight` lie across `length` pixels; both the same for a single line.
fn lanes(weight: u8, length: f32, light: f32) -> [Rangef; 2] {
    let centred = |thick: f32| {
        let start = ((length - thick) / 2.0).floor().max(0.0);
        Rangef::new(start, start + thick)
    };
    match weight {
        HEAVY => [centred(2.0 * light); 2],
        DOUBLE => {
            let both = centred(3.0 * light);
            [
                Rangef::new(both.min, both.min + light),
                Rangef::new(both.max - light, both.max),
            ]
        }
        _ => [centred(light); 2],
    }
}

/// `eighths` of `length` pixels, at least one pixel.
fn part(length: f32, eighths: u8) -> f32 {
    (length * f32::from(eighths) / 8.0).round().max(1.0)
}

impl Arm {
    /// The two lines of the arm: each its reach along the arm and its lane across it.
    fn lines(self, along: f32, across: f32, light: f32) -> [(Rangef, Rangef); 2] {
        let [near_lane, far_lane] = lanes(self.weight, across, light);
        let [first, last] = lanes(self.near.max(self.far), along, light);
        // A line stops at the crossing line that faces it where that one goes on, else it reaches the outer one.
        let [near_stops, far_stops] = if self.weight == DOUBLE {
            [self.near != NONE, self.far != NONE]
        } else {
            let is_side = self.near != NONE && self.far != NONE && self.opposite == NONE;
            [is_side; 2]
        };
        let reach = |stops: bool| match (self.is_forward, stops) {
            (true, true) => Rangef::new(last.min, along),
            (true, false) => Rangef::new(first.min, along),
            (false, true) => Rangef::new(0.0, first.max),
            (false, false) => Rangef::new(0.0, last.max),
        };
        [(reach(near_stops), near_lane), (reach(far_stops), far_lane)]
    }
}

impl Pen<'_> {
    /// Fills whole pixels of the cell.
    fn fill(&mut self, x: Rangef, y: Rangef) {
        let x = x.intersection(Rangef::new(0.0, self.size.x));
        let y = y.intersection(Rangef::new(0.0, self.size.y));
        if x.span() <= 0.0 || y.span() <= 0.0 {
            return;
        }
        let rect = Rect::from_min_max(self.at(pos2(x.min, y.min)), self.at(pos2(x.max, y.max)));
        self.mesh.add_colored_rect(rect, self.ink);
    }

    /// The point at `pixel` of the cell.
    fn at(&self, pixel: Pos2) -> Pos2 {
        self.corner + pixel.to_vec2() * self.point
    }

    /// U+2500 to U+257F.
    fn line(&mut self, offset: u8) {
        match offset {
            0x04..=0x07 => self.dashes(3, offset % 4),
            0x08..=0x0B => self.dashes(4, offset % 4),
            0x4C..=0x4F => self.dashes(2, offset % 4),
            0x6D => self.corner_to(vec2(1.0, 1.0)),
            0x6E => self.corner_to(vec2(-1.0, 1.0)),
            0x6F => self.corner_to(vec2(-1.0, -1.0)),
            0x70 => self.corner_to(vec2(1.0, -1.0)),
            0x71 => self.rising(),
            0x72 => self.falling(),
            0x73 => {
                self.rising();
                self.falling();
            }
            _ => self.arms(ARMS.get(usize::from(offset)).copied().unwrap_or(0)),
        }
    }

    fn arms(&mut self, arms: u16) {
        let [sides, ends] = arms.to_be_bytes();
        let [left, right, up, down] = [sides >> 4, sides & 0xF, ends >> 4, ends & 0xF];
        let arm = |weight, [near, far, opposite]: [u8; 3], is_forward| Arm {
            weight,
            near,
            far,
            opposite,
            is_forward,
        };
        let level = [
            arm(left, [up, down, right], false),
            arm(right, [up, down, left], true),
        ];
        let upright = [
            arm(up, [left, right, down], false),
            arm(down, [left, right, up], true),
        ];
        let (width, height) = (self.size.x, self.size.y);
        for arm in level.into_iter().filter(|arm| arm.weight != NONE) {
            for (reach, lane) in arm.lines(width, height, self.light) {
                self.fill(reach, lane);
            }
        }
        for arm in upright.into_iter().filter(|arm| arm.weight != NONE) {
            for (reach, lane) in arm.lines(height, width, self.light) {
                self.fill(lane, reach);
            }
        }
    }

    /// A line of `count` dashes, each with its gap after it, so that the next cell goes on in step. `kind` is the
    /// order they have in Unicode: level light, level heavy, upright light, upright heavy.
    fn dashes(&mut self, count: u8, kind: u8) {
        let weight = 1 + kind % 2;
        let is_level = kind < 2;
        let (width, height) = (self.size.x, self.size.y);
        let (along, across) = if is_level {
            (width, height)
        } else {
            (height, width)
        };
        let [lane, _] = lanes(weight, across, self.light);
        let slot = along / f32::from(count);
        let gap = (slot / 3.0).round().max(1.0);
        for dash in 0..count {
            let start = (slot * f32::from(dash)).round();
            let end = (slot * f32::from(dash + 1)).round() - gap;
            let reach = Rangef::new(start, end.max(start + 1.0));
            if is_level {
                self.fill(reach, lane);
            } else {
                self.fill(lane, reach);
            }
        }
    }

    /// A round corner from the middle of the cell's edge at `side.x` to that at `side.y`; 1 is right or down.
    fn corner_to(&mut self, side: Vec2) {
        let [column, _] = lanes(1, self.size.x, self.light);
        let [row, _] = lanes(1, self.size.y, self.light);
        let radius = (self.size.min_elem() / 2.0).floor();
        let middle = pos2(column.center(), row.center());
        let centre = middle + side * radius;
        let arc: Vec<(Pos2, Vec2)> = (0..=ARC_STEPS)
            .map(|step| {
                let turn = f32::from(step) / f32::from(ARC_STEPS) * std::f32::consts::FRAC_PI_2;
                let out = -side * vec2(turn.cos(), turn.sin());
                (centre + out * radius, out)
            })
            .collect();
        self.smooth(&arc);
        let rest = |from: f32, side: f32, length: f32| {
            if side > 0.0 {
                Rangef::new(from, length)
            } else {
                Rangef::new(0.0, from)
            }
        };
        self.fill(rest(centre.x, side.x, self.size.x), row);
        self.fill(column, rest(centre.y, side.y, self.size.y));
    }

    /// U+23BF: a line down the middle and along the bottom to the right.
    fn foot(&mut self) {
        let (width, height) = (self.size.x, self.size.y);
        let [column, _] = lanes(1, width, self.light);
        self.fill(column, Rangef::new(0.0, height));
        self.fill(
            Rangef::new(column.max, width),
            Rangef::new(height - self.light, height),
        );
    }

    fn rising(&mut self) {
        self.diagonal(pos2(0.0, self.size.y), pos2(self.size.x, 0.0));
    }

    fn falling(&mut self) {
        self.diagonal(Pos2::ZERO, self.size.to_pos2());
    }

    fn diagonal(&mut self, from: Pos2, to: Pos2) {
        let out = (to - from).normalized().rot90();
        self.smooth(&[(from, out), (to, out)]);
    }

    /// A light line with smooth sides through `points`, each with its direction across the line.
    fn smooth(&mut self, points: &[(Pos2, Vec2)]) {
        let half = self.light / 2.0;
        let sides = [
            (half + 0.5, Color32::TRANSPARENT),
            (half - 0.5, self.ink),
            (0.5 - half, self.ink),
            (-half - 0.5, Color32::TRANSPARENT),
        ];
        let mut last = None;
        for (point, out) in points {
            // A row's mesh is far from the end of u32.
            let Ok(first) = u32::try_from(self.mesh.vertices.len()) else {
                return;
            };
            for (away, color) in sides {
                let at = self.at(*point + *out * away);
                self.mesh.colored_vertex(at, color);
            }
            if let Some(last) = last.replace(first) {
                for side in 0..3 {
                    let [a, b] = [last + side, first + side];
                    self.mesh.add_triangle(a, a + 1, b);
                    self.mesh.add_triangle(a + 1, b, b + 1);
                }
            }
        }
    }

    /// U+2580 to U+259F.
    fn block(&mut self, offset: u8) {
        let (width, height) = (self.size.x, self.size.y);
        let (all_x, all_y) = (Rangef::new(0.0, width), Rangef::new(0.0, height));
        let lower = |eighths| Rangef::new(height - part(height, eighths), height);
        let left = |eighths| Rangef::new(0.0, part(width, eighths));
        match offset {
            0x00 => self.fill(all_x, Rangef::new(0.0, lower(4).min)),
            0x01..=0x08 => self.fill(all_x, lower(offset)),
            0x09..=0x0F => self.fill(left(0x10 - offset), all_y),
            0x10 => self.fill(Rangef::new(left(4).max, width), all_y),
            0x11..=0x13 => {
                self.ink = self.ink.gamma_multiply(f32::from(offset - 0x10) / 4.0);
                self.fill(all_x, all_y);
            }
            0x14 => self.fill(all_x, Rangef::new(0.0, part(height, 1))),
            0x15 => self.fill(Rangef::new(width - part(width, 1), width), all_y),
            _ => {
                let index = usize::from(offset.saturating_sub(0x16));
                self.quarters(QUARTERS.get(index).copied().unwrap_or(0));
            }
        }
    }

    fn quarters(&mut self, quarters: u8) {
        let (width, height) = (self.size.x, self.size.y);
        let (middle_x, middle_y) = (part(width, 4), height - part(height, 4));
        let columns = [Rangef::new(0.0, middle_x), Rangef::new(middle_x, width)];
        let rows = [Rangef::new(0.0, middle_y), Rangef::new(middle_y, height)];
        let cells = rows.into_iter().flat_map(|y| columns.map(|x| (x, y)));
        for (bit, (x, y)) in (0u8..).zip(cells) {
            if quarters & (1 << bit) != 0 {
                self.fill(x, y);
            }
        }
    }

    /// U+E0B0 to U+E0BF, the separators of powerline: a filled one is followed by its outline.
    fn separator(&mut self, offset: u8) {
        let (width, height) = (self.size.x, self.size.y);
        let is_filled = offset.is_multiple_of(2);
        match offset {
            0x00..=0x03 => {
                let is_left = offset < 2;
                // The tip of an outline stays inside the cell.
                let reach = if is_filled { width } else { width - self.light };
                let across = |x: f32| if is_left { x } else { width - x };
                let tip = pos2(across(reach), height / 2.0);
                let ends = [pos2(across(0.0), 0.0), pos2(across(0.0), height)];
                if is_filled {
                    self.beside(&with_normals(&[ends[0], tip, ends[1]]), is_left);
                } else {
                    self.smooth(&with_normals(&[ends[0], tip]));
                    self.smooth(&with_normals(&[tip, ends[1]]));
                }
            }
            0x04..=0x07 => {
                let is_left = offset < 6;
                let edge =
                    self.half_circle(is_left, if is_filled { 0.0 } else { self.light / 2.0 });
                if is_filled {
                    self.beside(&edge, is_left);
                } else {
                    self.smooth(&edge);
                }
            }
            _ => {
                let is_falling = matches!(offset, 0x08 | 0x09 | 0x0E | 0x0F);
                let (top, bottom) = if is_falling {
                    (0.0, width)
                } else {
                    (width, 0.0)
                };
                let edge = with_normals(&[pos2(top, 0.0), pos2(bottom, height)]);
                if is_filled {
                    self.beside(&edge, matches!(offset, 0x08 | 0x0C));
                } else {
                    self.smooth(&edge);
                }
            }
        }
    }

    /// Half an ellipse from the top to the bottom of the cell, `inset` pixels inside it, with its flat side at the left
    /// or the right edge.
    fn half_circle(&self, is_left: bool, inset: f32) -> Vec<(Pos2, Vec2)> {
        let radius = vec2(self.size.x - inset, self.size.y / 2.0 - inset);
        let side = if is_left { 1.0 } else { -1.0 };
        let flat = if is_left { 0.0 } else { self.size.x };
        (0..=HALF_CIRCLE_STEPS)
            .map(|step| {
                let turn =
                    (f32::from(step) / f32::from(HALF_CIRCLE_STEPS) - 0.5) * std::f32::consts::PI;
                let (sin, cos) = turn.sin_cos();
                let at = pos2(
                    flat + side * radius.x * cos,
                    self.size.y / 2.0 + radius.y * sin,
                );
                (at, vec2(side * cos / radius.x, sin / radius.y).normalized())
            })
            .collect()
    }

    /// Fills the cell from its left or right edge to `edge`, which runs from the top to the bottom, each point with its
    /// direction across. The edge is smooth and stays in the cell.
    fn beside(&mut self, edge: &[(Pos2, Vec2)], is_left: bool) {
        let whole = Rect::from_min_size(Pos2::ZERO, self.size);
        let flat = if is_left { 0.0 } else { self.size.x };
        let mut last = None;
        for (point, across) in edge {
            let is_outward = (across.x > 0.0) == is_left;
            let out = if is_outward { *across } else { -*across };
            let inner = whole.clamp(*point - out * 0.5);
            // A row's mesh is far from the end of u32.
            let Ok(first) = u32::try_from(self.mesh.vertices.len()) else {
                return;
            };
            for (pixel, color) in [
                (pos2(flat, inner.y), self.ink),
                (inner, self.ink),
                (whole.clamp(*point + out * 0.5), Color32::TRANSPARENT),
            ] {
                self.mesh.colored_vertex(self.at(pixel), color);
            }
            if let Some(last) = last.replace(first) {
                for side in 0..2 {
                    let [a, b] = [last + side, first + side];
                    self.mesh.add_triangle(a, a + 1, b);
                    self.mesh.add_triangle(a + 1, b, b + 1);
                }
            }
        }
    }

    /// U+1FB00 to U+1FB3B: two columns of three blocks, a bit each. The patterns that other blocks have are left out.
    fn sextant(&mut self, offset: u8) {
        const LEFT_HALF: u8 = 21;
        const RIGHT_HALF: u8 = 42;
        let mut blocks = offset + 1;
        blocks += u8::from(blocks >= LEFT_HALF);
        blocks += u8::from(blocks >= RIGHT_HALF);
        let middle = part(self.size.x, 4);
        let columns = [Rangef::new(0.0, middle), Rangef::new(middle, self.size.x)];
        let third = |count: f32| (self.size.y * count / 3.0).round();
        let rows = [0.0, 1.0, 2.0].map(|row| Rangef::new(third(row), third(row + 1.0)));
        let cells = rows.into_iter().flat_map(|y| columns.map(|x| (x, y)));
        for (bit, (x, y)) in (0u8..).zip(cells) {
            if blocks & (1 << bit) != 0 {
                self.fill(x, y);
            }
        }
    }

    /// U+2800 to U+28FF: `dots` has a bit per dot, down the left column, down the right one, then the lowest two.
    fn braille(&mut self, dots: u8) {
        const PLACES: [(f32, f32); 8] = [
            (1.0, 1.0),
            (1.0, 3.0),
            (1.0, 5.0),
            (3.0, 1.0),
            (3.0, 3.0),
            (3.0, 5.0),
            (1.0, 7.0),
            (3.0, 7.0),
        ];
        let step = vec2(self.size.x / 4.0, self.size.y / 8.0);
        let size = step.min_elem().round().max(1.0);
        for (bit, (x, y)) in (0u8..).zip(PLACES) {
            if dots & (1 << bit) != 0 {
                let start = (vec2(x, y) * step - Vec2::splat(size / 2.0)).round();
                self.fill(
                    Rangef::new(start.x, start.x + size),
                    Rangef::new(start.y, start.y + size),
                );
            }
        }
    }
}

/// `points` of a line, each with the direction across it: the middle one of its two pieces at a bend.
fn with_normals(points: &[Pos2]) -> Vec<(Pos2, Vec2)> {
    let across: Vec<Vec2> = points
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).normalized().rot90())
        .collect();
    let at = |index: usize| across.get(index).copied().unwrap_or_default();
    (0..)
        .zip(points)
        .map(|(index, point)| {
            let before = if index == 0 {
                Vec2::ZERO
            } else {
                at(index - 1)
            };
            (*point, (before + at(index)).normalized())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sextants_fill_the_blocks_of_their_number() {
        let size = (vec2(8.0, 18.0), 1.0);
        let block = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(4.0, 6.0));
        assert_eq!(fills('\u{1FB00}', size), [block(0.0, 0.0)]);
        // The first after each pattern that is left out, and the last.
        assert_eq!(fills('\u{1FB14}', size).len(), 3);
        assert_eq!(fills('\u{1FB28}', size).len(), 4);
        assert_eq!(fills('\u{1FB3B}', size).len(), 5);
        assert!(!fills('\u{1FB3B}', size).contains(&block(0.0, 0.0)));
    }

    /// Cells as fonts give them at the scales 1, 1.25, 1.5 and 2, in pixels.
    const CELLS: [(Vec2, f32); 5] = [
        (vec2(8.0, 17.0), 1.0),
        (vec2(9.0, 20.0), 1.25),
        (vec2(10.0, 21.0), 1.25),
        (vec2(12.0, 25.0), 1.5),
        (vec2(16.0, 34.0), 2.0),
    ];

    /// What `symbol` fills, in pixels of its cell. Only for characters without smooth lines.
    fn fills(symbol: char, (size, scale): (Vec2, f32)) -> Vec<Rect> {
        let mut mesh = Mesh::default();
        let cell = Rect::from_min_size(Pos2::ZERO, size / scale);
        assert!(draw(&mut mesh, cell, symbol, Color32::WHITE, scale));
        assert!(mesh.is_valid());
        let corners = |quad: &[egui::epaint::Vertex]| {
            let points: Vec<Pos2> = quad
                .iter()
                .map(|v| (v.pos.to_vec2() * scale).to_pos2())
                .collect();
            Rect::from_points(&points)
        };
        mesh.vertices.chunks(4).map(corners).collect()
    }

    fn is_close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    /// The pieces of the left, right, upper and lower edge that `symbol` fills, in pixels from the edge's start.
    fn edges(symbol: char, cell: (Vec2, f32)) -> [Vec<(i32, i32)>; 4] {
        let fills = fills(symbol, cell);
        #[expect(clippy::cast_possible_truncation, reason = "a pixel of a small cell")]
        let whole = |range: Rangef| (range.min.round() as i32, range.max.round() as i32);
        let on = |is_on: &dyn Fn(&Rect) -> bool, piece: &dyn Fn(&Rect) -> Rangef| {
            let mut pieces: Vec<_> = fills
                .iter()
                .filter(|r| is_on(r))
                .map(|r| whole(piece(r)))
                .collect();
            pieces.sort_unstable();
            pieces.dedup();
            pieces
        };
        let size = cell.0;
        [
            on(&|r| is_close(r.min.x, 0.0), &|r| r.y_range()),
            on(&|r| is_close(r.max.x, size.x), &|r| r.y_range()),
            on(&|r| is_close(r.min.y, 0.0), &|r| r.x_range()),
            on(&|r| is_close(r.max.y, size.y), &|r| r.x_range()),
        ]
    }

    fn line_characters() -> impl Iterator<Item = (char, [u8; 4])> {
        ('\u{2500}'..='\u{257F}')
            .zip(ARMS)
            .filter(|(_, arms)| *arms != 0)
            .map(|(symbol, arms)| {
                let [sides, ends] = arms.to_be_bytes();
                (symbol, [sides >> 4, sides & 0xF, ends >> 4, ends & 0xF])
            })
    }

    #[test]
    fn a_line_reaches_the_edges_it_names_and_joins_the_next_cell_there() {
        // What each weight fills of an edge, by the plain lines.
        let plain = [' ', '─', '━', '═'];
        let upright = [' ', '│', '┃', '║'];
        for cell in CELLS {
            for (symbol, arms) in line_characters() {
                let edges = edges(symbol, cell);
                for (index, (weight, filled)) in arms.into_iter().zip(edges).enumerate() {
                    let like = (if index < 2 { plain } else { upright })[usize::from(weight)];
                    let expected = if weight == NONE {
                        Vec::new()
                    } else {
                        let [left, _, up, _] = self::edges(like, cell);
                        if index < 2 { left } else { up }
                    };
                    assert_eq!(filled, expected, "{symbol} at edge {index} of {cell:?}");
                }
            }
        }
    }

    #[test]
    fn every_line_is_one_piece() {
        // From the first piece, touching pieces are taken until no more come; none is left.
        for cell in CELLS {
            for (symbol, arms) in line_characters() {
                let mut rest = fills(symbol, cell);
                let mut joined = vec![rest.remove(0)];
                while let Some(at) = rest
                    .iter()
                    .position(|r| joined.iter().any(|j| j.expand(0.01).intersects(*r)))
                {
                    joined.push(rest.remove(at));
                }
                // A double line without a junction is two lines, and so are the parts of a double crossing.
                let has_double = arms.contains(&DOUBLE);
                assert!(
                    rest.is_empty() || has_double,
                    "{symbol} in {cell:?}: {rest:?}"
                );
            }
        }
    }

    #[test]
    fn a_double_corner_keeps_its_inner_and_outer_line_apart() {
        for cell in CELLS {
            let fills = fills('╔', cell);
            // The middle of the pixel at or just before the cell's middle.
            let middle = |length: f32| (length / 2.0).floor() - 0.5 + length % 2.0;
            let is_filled = |x: f32, y: f32| fills.iter().any(|r| r.contains(pos2(x, y)));
            let (wide, tall) = (cell.0.x - 0.5, cell.0.y - 0.5);
            // Between the two lines, at the right and at the lower edge, nothing is filled.
            let [_, right, _, down] = edges('╔', cell);
            assert_eq!((right.len(), down.len()), (2, 2), "{cell:?}");
            assert!(!is_filled(wide, middle(cell.0.y)), "{cell:?}");
            assert!(!is_filled(middle(cell.0.x), tall), "{cell:?}");
        }
    }

    #[test]
    fn halves_and_quarters_fill_the_cell_together() {
        for cell in CELLS {
            for pair in [
                ['▀', '▄'],
                ['▌', '▐'],
                ['▚', '▞'],
                ['▙', '▝'],
                ['▛', '▗'],
                ['▜', '▖'],
                ['▟', '▘'],
            ] {
                let area: f32 = pair
                    .into_iter()
                    .flat_map(|symbol| fills(symbol, cell))
                    .map(|r| r.area())
                    .sum();
                let whole = cell.0.x * cell.0.y;
                assert!(
                    (area - whole).abs() < 0.5,
                    "{pair:?} in {cell:?}: {area} of {whole}"
                );
            }
        }
    }

    #[test]
    fn eighths_grow_to_the_full_block() {
        for cell in CELLS {
            let mut last = 0.0;
            for symbol in '▁'..='█' {
                let [bar] = fills(symbol, cell)[..] else {
                    panic!("{symbol} is one bar");
                };
                assert!(
                    bar.height() > last && is_close(bar.max.y, cell.0.y),
                    "{symbol}"
                );
                last = bar.height();
            }
            assert!(is_close(last, cell.0.y));
        }
    }

    #[test]
    fn braille_draws_a_dot_for_each_bit_inside_the_cell() {
        for (symbol, bits) in ('\u{2800}'..='\u{28FF}').zip(0u32..) {
            for cell in CELLS {
                let dots = fills(symbol, cell);
                assert_eq!(dots.len(), bits.count_ones() as usize, "{symbol}");
                let whole = Rect::from_min_size(Pos2::ZERO, cell.0).expand(0.01);
                assert!(dots.iter().all(|dot| whole.contains_rect(*dot)), "{symbol}");
                let apart = |i: usize| {
                    dots.iter()
                        .skip(i + 1)
                        .all(|b| !dots[i].shrink(0.1).intersects(*b))
                };
                assert!((0..dots.len()).all(apart), "{symbol} in {cell:?}");
            }
        }
    }

    #[test]
    fn round_corners_and_diagonals_reach_their_edges() {
        for (size, scale) in CELLS {
            for (symbol, ends) in [
                ('╭', [vec2(1.0, 0.5), vec2(0.5, 1.0)]),
                ('╮', [vec2(0.0, 0.5), vec2(0.5, 1.0)]),
                ('╯', [vec2(0.0, 0.5), vec2(0.5, 0.0)]),
                ('╰', [vec2(1.0, 0.5), vec2(0.5, 0.0)]),
                ('╱', [vec2(0.0, 1.0), vec2(1.0, 0.0)]),
                ('╲', [vec2(0.0, 0.0), vec2(1.0, 1.0)]),
            ] {
                let mut mesh = Mesh::default();
                let cell = Rect::from_min_size(Pos2::ZERO, size / scale);
                assert!(draw(&mut mesh, cell, symbol, Color32::WHITE, scale));
                assert!(mesh.is_valid());
                for end in ends {
                    let end = (end * cell.size()).to_pos2();
                    let nearest = mesh.vertices.iter().map(|v| v.pos.distance(end) * scale);
                    let nearest = nearest.fold(f32::INFINITY, f32::min);
                    assert!(nearest <= 2.0, "{symbol} ends {nearest} px from {end:?}");
                }
            }
        }
    }

    #[test]
    fn a_letter_is_left_to_the_font() {
        let mut mesh = Mesh::default();
        let cell = Rect::from_min_size(Pos2::ZERO, vec2(8.0, 17.0));
        assert!(!draw(&mut mesh, cell, 'a', Color32::WHITE, 1.0));
        assert!(mesh.is_empty());
    }
}
