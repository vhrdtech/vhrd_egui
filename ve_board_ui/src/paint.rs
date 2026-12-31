//! What a board draws itself: cards, cells, the ghost, guides and what it says.

use egui::{
    Align2, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, TextStyle, Ui, Vec2,
    pos2, vec2,
};
use ve_board::{Axis, Geometry, Guide};
use ve_theme::Tokens;
use ve_theme::icons::ph;

/// The most marks of the page's grid drawn along one side.
const MARKS_MAX: f32 = 200.0;

/// The card a block stands on.
pub(crate) fn card(painter: &Painter, t: &Tokens, rect: Rect, is_held: bool) {
    if is_held {
        painter.add(
            t.shadow
                .floating
                .as_shape(rect, CornerRadius::same(t.radius.m)),
        );
    }
    let line = Stroke::new(t.stroke.thin, t.colors.line);
    painter.rect(rect, t.radius.m, t.colors.surface, line, StrokeKind::Inside);
}

/// Where the held block will stand.
pub(crate) fn ghost(painter: &Painter, t: &Tokens, rect: Rect) {
    let ramp = &t.colors.status.info;
    painter.rect(
        rect,
        t.radius.m,
        ramp.soft,
        Stroke::new(t.stroke.medium, ramp.line),
        StrokeKind::Inside,
    );
}

/// The edge of a block while editing.
pub(crate) fn edge(painter: &Painter, t: &Tokens, rect: Rect, is_picked: bool, is_hot: bool) {
    let c = &t.colors;
    let stroke = if is_picked {
        Stroke::new(t.stroke.thick, c.focus)
    } else {
        Stroke::new(t.stroke.thin, if is_hot { c.focus } else { c.line_strong })
    };
    painter.rect_stroke(rect, t.radius.m, stroke, StrokeKind::Inside);
}

/// A mark at every corner of a cell in sight.
pub(crate) fn cells(painter: &Painter, t: &Tokens, origin: Pos2, geometry: &Geometry, rows: u32) {
    let step = vec2(geometry.column(), geometry.row.get());
    let half = geometry.gap / 2.0;
    let area = Rect::from_min_size(
        origin - Vec2::splat(half),
        vec2(
            geometry.width + 2.0 * half,
            geometry.height(rows) + 2.0 * half,
        ),
    );
    // The outermost corners lie beside the board, where another widget may be.
    let ground = Rect::from_min_size(origin, vec2(geometry.width, geometry.height(rows)));
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(ground));
    marks(&painter, t.colors.line_strong, area, step);
}

/// The free page: its edge and the points of its grid.
pub(crate) fn page(painter: &Painter, t: &Tokens, page: Rect, step: f32) {
    painter.rect_stroke(
        page,
        0.0,
        Stroke::new(t.stroke.thin, t.colors.line_strong),
        StrokeKind::Outside,
    );
    if step >= 1.0 {
        // Every fifth point or so: all of them would be a grey ground.
        let shown = step * (40.0 / step).ceil().max(1.0);
        marks(painter, t.colors.line_strong, page, Vec2::splat(shown));
    }
}

fn marks(painter: &Painter, color: Color32, area: Rect, step: Vec2) {
    let seen = painter.clip_rect().intersect(area);
    if !seen.is_positive() {
        return;
    }
    let first = ((seen.min - area.min) / step).ceil();
    let mut y = area.top() + first.y * step.y;
    let across = (seen.width() / step.x).min(MARKS_MAX);
    let down = (seen.height() / step.y).min(MARKS_MAX);
    let mut row = 0.0;
    while row <= down && y <= seen.bottom() + 0.5 {
        let mut x = area.left() + first.x * step.x;
        let mut column = 0.0;
        while column <= across && x <= seen.right() + 0.5 {
            painter.rect_filled(
                Rect::from_center_size(pos2(x, y), Vec2::splat(1.5)),
                0.0,
                color,
            );
            x += step.x;
            column += 1.0;
        }
        y += step.y;
        row += 1.0;
    }
}

/// The plus over what a click puts a new block into.
pub(crate) fn plus(ui: &Ui, t: &Tokens, rect: Rect) {
    let painter = ui.painter();
    let line = Stroke::new(t.stroke.thin, t.colors.focus);
    painter.rect(rect, t.radius.m, t.colors.hover, line, StrokeKind::Inside);
    let font = TextStyle::Button.resolve(ui.style());
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        ph::PLUS,
        font,
        t.colors.text,
    );
}

/// The thin lines a held block lines up with.
pub(crate) fn guides(painter: &Painter, t: &Tokens, origin: Pos2, guides: &[Guide]) {
    let stroke = Stroke::new(t.stroke.thin, t.colors.status.info.solid);
    for g in guides {
        let (at, from, to) = (g.at.get(), g.from.get(), g.to.get());
        let line = match g.axis {
            Axis::Across => [origin + vec2(from, at), origin + vec2(to, at)],
            Axis::Down => [origin + vec2(at, from), origin + vec2(at, to)],
        };
        painter.line_segment(line, stroke);
    }
}

/// A sentence at the foot of the board, over everything and in the way of nothing.
pub(crate) fn say(ui: &mut Ui, t: &Tokens, board: Rect, text: &str) {
    let width = (board.width() - 4.0 * t.space.m).max(40.0);
    let font = TextStyle::Body.resolve(ui.style());
    let galley = ui.fonts_mut(|f| f.layout(text.to_owned(), font, t.colors.text, width));
    let size = galley.size() + 2.0 * vec2(t.space.m, t.space.s);
    let rect = Rect::from_center_size(
        pos2(board.center().x, board.bottom() - t.space.l - size.y / 2.0),
        size,
    );
    let painter = ui.painter_at(board);
    painter.add(
        t.shadow
            .popup
            .as_shape(rect, CornerRadius::same(t.radius.m)),
    );
    let line = Stroke::new(t.stroke.thin, t.colors.line_strong);
    painter.rect(
        rect,
        t.radius.m,
        t.colors.surface_raised,
        line,
        StrokeKind::Inside,
    );
    ui.put(
        rect.shrink2(vec2(t.space.m, t.space.s)),
        egui::Label::new(galley).selectable(false),
    );
}

/// The mark of a locked block, at its bottom right.
pub(crate) fn lock(ui: &Ui, t: &Tokens, rect: Rect) {
    let font = TextStyle::Button.resolve(ui.style());
    let at = rect.right_bottom() - Vec2::splat(t.space.xs);
    ui.painter().text(
        at,
        Align2::RIGHT_BOTTOM,
        ph::LOCK_SIMPLE,
        font,
        t.colors.text_muted,
    );
}
