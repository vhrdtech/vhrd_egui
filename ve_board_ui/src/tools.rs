//! What stands on a block while editing: more, the gear and the cross; and the menus.

use egui::{Align, FocusDirection, Layout, Popup, Rect, Response, Ui, UiBuilder, Vec2, vec2};
use ve_board::{
    Area, BlockId, BlockRef, Board, Change, Editor, Extent, Frame, KindId, Layer, Place, Span,
};
use ve_i18n::t;
use ve_theme::icons::ph;
use ve_theme::menu::{IconButton, Picture};
use ve_theme::{ActionButton, Tokens};

use crate::words;

/// The side of a tool, as [`IconButton`] has it, and of its picture.
const TOOL: f32 = 26.0;
const PICTURE: f32 = 15.0;

/// What a person asked for on a block.
#[derive(Clone, Debug)]
pub(crate) enum Act<D> {
    Do(Change<D>),
    Settings(BlockId),
}

/// The block the tools are for.
pub(crate) struct Held<'a, D> {
    pub(crate) editor: &'a Editor<D>,
    pub(crate) block: &'a BlockRef<'a, D>,
    pub(crate) name: &'a str,
    /// Why nothing can be moved or stretched now.
    pub(crate) fixed: Option<&'a str>,
}

impl<D: Clone + PartialEq> Held<'_, D> {
    fn why_no_settings(&self) -> Option<String> {
        match self.editor.kinds().get(self.block.kind) {
            None => Some(t!("unknown")),
            Some(k) if !k.has_settings() => Some(t!("settings-entry.none", name = self.name)),
            Some(_) => None,
        }
    }

    fn why_locked(&self) -> Option<String> {
        self.block
            .locked
            .then(|| t!("refused-locked", name = self.name))
    }

    /// The tools at the top right of `rect`. On a narrow block only the first, whose menu has the others too.
    pub(crate) fn tools(
        &self,
        ui: &mut Ui,
        rect: Rect,
        is_menu_asked: bool,
        acts: &mut Vec<Act<D>>,
    ) {
        let t = Tokens::of_ui(ui);
        let room = rect.shrink(t.space.xs);
        let shown = if room.width() >= 3.0 * TOOL + 2.0 * t.space.xs {
            3.0
        } else {
            1.0
        };
        let size = vec2(shown * TOOL, TOOL);
        let at = Rect::from_min_size(egui::pos2(room.right() - size.x, room.top()), size);
        let builder = UiBuilder::new()
            .max_rect(at)
            .layout(Layout::left_to_right(Align::Center))
            .id_salt("tools");
        ui.scope_builder(builder, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.painter()
                .rect_filled(at, t.radius.m, t.colors.surface_raised);
            let icon = |glyph: &'static str, name: String| {
                IconButton::new(Picture::icon(glyph, Vec2::splat(PICTURE)), name)
            };
            let more = ui.add(
                icon(ph::DOTS_THREE, t!("more", name = self.name)).tooltip(t!("more.tooltip")),
            );
            if is_menu_asked {
                Popup::open_id(ui.ctx(), Popup::default_response_id(&more));
            }
            Popup::menu(&more).show(|ui| {
                let is_first = ui.scope(|ui| self.menu(ui, acts)).response;
                if is_menu_asked {
                    // The keyboard goes into the menu it opened.
                    is_first.request_focus();
                    ui.memory_mut(|m| m.move_focus(FocusDirection::Next));
                }
            });
            if shown < 2.0 {
                return;
            }
            let gear = icon(ph::GEAR_SIX, t!("settings", name = self.name))
                .tooltip(t!("settings-entry.tooltip"))
                .disabled_because(self.why_no_settings());
            if ui.add(gear).clicked() {
                acts.push(Act::Settings(self.block.id.clone()));
            }
            let cross = icon(ph::X, t!("remove", name = self.name))
                .tooltip(t!("remove-entry.tooltip"))
                .disabled_because(self.why_locked());
            if ui.add(cross).clicked() {
                acts.push(Act::Do(Change::Remove {
                    id: self.block.id.clone(),
                }));
            }
        });
    }

    /// Everything that can be done to the block.
    pub(crate) fn menu(&self, ui: &mut Ui, acts: &mut Vec<Act<D>>) {
        let id = self.block.id;
        ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
            let settings =
                ActionButton::new(t!("settings-entry"), t!("settings-entry.tooltip")).key("Enter");
            if ui
                .add(settings.disabled_because(self.why_no_settings()))
                .clicked()
            {
                acts.push(Act::Settings(id.clone()));
            }
            ui.separator();
            self.sizes(ui, acts);
            let lock = if self.block.locked {
                ActionButton::new(t!("unlock"), t!("unlock.tooltip"))
            } else {
                ActionButton::new(t!("lock"), t!("lock.tooltip"))
            };
            if ui.add(lock).clicked() {
                acts.push(Act::Do(Change::SetLocked {
                    id: id.clone(),
                    locked: !self.block.locked,
                }));
            }
            ui.separator();
            let is_grid = matches!(self.editor.board(), Board::Grid(_));
            let why = if is_grid {
                Some(t!("layer-grid"))
            } else {
                self.why_locked()
            };
            let layers = [
                (Layer::Front, t!("to-front"), t!("to-front.tooltip")),
                (Layer::Up, t!("up"), t!("up.tooltip")),
                (Layer::Down, t!("down"), t!("down.tooltip")),
                (Layer::Back, t!("to-back"), t!("to-back.tooltip")),
            ];
            for (to, name, about) in layers {
                if ui
                    .add(ActionButton::new(name, about).disabled_because(why.clone()))
                    .clicked()
                {
                    acts.push(Act::Do(Change::SetLayer { id: id.clone(), to }));
                }
            }
            ui.separator();
            let remove =
                ActionButton::new(t!("remove-entry"), t!("remove-entry.tooltip")).key("Delete");
            if ui.add(remove.disabled_because(self.why_locked())).clicked() {
                acts.push(Act::Do(Change::Remove { id: id.clone() }));
            }
        });
    }

    /// The sizes its kind offers.
    fn sizes(&self, ui: &mut Ui, acts: &mut Vec<Act<D>>) {
        let Some(kind) = self.editor.kinds().get(self.block.kind) else {
            return;
        };
        let offered: Vec<(Extent, Place)> = match (self.block.at, self.editor.board()) {
            (Place::Cells(at), Board::Grid(g)) => {
                let place = |s: Span| {
                    // One that would stand out at the right is stretched to the left.
                    let x = at.x.min(g.columns - s.w);
                    (
                        Extent::Cells(s),
                        Place::Cells(Area {
                            x,
                            w: s.w,
                            h: s.h,
                            ..at
                        }),
                    )
                };
                kind.sizes_in(g.columns).into_iter().map(place).collect()
            }
            (Place::Points(at), _) => {
                let mut sizes = vec![kind.new_points()];
                if kind.least_points() != kind.new_points() {
                    sizes.push(kind.least_points());
                }
                sizes
                    .into_iter()
                    .map(|s| (Extent::Points(s), Place::Points(Frame::at(at.point(), s))))
                    .collect()
            }
            (Place::Cells(_), Board::Free(_)) => Vec::new(),
        };
        for (size, to) in offered {
            let why = if to == self.block.at {
                Some(t!("size-entry.now"))
            } else {
                self.why_locked().or_else(|| self.fixed.map(str::to_owned))
            };
            let entry = ActionButton::new(
                t!("size-entry", size = words::extent(size)),
                t!("size-entry.tooltip"),
            );
            if ui.add(entry.disabled_because(why)).clicked() {
                acts.push(Act::Do(Change::Stretch {
                    id: self.block.id.clone(),
                    to,
                }));
            }
        }
        ui.separator();
    }
}

/// The kinds a new block can be of; the one picked.
pub(crate) fn kinds_menu<D: Clone + PartialEq>(ui: &mut Ui, editor: &Editor<D>) -> Option<KindId> {
    let full = (editor.board().len() >= ve_board::BLOCKS_MAX)
        .then(|| t!("refused-full", max = ve_board::BLOCKS_MAX));
    ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
        let mut picked = None;
        for kind in editor.kinds().iter() {
            let entry =
                ActionButton::new(kind.title(), kind.about_text()).disabled_because(full.clone());
            if ui.add(entry).clicked() {
                picked = Some(kind.id().clone());
            }
        }
        picked
    })
    .inner
}

/// The menu of kinds under `button`.
pub(crate) fn add_menu<D: Clone + PartialEq>(
    button: &Response,
    editor: &Editor<D>,
) -> Option<KindId> {
    Popup::menu(button)
        .show(|ui| kinds_menu(ui, editor))
        .and_then(|r| r.inner)
}
