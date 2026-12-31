//! One of a few, all in sight.

use egui::accesskit::{Role, Toggled};
use egui::{Align2, CornerRadius, Rect, Sense, Stroke, Ui, pos2, vec2};
use ve_i18n::t;

use crate::asked::Asked;
use crate::base::{Base, Said, arrow_steps, shared_builders};
use crate::look::{CONTROL_HEIGHT, Font, Look, SIGN};
use crate::{State, sign};

/// The room on both sides of a label.
const PAD: f32 = 8.0;
/// The room around the ground of the picked one.
const ON_INSET: f32 = 2.0;

struct Item<'a> {
    label: &'a str,
    about: &'a str,
    why_not: Option<&'a str>,
}

/// One of a few: every choice stays in sight, the picked one is turned round (a light ground with
/// dark text, the other way in the light theme). While the device is at it, a blue lower edge marks the pick.
///
/// It is one stop of the Tab key; the arrow keys ask for the neighbour. A click only asks ([`Asked`]).
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, mode: usize) {
/// use ve_device::Choice;
/// let asked = Choice::new("At power-on", "What the plug does when the dongle starts", Some(mode))
///     .item("off", "The safe choice")
///     .item("on", "Power at once")
///     .item_off("auto", "Needs a limit first")
///     .show(ui);
/// # let _ = asked.wanted;
/// # }
/// ```
pub struct Choice<'a> {
    base: Base<'a>,
    picked: Option<usize>,
    items: Vec<Item<'a>>,
    width: Option<f32>,
}

impl<'a> Choice<'a> {
    /// The choice `name` with the item `picked`, `None` while the device has not said.
    pub fn new(name: &'a str, about: &'a str, picked: Option<usize>) -> Self {
        Self {
            base: Base::new(name, about),
            picked,
            items: Vec::new(),
            width: None,
        }
    }

    shared_builders!();

    /// One more item; `about` says what it means.
    pub fn item(mut self, label: &'a str, about: &'a str) -> Self {
        self.items.push(Item {
            label,
            about,
            why_not: None,
        });
        self
    }

    /// One more item that cannot be picked now, and why.
    pub fn item_off(mut self, label: &'a str, why: &'a str) -> Self {
        self.items.push(Item {
            label,
            about: "",
            why_not: Some(why),
        });
        self
    }

