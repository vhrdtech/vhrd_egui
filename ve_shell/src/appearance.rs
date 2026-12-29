//! The appearance every shell of one egui context shares (CHR-39): colours, density, status lights, scale and
//! scroll speeds belong to the context, not to a window. Each shell keeps them in its own state, for its Settings
//! window and its save; a change in one shell is published to the context and the others follow it, so no two
//! shells set the context to different values frame after frame.

use egui::Id;
use ve_theme::{ColorSource, Density, LightStyle};

use crate::ViewSettings;
use crate::state::State;

/// The appearance a shell keeps in its state.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Values {
    colors: ColorSource,
    density: Density,
    lights: LightStyle,
    view: ViewSettings,
}

impl Values {
    fn of(state: &State) -> Self {
        Self {
            colors: state.colors,
            density: state.density,
            lights: state.lights,
            view: state.view,
        }
    }

    fn put(self, state: &mut State) {
        state.colors = self.colors;
        state.density = self.density;
        state.lights = self.lights;
        state.view = self.view;
    }
}

/// The context's appearance: the values and a count of the changes published.
#[derive(Clone, Copy, Debug)]
struct Record {
    values: Values,
    generation: u64,
}

fn record_id() -> Id {
    Id::unique("ve_shell::appearance")
}

fn record(ctx: &egui::Context) -> Option<Record> {
    ctx.data(|d| d.get_temp::<Record>(record_id()))
}

/// A shell's side of the sharing: the appearance as it last published or followed it.
pub(crate) struct Shared {
    seen: Values,
    generation: u64,
}

impl Shared {
    /// A shell joins the context: it takes the appearance already there, or puts its own there as the first.
    pub(crate) fn join(ctx: &egui::Context, state: &mut State) -> Self {
        match record(ctx) {
            Some(r) => {
                r.values.put(state);
                Self {
                    seen: r.values,
                    generation: r.generation,
                }
            }
            None => {
                let mut shared = Self {
                    seen: Values::of(state),
                    generation: 0,
                };
                shared.write(ctx);
                shared
            }
        }
    }

    /// At the start of a frame: publishes a change made in this shell between frames, else takes one another
    /// shell published. Colours taken from another shell go to `look` unless the app pins its own (`fixed`).
    pub(crate) fn follow(
        &mut self,
        ctx: &egui::Context,
        state: &mut State,
        look: &ve_theme::Look,
        fixed: bool,
    ) {
        if Values::of(state) != self.seen {
            self.publish(ctx, state);
            return;
        }
        match record(ctx) {
            Some(r) if r.generation != self.generation => {
                let colors = state.colors;
                r.values.put(state);
                if !fixed && r.values.colors != colors {
                    look.set_source(ctx, r.values.colors);
                }
                self.seen = r.values;
                self.generation = r.generation;
            }
            Some(_) => {}
            // egui's memory was reset.
            None => self.write(ctx),
        }
    }

    /// At the end of a frame: publishes what changed in this shell during it.
    pub(crate) fn publish(&mut self, ctx: &egui::Context, state: &State) {
        let mine = Values::of(state);
        if mine == self.seen {
            return;
        }
        self.seen = mine;
        let before = record(ctx).map_or(self.generation, |r| r.generation.max(self.generation));
        self.generation = before + 1;
        self.write(ctx);
    }

    fn write(&mut self, ctx: &egui::Context) {
        let r = Record {
            values: self.seen,
            generation: self.generation,
        };
        ctx.data_mut(|d| d.insert_temp(record_id(), r));
    }
}
