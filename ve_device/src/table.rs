//! A table of a device's pins, channels or formats.

use egui::epaint::RectShape;
use egui::{Grid, Id, Label, Rect, Response, RichText, Sense, Shape, Ui, WidgetInfo, WidgetType};
use ve_theme::{Tokens, UiExt as _};

use crate::KEPT_OPACITY;

/// A column of a [`ChannelTable`].
#[derive(Clone, Copy, Debug)]
pub struct Column<'a> {
    title: &'a str,
    about: &'a str,
}

impl<'a> Column<'a> {
    /// A column titled `title`; `about` says what stands in it, on hover.
    pub fn new(title: &'a str, about: &'a str) -> Self {
        Self { title, about }
    }
}

/// A small table with a row per pin, channel or format, every row drawn. For hundreds of rows use egui_tabular.
pub struct ChannelTable<'a> {
    id_salt: Id,
    columns: &'a [Column<'a>],
}

impl<'a> ChannelTable<'a> {
    /// A table with `columns`, the first for the rows' names.
    pub fn new(id_salt: impl egui::AsIdSalt, columns: &'a [Column<'a>]) -> Self {
        Self {
            id_salt: Id::new("ve_device::ChannelTable").with(id_salt),
            columns,
        }
    }

    /// Draws the titles, then the rows `add` makes.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Rows<'_>) -> R) -> R {
        let t = Tokens::of_ui(ui);
        Grid::new(self.id_salt)
            .num_columns(self.columns.len())
            .spacing([t.space.m, t.space.xs])
            .show(ui, |ui| {
                for column in self.columns {
                    ui.muted_label(column.title).on_hover_text(column.about);
                }
                ui.end_row();
                add(&mut Rows { ui })
            })
            .inner
    }
}

/// A row of a [`ChannelTable`] before it is drawn.
pub struct TableRow<'a> {
    name: &'a str,
    selected: bool,
    pick: Option<&'a str>,
    disabled_because: Option<&'a str>,
}

impl<'a> TableRow<'a> {
    /// The row called `name`, which is unique in the table.
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            selected: false,
            pick: None,
            disabled_because: None,
        }
    }

    /// Whether this is the row in use.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Makes the row clickable; `about` says what a click does.
    pub fn pick(mut self, about: &'a str) -> Self {
        self.pick = Some(about);
        self
    }

    /// Fades the row and stops its click while there is a reason, shown on hover. The row stays in its place.
    pub fn disabled_because(mut self, why: Option<&'a str>) -> Self {
        self.disabled_because = why;
        self
    }
}

/// The rows of a [`ChannelTable`] while it is drawn.
pub struct Rows<'u> {
    ui: &'u mut Ui,
}

impl Rows<'_> {
    /// Draws `row`; `cells` fills the columns after the name, one call per column. The response is the whole row's.
    pub fn row(&mut self, row: TableRow<'_>, cells: impl FnOnce(&mut Cells<'_>)) -> Response {
        let ui = &mut *self.ui;
        let t = Tokens::of_ui(ui);
        let id = ui.id().with(("ve_device::TableRow", row.name));
        let can_pick = row.pick.is_some() && row.disabled_because.is_none();
        // The row's area of the last frame goes under the cells, so a control in a cell keeps its own clicks.
        let last = ui.data(|d| d.get_temp::<Rect>(id)).unwrap_or(Rect::NOTHING);
        let response = ui.interact(
            last,
            id,
            if can_pick {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        response.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::SelectableLabel,
                can_pick,
                row.selected,
                row.name,
            )
        });
        let behind = ui.painter().add(Shape::Noop);

        let opacity = ui.opacity();
        if row.disabled_because.is_some() {
            ui.multiply_opacity(KEPT_OPACITY);
        }
        let mut drawn = Cells {
            ui,
            rect: Rect::NOTHING,
            selectable: row.pick.is_none(),
        };
        drawn.mono(row.name);
        cells(&mut drawn);
        let rect = drawn.rect.expand(t.space.xs / 2.0);
        ui.set_opacity(opacity);
        ui.end_row();

        if rect != last {
            ui.data_mut(|d| d.insert_temp(id, rect));
            ui.ctx().request_discard("ve_device table row moved");
        }
        let fill = if row.selected {
            Some(t.colors.selection)
        } else {
            (can_pick && response.hovered()).then_some(t.colors.surface_raised)
        };
        if let Some(fill) = fill {
            ui.painter()
                .set(behind, RectShape::filled(rect, t.radius.s, fill));
        }
        match row.disabled_because.or(row.pick) {
            Some(text) => response.on_hover_text(text),
            None => response,
        }
    }
}

/// The cells of one row while it is drawn.
pub struct Cells<'u> {
    ui: &'u mut Ui,
    rect: Rect,
    selectable: bool,
}

impl Cells<'_> {
    /// A cell of plain text.
    pub fn text(&mut self, text: impl Into<RichText>) -> Response {
        let label = Label::new(text.into()).selectable(self.selectable);
        self.add(|ui| ui.add(label))
    }

    /// A cell of numbers, ids or formats, in the monospace face.
    pub fn mono(&mut self, text: impl Into<String>) -> Response {
        self.text(RichText::new(text).monospace())
    }

    /// A cell `add` draws: a control, a badge, several things side by side.
    pub fn add<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        let cell = self.ui.horizontal(add);
        self.rect |= cell.response.rect;
        cell.inner
    }
}