    /// The width of all items together, shared evenly; by default each is as wide as its label needs.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Draws it; the answer's `wanted` is the index of the item asked for.
    pub fn show(self, ui: &mut Ui) -> Asked<usize> {
        let look = Look::of(ui);
        let widths = self.widths(ui, &look);
        let size = vec2(widths.iter().sum(), CONTROL_HEIGHT);
        let is_usable = self.base.is_usable(ui);
        let sense = if is_usable {
            Sense::focusable_noninteractive() | Sense::hover()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let edge = look.edge(&self.base.state);
        look.plate(ui.painter(), rect, look.well(), edge);
        let mut wanted = None;
        let mut on_item = false;
        let mut left = rect.left();
        for (index, (item, width)) in self.items.iter().zip(&widths).enumerate() {
            let cell = Rect::from_min_size(pos2(left, rect.top()), vec2(*width, rect.height()));
            left += width;
            let id = response.id.with(index);
            let is_open = is_usable && item.why_not.is_none();
            // a click only: the whole choice is the one stop of the Tab key
            let sense = if is_open {
                Sense::CLICK
            } else {
                Sense::hover()
            };
            let cell_response = ui.interact(cell, id, sense);
            on_item |= cell_response.hovered();
            if cell_response.clicked() {
                response.request_focus();
                wanted = (self.picked != Some(index)).then_some(index);
            }
            self.paint_item(ui, &look, cell, index);
            self.finish_item(ui, cell_response, index);
        }
        if let State::Trouble { .. } = self.base.state {
            let at = pos2(rect.right() + SIGN / 2.0, rect.center().y);
            look.sign(ui.painter(), at, sign::WARN, look.t.colors.crit);
        }
        if is_usable {
            wanted = wanted.or(self.neighbour(arrow_steps(ui, &response)));
        }
        let said = self.picked.and_then(|i| self.items.get(i));
        let said = said.map_or(crate::number::NOTHING, |item| item.label);
        let said = Said::new(Role::RadioGroup, said);
        let response = self.base.finish_around(ui, response, on_item, said);
        Asked {
            wanted,
            held: None,
            response,
        }
    }

    fn widths(&self, ui: &Ui, look: &Look) -> Vec<f32> {
        match self.width {
            Some(width) => vec![width / self.items.len().max(1) as f32; self.items.len()],
            None => self
                .items
                .iter()
                .map(|i| (look.width(ui, i.label, Font::Label) + 2.0 * PAD).max(CONTROL_HEIGHT))
                .collect(),
        }
    }

    /// The next item that can be picked in the direction of `steps`.
    fn neighbour(&self, steps: f32) -> Option<usize> {
        let open = |i: &usize| self.items[*i].why_not.is_none();
        let count = self.items.len();
        if steps > 0.0 {
            (self.picked.map_or(0, |p| p + 1)..count).find(open)
        } else if steps < 0.0 {
            (0..self.picked.unwrap_or(count).min(count))
                .rev()
                .find(open)
        } else {
            None
        }
    }

    fn paint_item(&self, ui: &Ui, look: &Look, cell: Rect, index: usize) {
        let painter = ui.painter();
        let c = &look.t.colors;
        let item = &self.items[index];
        let state = &self.base.state;
        let is_picked = self.picked == Some(index) && !matches!(state, State::Unread(_));
        let is_off = item.why_not.is_some() || state.is_dim();
        let is_busy = matches!(state, State::Busy { .. });
        if index > 0 {
            let line = [
                cell.left_top() + vec2(0.0, 1.0),
                cell.left_bottom() - vec2(0.0, 1.0),
            ];
            painter.line_segment(line, Stroke::new(look.t.stroke.thin, c.line));
        }
        let ink = match (is_picked, is_off) {
            (true, true) => look.quiet(),
            (true, false) if is_busy => look.ink(),
            (true, false) => look.t.turned().1,
            (false, true) => look.dim(),
            (false, false) => look.soft(),
        };
        if is_picked && !is_busy && !is_off {
            look.turned(painter, cell.shrink(ON_INSET));
        } else if is_picked {
            let fill = if is_busy { c.wash } else { c.hover };
            painter.rect_filled(cell.shrink(1.0), CornerRadius::ZERO, fill);
            if is_busy {
                look.lower_edge(painter, cell, c.status.info.solid);
            }
        } else if is_off {
            let label = vec2(look.width(ui, item.label, Font::Label), 14.0);
            look.hatch(
                painter,
                cell,
                &[Rect::from_center_size(cell.center(), label)],
            );
        }
        look.text(
            ui,
            cell.center(),
            Align2::CENTER_CENTER,
            item.label,
            (Font::Label, ink),
        );
    }

    /// The name, the tooltip and the state of one item.
    fn finish_item(&self, ui: &Ui, response: egui::Response, index: usize) {
        let item = &self.items[index];
        let is_picked = self.picked == Some(index);
        let base = Base {
            name: item.label,
            about: if item.about.is_empty() {
                self.base.about
            } else {
                item.about
            },
            state: match item.why_not {
                Some(why) => State::not_now(why),
                None => self.base.state.clone(),
            },
            link: None,
        };
        let id = response.id;
        let mut said = Said::new(Role::RadioButton, "");
        if !is_picked {
            said = said.does(t!("choice-does"));
        }
        base.tooltip(ui, response, said);
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_toggled(if is_picked {
                Toggled::True
            } else {
                Toggled::False
            });
        });
    }
}
