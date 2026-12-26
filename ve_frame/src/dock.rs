//! Who owns the widgets and carries out their moves (FRM-4): between the grid, egui windows and OS windows.

use egui::{Id, Ui};
use serde::{Deserialize, Serialize};
use ve_theme::motion::{self, Motion};

use crate::menu::Moves;
use crate::remote::{Parcel, Remote};
use crate::state::{
    FrameAction, FrameState, Landing, PLUCK_SECS, Placement, ViewportSlot, ViewportTarget,
};
use crate::wing::{DockWindows, Resident};

/// Names a widget in a [`Dock`]; stable while it lives there, whatever its placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SlotId(pub u64);

/// A widget with its frame state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Slot<W> {
    pub id: SlotId,
    pub widget: W,
    pub frame: FrameState,
    /// What the host saves with the widget beside its own state, such as values of another build of the app. It goes
    /// wherever the widget goes in this process; nothing here reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried: Option<String>,
}

impl<W> Slot<W> {
    /// `widget` with `frame`, nothing carried.
    pub fn new(id: SlotId, widget: W, frame: FrameState) -> Self {
        Self {
            id,
            widget,
            frame,
            carried: None,
        }
    }
}

/// What [`Dock::apply`] did, or what is left for the host to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Applied {
    /// The widget changed its placement.
    Moved,
    /// The widget waits for a new OS window, which the host opens: only of a shared dock ([`Dock::share`]).
    Opened(ViewportSlot),
    /// The user wants it on this machine: pack it and call [`Dock::send`].
    Send(String),
    /// The user wants it closed: [`Dock::remove`] it (the host may ask first).
    Close,
    /// No widget with that id.
    Gone,
    /// The user wants the layout tidied up that way ([`FrameAction::Tidy`]): a host with a physics layout
    /// settles it.
    Tidy(crate::Toward),
}

/// Owns widgets of type `W` with their [`FrameState`] and moves them: into an egui `Window` and back, to
/// another OS window, off to another machine. It lays out nothing in the grid: the host asks which widgets
/// sit in the grid of a window ([`Dock::ids`]) and arranges those itself (rows, tiles, a physics layout).
///
/// Per frame, a host:
/// 1. draws the grid of the main window from `ids(ViewportSlot::MAIN, false)`, each widget in a
///    [`crate::WidgetFrame`], collecting [`crate::FrameResponse::action`];
/// 2. calls [`Dock::show_windows`] for the floating ones and [`Dock::show_viewports`] for the other OS
///    windows (drawing each one's grid the same way);
/// 3. hands every collected action to [`Dock::apply`].
///
/// A move inside the process keeps the widget value as it is, connections and caches included. The dock is
/// serializable when `W` is: save it with the layout, and widgets come back where they were.
#[derive(Debug, Serialize, Deserialize)]
pub struct Dock<W> {
    slots: Vec<Slot<W>>,
    next_id: u64,
    /// Keeps the egui ids of this dock's floating windows and OS windows apart from another dock's
    /// ([`Dock::scoped`]).
    #[serde(default)]
    scope: String,
    /// Which window this dock is of, once the windows run by themselves ([`Dock::share`]).
    // the path spares `W` a `Default` bound
    #[serde(skip, default = "Option::default")]
    link: Option<Link<W>>,
}

/// A dock's place among those of the other windows.
#[derive(Debug)]
struct Link<W> {
    windows: DockWindows<W>,
    here: ViewportSlot,
}

// Not derived: that would ask for a `W` that clones.
impl<W> Clone for Link<W> {
    fn clone(&self) -> Self {
        Self {
            windows: self.windows.clone(),
            here: self.here,
        }
    }
}

impl<W> Default for Dock<W> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            next_id: 0,
            scope: String::new(),
            link: None,
        }
    }
}

/// The copy is not shared ([`Dock::share`]): it holds the widgets of this window only.
impl<W: Clone> Clone for Dock<W> {
    fn clone(&self) -> Self {
        Self {
            slots: self.slots.clone(),
            next_id: self.next_id,
            scope: self.scope.clone(),
            link: None,
        }
    }
}

impl<W> Dock<W> {
    /// An empty dock.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a widget to the grid of the main window.
    pub fn add(&mut self, widget: W) -> SlotId {
        self.add_with(widget, FrameState::default())
    }

    /// Add a widget with a given state (a restored one, one that arrived in a [`Parcel`]).
    pub fn add_with(&mut self, widget: W, frame: FrameState) -> SlotId {
        self.add_slot(Slot::new(SlotId(0), widget, frame))
    }

    /// Add the widget of another dock with all it had there but the id.
    pub fn add_slot(&mut self, slot: Slot<W>) -> SlotId {
        let id = match &self.link {
            Some(link) => link.windows.next_id(),
            None => SlotId(self.next_free()),
        };
        self.next_id = id.0 + 1;
        self.slots.push(Slot { id, ..slot });
        id
    }

    /// The dock with `slots` as they were saved, its next widget past `next_id` and every id in them.
    pub fn restored(slots: Vec<Slot<W>>, next_id: u64) -> Self {
        Self {
            slots,
            next_id,
            ..Self::default()
        }
    }

    /// Past every id here: a save put together from several windows can hold some that `next_id` missed.
    fn next_free(&self) -> u64 {
        let past = self.slots.iter().map(|s| s.id.0 + 1).max();
        self.next_id.max(past.unwrap_or(0))
    }

    /// Take a widget out.
    pub fn remove(&mut self, id: SlotId) -> Option<Slot<W>> {
        let at = self.slots.iter().position(|s| s.id == id)?;
        Some(self.slots.remove(at))
    }

    pub fn get(&self, id: SlotId) -> Option<&Slot<W>> {
        self.slots.iter().find(|s| s.id == id)
    }

    pub fn get_mut(&mut self, id: SlotId) -> Option<&mut Slot<W>> {
        self.slots.iter_mut().find(|s| s.id == id)
    }

    /// Every widget, in the order they were added.
    pub fn iter(&self) -> impl Iterator<Item = &Slot<W>> {
        self.slots.iter()
    }

    /// Every widget, mutable, in the order they were added.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Slot<W>> {
        self.slots.iter_mut()
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// An empty dock whose floating windows and OS windows have ids of their own: one of several docks of an
    /// app (a page each), shown side by side or one after another.
    pub fn scoped(scope: impl Into<String>) -> Self {
        Self {
            scope: scope.into(),
            ..Self::default()
        }
    }

    /// What keeps this dock's window ids apart ([`Self::scoped`]); empty for the app's one dock.
    pub fn scope(&self) -> &str {
        &self.scope
    }

    /// Gives a dock restored from a save the scope of its place now, whatever it was saved with.
    pub fn set_scope(&mut self, scope: impl Into<String>) {
        self.scope = scope.into();
    }

    /// The egui viewport of one of this dock's OS windows; the main one is egui's root.
    pub fn viewport_id(&self, viewport: ViewportSlot) -> egui::ViewportId {
        if viewport.is_main() {
            egui::ViewportId::ROOT
        } else {
            egui::ViewportId::from_hash_of(("ve_frame::viewport", &self.scope, viewport.0))
        }
    }

    /// The widgets of one OS window: those in its grid (`floating` false) or those floating over it. A widget
    /// alone in its OS window counts as that window's grid.
    pub fn ids(&self, viewport: ViewportSlot, floating: bool) -> Vec<SlotId> {
        self.slots
            .iter()
            .filter(|s| {
                let p = s.frame.placement;
                p.viewport == viewport && p.floating == floating
            })
            .map(|s| s.id)
            .collect()
    }

    /// The widget alone in the OS window `viewport` ([`Placement::alone`]), when that window is one.
    pub fn alone_in(&self, viewport: ViewportSlot) -> Option<SlotId> {
        if let Some(link) = &self.link {
            return link.windows.alone_in(viewport);
        }
        self.slots
            .iter()
            .find(|s| s.frame.placement.viewport == viewport && s.frame.placement.alone)
            .map(|s| s.id)
    }

    /// Every widget of one OS window in the order they were added, docked or floating (`true`): a host that
    /// draws a [`crate::ghost_slot`] for the floating ones walks its grid with this.
    pub fn ids_in(&self, viewport: ViewportSlot) -> Vec<(SlotId, bool)> {
        self.slots
            .iter()
            .filter(|s| s.frame.placement.viewport == viewport)
            .map(|s| (s.id, s.frame.placement.floating))
            .collect()
    }

    /// Every OS window: the main one, then each extra one that holds a widget. An extra window exists as
    /// long as something is in it.
    pub fn viewports(&self) -> Vec<ViewportSlot> {
        let mut all = match &self.link {
            Some(link) => link.windows.viewports(),
            None => vec![ViewportSlot::MAIN],
        };
        all.extend(self.slots.iter().map(|s| s.frame.placement.viewport));
        all.sort();
        all.dedup();
        all
    }

    /// What the frames' menus can offer right now: the open windows with a grid, and the machines of `remote`
    /// if the app has one. A window other than the main one of a shared dock offers the main one's machines.
    pub fn moves(&self, remote: Option<&dyn Remote>) -> Moves {
        let grids = self
            .viewports()
            .into_iter()
            .filter(|v| self.alone_in(*v).is_none())
            .collect();
        let mut moves = Moves::new(grids).remote(remote);
        if let Some(link) = &self.link
            && !link.here.is_main()
        {
            moves.machines = link.windows.machines();
        }
        moves
    }

    /// Carry out a menu pick. Moves happen here; sending and closing come back for the host to do.
    pub fn apply(&mut self, id: SlotId, action: FrameAction) -> Applied {
        let here = self.link.as_ref().map(|l| l.here);
        let fresh = ViewportSlot(self.viewports().last().map_or(0, |v| v.0) + 1);
        // A window a widget has to itself takes no other: a send there opens a new one.
        let action = match action {
            FrameAction::SendToViewport(ViewportTarget::Existing(v))
                if self.alone_in(v).is_some() =>
            {
                FrameAction::SendToViewport(ViewportTarget::New)
            }
            other => other,
        };
        let Some(slot) = self.get_mut(id) else {
            return Applied::Gone;
        };
        let place = &mut slot.frame.placement;
        match action {
            FrameAction::PopOut if place.alone => {
                // Out of its own window, floating over the main one.
                *place = Placement {
                    floating: true,
                    ..Placement::default()
                };
                slot.frame.window_pos = None;
            }
            FrameAction::PopOut => {
                place.floating = true;
                slot.frame.pluck_out();
            }
            FrameAction::DockBack if place.alone => {
                *place = Placement::grid(ViewportSlot::MAIN);
                slot.frame.window_size = None;
                slot.frame.window_pos = None;
            }
            FrameAction::DockBack => {
                place.floating = false;
                slot.frame.left_slot = None;
            }
            FrameAction::SendToViewport(target) => {
                slot.frame.left_slot = None;
                *place = Placement::grid(match target {
                    ViewportTarget::New => fresh,
                    ViewportTarget::Existing(v) => v,
                });
            }
            FrameAction::OwnWindow => {
                slot.frame.left_slot = None;
                // The OS window opens as big as the frame was drawn.
                slot.frame.window_size = slot.frame.drawn.map(|r| r.size().into());
                slot.frame.window_pos = None;
                *place = Placement {
                    viewport: fresh,
                    floating: false,
                    alone: true,
                };
            }
            FrameAction::SendToMachine(machine) => return Applied::Send(machine),
            FrameAction::Close => return Applied::Close,
            FrameAction::Tidy(toward) => return Applied::Tidy(toward),
        }
        slot.frame.land();
        match here {
            Some(here) if slot.frame.placement.viewport != here => {
                let opens = slot.frame.placement.viewport == fresh;
                self.hand_over(id, opens)
            }
            _ => Applied::Moved,
        }
    }

    /// Puts a widget where `placement` says, whatever its menu offers: into the grid of an OS window, floating over it, or
    /// alone in one. A window number nobody has opens that window, which a shared dock leaves to the host
    /// ([`Applied::Opened`]).
    pub fn place(&mut self, id: SlotId, placement: Placement) -> Applied {
        let here = self.link.as_ref().map(|l| l.here);
        let Some(slot) = self.get_mut(id) else {
            return Applied::Gone;
        };
        let was = std::mem::replace(&mut slot.frame.placement, placement);
        if was == placement {
            return Applied::Moved;
        }
        slot.frame.left_slot = None;
        if placement.floating {
            slot.frame.pluck_out();
        } else {
            // A window for it alone opens as big as the frame was drawn.
            let drawn = slot.frame.drawn.filter(|_| placement.alone);
            slot.frame.window_size = drawn.map(|r| r.size().into());
            slot.frame.window_pos = None;
        }
        slot.frame.land();
        match here {
            Some(here) if placement.viewport != here => self.hand_over(id, false),
            _ => Applied::Moved,
        }
    }

    /// Leaves a widget for the window its placement names, or (`opens`) for a new one.
    fn hand_over(&mut self, id: SlotId, opens: bool) -> Applied {
        let Some(link) = self.link.clone() else {
            return Applied::Moved;
        };
        let Some(slot) = self.remove(id) else {
            return Applied::Gone;
        };
        match link.windows.send(slot, opens) {
            Some(sent) if sent.is_new => Applied::Opened(sent.viewport),
            Some(_) => Applied::Moved,
            None => Applied::Gone,
        }
    }

    /// Lets every OS window run by itself, on a thread and an egui context of its own ([`crate::DockWindows`]): from now
    /// on this dock holds the main window's widgets, and the rest wait for theirs. Returns the windows to open. Called
    /// again, it does the same with widgets added since for other windows.
    pub fn share(&mut self) -> Vec<ViewportSlot> {
        let next_id = self.next_free();
        let (here, away) = std::mem::take(&mut self.slots)
            .into_iter()
            .partition(|s| s.frame.placement.viewport.is_main());
        self.slots = here;
        let link = self.link.get_or_insert_with(|| Link {
            windows: DockWindows::new(self.scope.clone(), next_id),
            here: ViewportSlot::MAIN,
        });
        link.windows.spread(away)
    }

    /// The dock of one window of a shared one.
    pub(crate) fn of_window(windows: DockWindows<W>, here: ViewportSlot, scope: String) -> Self {
        Self {
            scope,
            link: Some(Link { windows, here }),
            ..Self::default()
        }
    }

    /// What this dock shares with the other windows' ([`Self::share`]).
    pub fn windows(&self) -> Option<&DockWindows<W>> {
        self.link.as_ref().map(|l| &l.windows)
    }

    /// The window this dock is of: the main one's holds all windows until [`Self::share`].
    pub fn here(&self) -> ViewportSlot {
        self.link.as_ref().map_or(ViewportSlot::MAIN, |l| l.here)
    }

    /// Takes in the widgets other windows left for this one. Each was drawn in another egui context: the host tells
    /// the widget, which drops what belongs to that context.
    pub fn receive(&mut self) -> Vec<SlotId> {
        let Some(link) = self.link.clone() else {
            return Vec::new();
        };
        let (arrived, is_recalled) = link.windows.take(link.here);
        let ids = arrived.iter().map(|s| s.id).collect();
        for mut slot in arrived {
            slot.frame.rehome();
            self.slots.push(slot);
        }
        if is_recalled {
            for mut slot in std::mem::take(&mut self.slots) {
                slot.frame.placement = Placement::default();
                link.windows.send(slot, false);
            }
            return Vec::new();
        }
        ids
    }

    /// Tells the other windows what is here; `about` gives a widget's title and whether it may close now. Returns
    /// whether that changed.
    pub fn publish(&mut self, about: impl Fn(&W) -> (String, bool)) -> bool {
        let Some(link) = &self.link else {
            return false;
        };
        let residents = self.slots.iter().map(|s| {
            let (title, is_closeable) = about(&s.widget);
            Resident {
                id: s.id,
                placement: s.frame.placement,
                title,
                is_closeable,
            }
        });
        link.windows.publish(link.here, residents.collect())
    }

    /// Gives this window up, when it is empty: `true` when it may close. `false` while a widget is in it, or was
    /// just left for it.
    pub fn leave(&mut self) -> bool {
        match &self.link {
            Some(link) => self.slots.is_empty() && link.windows.leave(link.here),
            None => self.slots.is_empty(),
        }
    }

    /// The widget another window asked to bring to the front here ([`crate::DockWindows::bring_to_front`]).
    pub fn take_front(&mut self) -> Option<SlotId> {
        let link = self.link.as_ref()?;
        link.windows.take_front(link.here)
    }

    /// How the sends of this window's widgets went ([`crate::DockWindows::dispatch`]): the host removes a widget that
    /// was sent, and shows the reason for one that was not.
    pub fn take_answers(&mut self) -> Vec<(SlotId, Result<(), String>)> {
        let Some(link) = &self.link else {
            return Vec::new();
        };
        let ids: Vec<_> = self.slots.iter().map(|s| s.id).collect();
        link.windows.take_answers(&ids)
    }

    /// The copy of a widget that goes to another machine: `pack` gives its title and its serialized form.
    pub fn parcel(
        &self,
        id: SlotId,
        pack: impl FnOnce(&W) -> Result<(String, String), String>,
    ) -> Result<Parcel, String> {
        let slot = self.get(id).ok_or("the widget is gone")?;
        let (title, widget) = pack(&slot.widget)?;
        Ok(Parcel {
            title,
            widget,
            size: slot.frame.size,
            height: slot.frame.height,
        })
    }

    /// Send a widget to `machine`: `pack` gives its title and its serialized form, `remote` takes the
    /// [`Parcel`]. Only when that worked is the widget removed here; on `Err` it stays and the reason comes
    /// back for the user.
    pub fn send(
        &mut self,
        id: SlotId,
        machine: &str,
        remote: &mut dyn Remote,
        pack: impl FnOnce(&W) -> Result<(String, String), String>,
    ) -> Result<(), String> {
        let parcel = self.parcel(id, pack)?;
        remote.send(machine, parcel)?;
        self.remove(id);
        Ok(())
    }

    /// Put every widget of an extra OS window back into the main grid, for a host's own command. Closing the
    /// window does not do this: it closes the widgets ([`Dock::show_viewports`]).
    pub fn bring_back(&mut self, viewport: ViewportSlot) {
        if let Some(link) = &self.link {
            link.windows.recall(viewport);
            return;
        }
        for slot in &mut self.slots {
            if slot.frame.placement.viewport == viewport {
                slot.frame.placement = Placement::default();
            }
        }
    }

    /// The floating widgets of `viewport`, each as an egui `Window` without chrome of its own: the frame
    /// `add` draws is the window, and dragging its header or body moves it.
    ///
    /// - A window has a size of its own ([`FrameState::window_size`]), never "the room given": it opens with
    ///   the rectangle the widget had in the grid, at that place ([`FrameState::pluck_out`]), and hops up for
    ///   a moment (not with animations off).
    /// - Its right edge, bottom edge and corner resize it; on a hexagon these are the right vertex, the bottom
    ///   face and the lower right face, with grips that show under the pointer. The size never goes below
    ///   what the frame needs.
    /// - A click on the size switch gives the window the size of that form and moves it so that the switch
    ///   stays under the pointer; at the edge of the screen, where the window can't go further, the pointer is
    ///   moved instead (where the platform allows it: not on Wayland).
    ///
    /// Returns the menu picks, for [`Dock::apply`].
    pub fn show_windows(
        &mut self,
        ui: &mut Ui,
        viewport: ViewportSlot,
        mut add: impl FnMut(&mut Ui, &mut Slot<W>) -> Option<FrameAction>,
    ) -> Vec<(SlotId, FrameAction)> {
        let mut picked = Vec::new();
        let ctx = ui.ctx().clone();
        let origin = ui.max_rect().min;
        let screen = ctx.content_rect();
        for (n, id) in self.ids(viewport, true).into_iter().enumerate() {
            let window_id = Id::new(("ve_frame::window", &self.scope, id.0));
            let Some(slot) = self.get_mut(id) else {
                continue;
            };
            let step = 28.0 * (n % 8) as f32;
            let mut window = egui::Window::new("")
                .id(window_id)
                .title_bar(false)
                .resizable(false)
                .frame(egui::Frame::NONE);
            window = match slot.frame.window_pos {
                Some(pos) => window.current_pos(pos),
                None => window.default_pos(origin + egui::vec2(48.0 + step, 48.0 + step)),
            };
            // the size it has, from its first pass on: egui sizes a new window at its default area size (400
            // points tall) and keeps that inside the screen, so one popped out low on the page jumped up
            if let Some(size) = slot.frame.window_size {
                window = window.default_size(size);
            }
            pluck(&ctx, &mut slot.frame, window_id);
            let layer = egui::LayerId::new(egui::Order::Middle, window_id);
            slot.frame.focused = ctx.top_layer_id() == Some(layer);
            let shown = window.show(&ctx, |ui| {
                // the window is exactly the frame's size, and egui clips to it: the frame's shadow lies outside
                ui.set_clip_rect(screen);
                let wanted = slot.frame.window_size;
                if let Some([w, h]) = wanted {
                    ui.set_min_size(egui::vec2(w, h));
                    ui.set_max_size(egui::vec2(w, h));
                }
                let action = add(ui, slot);
                let frame = &mut slot.frame;
                let drawn = frame.drawn.unwrap_or(ui.min_rect());
                // folded down, or on its way: the size drawn is not its own, and there is nothing to resize
                let folded = frame.collapsed || frame.folding;
                let dragged = if folded {
                    None
                } else {
                    resize_handles(ui, drawn, window_id, frame.hex)
                };
                frame.window_size = if folded {
                    wanted
                } else if frame.anchor_fresh {
                    // the size switch was clicked: next pass the frame takes the size of that form
                    None
                } else if frame.settling && wanted.is_some() {
                    // drawn before the frame knew its sides and footer: not a size to keep
                    wanted
                } else {
                    // a size of its own from the first pass on; what the frame needs wins over what was asked
                    Some(dragged.unwrap_or(drawn.size()).into())
                };
                action
            });
            let Some(shown) = shown else {
                continue;
            };
            let frame = &mut slot.frame;
            let mut at = shown.response.rect.min;
            if frame.anchor_due
                && let (Some(anchor), Some(now)) = (frame.anchor.take(), frame.anchored_switch())
            {
                let wanted = at + (anchor - now);
                let size = frame
                    .window_size
                    .map_or(shown.response.rect.size(), Into::into);
                let fits = keep_inside(wanted, size, screen);
                if (fits - at).length() > 0.5 {
                    at = fits;
                    ctx.request_discard("ve_frame: keep the size switch in place");
                }
                // The window can't follow all the way (an edge of the screen): bring the pointer to the
                // switch instead. Quietly does nothing where the platform can't warp the pointer (Wayland).
                let short = fits - wanted;
                if short.length() > 0.5
                    && let Some(pointer) = ctx.pointer_latest_pos()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CursorPosition(pointer + short));
                }
            }
            frame.window_pos = Some(at.into());
            if let Some(action) = shown.inner.flatten() {
                picked.push((id, action));
            }
        }
        picked
    }

    /// The extra OS windows (egui viewports), each titled `app_title · Window N`. `add` draws one window's
    /// content: its grid and, through [`Dock::show_windows`], its floating widgets; or, in a window that holds a
    /// widget alone ([`Dock::alone_in`]), that widget filling it. Where the backend has no multi-viewport (web,
    /// tests) egui shows them as windows inside the main one. A lone widget's window opens at the size it was
    /// drawn, and its size and place are kept with the widget's frame state. In an app on
    /// [`ve_native::run_native`] a window nobody sees is not drawn.
    ///
    /// Returns a [`FrameAction::Close`] for every widget of a window that was asked to close: hand them to
    /// [`Dock::apply`] with the other picks, so each closes as from its own menu, with the same question. The
    /// window goes with its last widget and stays while one is kept. The app's own quit asks for none, so its
    /// windows come back at the next start.
    ///
    /// Of a shared dock ([`Self::share`]) it draws nothing: those windows draw themselves.
    #[must_use = "a window whose widgets are not closed stays open"]
    pub fn show_viewports(
        &mut self,
        ctx: &egui::Context,
        app_title: &str,
        mut add: impl FnMut(&mut Self, &mut Ui, ViewportSlot),
    ) -> Vec<(SlotId, FrameAction)> {
        let mut picked = Vec::new();
        if self.link.is_some() {
            return picked;
        }
        for slot in self.viewports() {
            if slot.is_main() {
                continue;
            }
            let alone = self.alone_in(slot);
            let builder = self.window_builder(slot, app_title);
            let id = self.viewport_id(slot);
            let mut closed = false;
            ve_native::show_window(ctx, id, builder, |ui, class| {
                if class == egui::ViewportClass::EmbeddedWindow {
                    add(self, ui, slot);
                } else {
                    // The window's tiles or widget meet its edges (CHR-43).
                    let panel = egui::Frame::central_panel(ui.style()).inner_margin(0.0);
                    egui::CentralPanel::default()
                        .frame(panel)
                        .show(ui, |ui| add(self, ui, slot));
                    if let Some(id) = alone {
                        self.keep_window(ui.ctx(), id);
                    }
                    // only the first pass of a frame sees the request, a discarded one too
                    closed |= ui.ctx().input(|i| i.viewport().close_requested());
                }
            });
            if closed {
                let held = self.slots.iter();
                let held = held.filter(|s| s.frame.placement.viewport == slot);
                picked.extend(held.map(|s| (s.id, FrameAction::Close)));
            }
        }
        picked
    }

    /// How the OS window `viewport` opens: its title, and the size and place of the widget it is for alone.
    pub fn window_builder(&self, viewport: ViewportSlot, app_title: &str) -> egui::ViewportBuilder {
        let alone = self.alone_in(viewport).and_then(|id| self.get(id));
        let frame = alone.map(|s| s.frame).or_else(|| {
            let windows = self.windows()?;
            windows.arriving_alone(viewport)
        });
        let size = frame.and_then(|f| f.window_size).unwrap_or([720.0, 480.0]);
        let builder = egui::ViewportBuilder::default()
            .with_title(window_title(viewport, app_title))
            .with_inner_size(size);
        match frame.and_then(|f| f.window_pos) {
            Some(pos) => builder.with_position(pos),
            None => builder,
        }
    }

    /// Keep the size and place of the OS window a widget is alone in, as the platform reports them.
    pub fn keep_window(&mut self, ctx: &egui::Context, id: SlotId) {
        let (inner, outer) = ctx.input(|i| (i.viewport().inner_rect, i.viewport().outer_rect));
        if let Some(slot) = self.get_mut(id) {
            if let Some(r) = inner {
                slot.frame.window_size = Some(r.size().into());
            }
            if let Some(r) = outer {
                slot.frame.window_pos = Some(r.min.into());
            }
        }
    }
}

/// The title of an OS window of a [`Dock`]: `app_title · Window N`.
pub fn window_title(viewport: ViewportSlot, app_title: &str) -> String {
    format!("{app_title} · {}", viewport.label())
}

/// `pos` for a window of `size`, moved as little as needed to lie inside `screen` (top left wins when it is
/// larger than the screen).
fn keep_inside(pos: egui::Pos2, size: egui::Vec2, screen: egui::Rect) -> egui::Pos2 {
    let max = (screen.max - size).max(screen.min);
    pos.clamp(screen.min, max)
}

/// The hop of a window that was just plucked out of the grid ([`FrameState::pluck_out`]): for
/// [`PLUCK_SECS`] (slowed in slow motion) it is lifted with the brand easing, then it rests. Done by moving
/// the window's layer, so its place and size stay what they are and nothing is rescaled. With animations off
/// (`egui::Style::animation_time` 0, the reduced-motion setting) it rests at once.
fn pluck(ctx: &egui::Context, frame: &mut FrameState, window_id: Id) {
    let layer = egui::LayerId::new(egui::Order::Middle, window_id);
    let now = ctx.input(|i| i.time);
    if frame.plucking == Landing::Pending {
        frame.plucking = if motion::reduced_in(ctx) {
            Landing::No
        } else {
            Landing::Since(now)
        };
    }
    let was = frame.pluck;
    frame.pluck = match frame.plucking {
        Landing::Since(since) => {
            let secs = motion::duration_in(ctx, PLUCK_SECS);
            1.0 - Motion::of_ctx(ctx).progress((now - since) as f32, secs)
        }
        _ => 0.0,
    };
    if frame.pluck <= 0.0 {
        frame.plucking = Landing::No;
        if was > 0.0 {
            ctx.set_transform_layer(layer, egui::emath::TSTransform::IDENTITY);
        }
        return;
    }
    // up and back down: nothing at both ends, the most in the middle. The window only moves: its content is
    // never rescaled, which would give frames with odd text and lines.
    let hop = (std::f32::consts::PI * (1.0 - frame.pluck)).sin();
    let lift = egui::vec2(0.0, -PLUCK_LIFT * hop);
    ctx.set_transform_layer(layer, egui::emath::TSTransform::from_translation(lift));
    ctx.request_repaint();
}

/// How far a plucked window is lifted at the top of its hop, in points.
const PLUCK_LIFT: f32 = 10.0;

/// Width of the strips along the right and bottom edge that resize a floating frame, and the corner's size.
const RESIZE_EDGE: f32 = 5.0;
const RESIZE_CORNER: f32 = 12.0;
/// The least a floating frame can be dragged to; the frame's own needs come on top.
const RESIZE_LEAST: egui::Vec2 = egui::vec2(60.0, 40.0);

/// The resize handles of a floating frame drawn in `rect`. A rectangle has them on the right edge, the bottom
/// edge and the corner, with a small grip there. A hexagon (`hex`) has them on its right vertex (width), its
/// bottom face (height) and its lower right face (both), where the grip shows while the pointer is over the
/// hexagon. Returns the new size while one is dragged.
fn resize_handles(ui: &mut Ui, rect: egui::Rect, id: Id, hex: bool) -> Option<egui::Vec2> {
    use egui::{CursorIcon, Rect, Sense, pos2, vec2};
    let slant = if hex {
        crate::hex::slant(rect.height())
    } else {
        0.0
    };
    // the middle of the hexagon's lower right face, a little inside
    let face = pos2(
        rect.right() - slant / 2.0 - 4.0,
        rect.bottom() - rect.height() / 4.0 - 2.0,
    );
    let (corner, right, bottom) = if hex {
        (
            Rect::from_center_size(face, vec2(16.0, 16.0)),
            Rect::from_center_size(
                pos2(rect.right() - RESIZE_EDGE, rect.center().y),
                vec2(2.0 * RESIZE_EDGE, 24.0),
            ),
            Rect::from_min_max(
                pos2(
                    rect.left() + slant + RESIZE_CORNER,
                    rect.bottom() - RESIZE_EDGE,
                ),
                pos2(rect.right() - slant - RESIZE_CORNER, rect.bottom()),
            ),
        )
    } else {
        let corner = Rect::from_min_max(rect.max - vec2(RESIZE_CORNER, RESIZE_CORNER), rect.max);
        (
            corner,
            Rect::from_min_max(
                pos2(rect.right() - RESIZE_EDGE, rect.top() + RESIZE_CORNER),
                pos2(rect.right(), corner.top()),
            ),
            Rect::from_min_max(
                pos2(rect.left() + RESIZE_CORNER, rect.bottom() - RESIZE_EDGE),
                pos2(corner.left(), rect.bottom()),
            ),
        )
    };
    let handles = [
        (
            right,
            "right",
            vec2(1.0, 0.0),
            CursorIcon::ResizeHorizontal,
            "width",
        ),
        (
            bottom,
            "bottom",
            vec2(0.0, 1.0),
            CursorIcon::ResizeVertical,
            "height",
        ),
        (
            corner,
            "corner",
            vec2(1.0, 1.0),
            CursorIcon::ResizeNwSe,
            "size",
        ),
    ];
    let mut delta = egui::Vec2::ZERO;
    let mut dragged = false;
    let mut lit = false;
    for (handle, salt, axes, cursor, what) in handles {
        let r = ui.interact(handle, id.with(("resize", salt)), Sense::drag());
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, true, format!("resize {salt}"))
        });
        if r.dragged() {
            dragged = true;
            delta += r.drag_delta() * axes;
        }
        lit |= r.hovered() || r.dragged();
        r.on_hover_cursor(cursor)
            .on_hover_text(format!("Drag to change the window's {what}"));
    }
    let color = if lit {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let stroke = egui::Stroke::new(1.0, color);
    if hex {
        // the grips show while the pointer is over the hexagon: two strokes along the lower right face, a
        // tick at the right vertex and one on the bottom face
        if dragged || ui.rect_contains_pointer(rect) {
            let along = vec2(0.5, -3f32.sqrt() / 2.0);
            let inward = vec2(-3f32.sqrt() / 2.0, -0.5);
            let on_face = pos2(
                rect.right() - slant / 2.0,
                rect.bottom() - rect.height() / 4.0,
            );
            for inset in [4.0, 7.0] {
                let mid = on_face + inward * inset;
                ui.painter()
                    .line_segment([mid - along * 6.0, mid + along * 6.0], stroke);
            }
            let vertex = pos2(rect.right() - 6.0, rect.center().y);
            ui.painter()
                .line_segment([vertex - vec2(0.0, 5.0), vertex + vec2(0.0, 5.0)], stroke);
            let foot = pos2(rect.center().x, rect.bottom() - 4.0);
            ui.painter()
                .line_segment([foot - vec2(6.0, 0.0), foot + vec2(6.0, 0.0)], stroke);
        }
    } else {
        // the grip: two short diagonal strokes in the corner
        for inset in [4.0, 8.0] {
            let a = pos2(rect.right() - inset, rect.bottom() - 3.0);
            let b = pos2(rect.right() - 3.0, rect.bottom() - inset);
            ui.painter().line_segment([a, b], stroke);
        }
    }
    dragged.then(|| (rect.size() + delta).max(RESIZE_LEAST))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::Machine;

    struct Wire {
        up: bool,
        got: Vec<(String, Parcel)>,
    }

    impl Remote for Wire {
        fn machines(&self) -> Vec<Machine> {
            vec![Machine::new("m2", "bench PC")]
        }

        fn send(&mut self, machine: &str, parcel: Parcel) -> Result<(), String> {
            if !self.up {
                return Err("link down".into());
            }
            self.got.push((machine.to_owned(), parcel));
            Ok(())
        }
    }

    #[test]
    fn pop_out_and_back_keeps_the_widget() {
        let mut dock = Dock::new();
        let a = dock.add("a");
        let b = dock.add("b");
        assert_eq!(dock.ids(ViewportSlot::MAIN, false), [a, b]);
        assert_eq!(dock.apply(a, FrameAction::PopOut), Applied::Moved);
        assert_eq!(dock.ids(ViewportSlot::MAIN, false), [b]);
        assert_eq!(dock.ids(ViewportSlot::MAIN, true), [a]);
        dock.apply(a, FrameAction::DockBack);
        assert_eq!(dock.ids(ViewportSlot::MAIN, false), [a, b]);
        assert_eq!(dock.get(a).map(|s| s.widget), Some("a"));
    }

    #[test]
    fn windows_exist_while_they_hold_a_widget() {
        let mut dock = Dock::new();
        let a = dock.add("a");
        let b = dock.add("b");
        dock.apply(a, FrameAction::PopOut);
        dock.apply(a, FrameAction::SendToViewport(ViewportTarget::New));
        let second = ViewportSlot(1);
        assert_eq!(dock.viewports(), [ViewportSlot::MAIN, second]);
        // it arrives in that window's grid, and can float there again
        assert_eq!(dock.ids(second, false), [a]);
        dock.apply(a, FrameAction::PopOut);
        assert_eq!(dock.ids(second, true), [a]);
        dock.apply(b, FrameAction::SendToViewport(ViewportTarget::New));
        assert_eq!(dock.viewports().len(), 3);
        dock.apply(
            b,
            FrameAction::SendToViewport(ViewportTarget::Existing(second)),
        );
        assert_eq!(dock.viewports(), [ViewportSlot::MAIN, second]);
        dock.bring_back(second);
        assert_eq!(dock.viewports(), [ViewportSlot::MAIN]);
        assert_eq!(dock.ids(ViewportSlot::MAIN, false), [a, b]);
    }

    /// Shows the dock's OS windows as eframe would; those in `closing` are asked to close.
    fn show(dock: &mut Dock<&'static str>, closing: &[ViewportSlot]) -> Vec<(SlotId, FrameAction)> {
        show_with(dock, closing, |_, _, _| {})
    }

    /// [`show`] with something in the windows.
    fn show_with(
        dock: &mut Dock<&'static str>,
        closing: &[ViewportSlot],
        mut add: impl FnMut(&mut Dock<&'static str>, &mut Ui, ViewportSlot),
    ) -> Vec<(SlotId, FrameAction)> {
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        egui::Context::set_immediate_viewport_renderer(|ctx, mut window| {
            let mut input = egui::RawInput {
                viewport_id: window.ids.this,
                ..Default::default()
            };
            input.viewports = ctx.input(|i| i.raw.viewports.clone());
            ctx.run_ui(input, |ui| (window.viewport_ui_cb)(ui))
                .drop_without_applying_deltas();
        });
        let mut input = egui::RawInput::default();
        for slot in dock.viewports() {
            let mut info = egui::ViewportInfo::default();
            if closing.contains(&slot) {
                info.events.push(egui::ViewportEvent::Close);
            }
            input.viewports.insert(dock.viewport_id(slot), info);
        }
        let mut picked = Vec::new();
        ctx.run_ui(input, |ui| {
            picked = dock.show_viewports(ui.ctx(), "app", &mut add);
        })
        .drop_without_applying_deltas();
        picked
    }

    #[test]
    fn closing_an_os_window_asks_to_close_each_of_its_widgets() {
        let mut dock = Dock::new();
        let [grid, floating, alone, _main] = ["a", "b", "c", "d"].map(|w| dock.add(w));
        let shared = ViewportSlot(1);
        dock.apply(grid, FrameAction::SendToViewport(ViewportTarget::New));
        let there = ViewportTarget::Existing(shared);
        dock.apply(floating, FrameAction::SendToViewport(there));
        dock.apply(floating, FrameAction::PopOut);
        dock.apply(alone, FrameAction::OwnWindow);
        assert_eq!(show(&mut dock, &[]), [], "nothing closes by itself");

        let close = |id| (id, FrameAction::Close);
        let picked = show(&mut dock, &[shared]);
        assert_eq!(picked, [close(grid), close(floating)]);
        assert_eq!(dock.ids(shared, false), [grid], "the host closes them");
        assert_eq!(show(&mut dock, &[ViewportSlot(2)]), [close(alone)]);
        // quitting closes the main window: the others are for the next start
        assert_eq!(show(&mut dock, &[ViewportSlot::MAIN]), []);
    }

    /// egui hands the events only to the first pass of a frame, and runs another when a widget asks for it.
    #[test]
    fn a_close_counts_when_a_widget_discards_the_pass() {
        let mut dock = Dock::new();
        let [a, _main] = ["a", "b"].map(|w| dock.add(w));
        dock.apply(a, FrameAction::OwnWindow);
        let mut passes = 0;
        let picked = show_with(&mut dock, &[ViewportSlot(1)], |_, ui, _| {
            passes += 1;
            if passes == 1 {
                ui.ctx().request_discard("a widget measured itself");
            }
        });
        assert_eq!(passes, 2);
        assert_eq!(picked, [(a, FrameAction::Close)]);
    }

    #[test]
    fn a_widget_alone_has_an_os_window_of_its_own() {
        let mut dock = Dock::new();
        let a = dock.add("a");
        let b = dock.add("b");
        assert_eq!(dock.apply(a, FrameAction::OwnWindow), Applied::Moved);
        let own = ViewportSlot(1);
        assert_eq!(dock.alone_in(own), Some(a), "the window is the widget's");
        assert_eq!(
            dock.ids(own, false),
            [a],
            "the widget is all the window holds"
        );
        assert_eq!(
            dock.moves(None).viewports,
            [ViewportSlot::MAIN],
            "the menus offer no grid there"
        );
        dock.apply(
            b,
            FrameAction::SendToViewport(ViewportTarget::Existing(own)),
        );
        assert_eq!(dock.alone_in(own), Some(a), "still alone");
        assert_eq!(
            dock.ids(ViewportSlot(2), false),
            [b],
            "a send there opens a new window"
        );

        let json = serde_json::to_string(&dock).expect("a dock saves");
        let mut dock: Dock<String> = serde_json::from_str(&json).expect("and loads");
        assert_eq!(dock.alone_in(own), Some(a), "kept with the layout");

        dock.apply(a, FrameAction::DockBack);
        assert_eq!(dock.alone_in(own), None, "its window is gone");
        assert_eq!(
            dock.ids(ViewportSlot::MAIN, false),
            [a],
            "back in the main grid"
        );
        dock.apply(b, FrameAction::OwnWindow);
        dock.apply(b, FrameAction::PopOut);
        assert_eq!(
            dock.ids(ViewportSlot::MAIN, true),
            [b],
            "out of its window, floating over the main one"
        );
    }

    #[test]
    fn scoped_docks_have_window_ids_of_their_own() {
        let (one, two) = (Dock::<u8>::scoped("one"), Dock::<u8>::scoped("two"));
        let second = ViewportSlot(1);
        assert_ne!(one.viewport_id(second), two.viewport_id(second));
        assert_eq!(one.viewport_id(ViewportSlot::MAIN), egui::ViewportId::ROOT);
        let old: Dock<u8> = serde_json::from_str(r#"{"slots":[],"next_id":0}"#)
            .expect("a save without a scope loads");
        assert_eq!(old.scope(), "");
    }

    #[test]
    fn a_sent_widget_leaves_only_when_the_send_worked() {
        let mut dock = Dock::new();
        let a = dock.add(7_u32);
        dock.get_mut(a).unwrap().frame.size = crate::SizeMode::Wide;
        dock.get_mut(a).unwrap().frame.height = crate::HeightMode::Tall;
        let mut wire = Wire {
            up: false,
            got: Vec::new(),
        };
        let action = FrameAction::SendToMachine("m2".into());
        assert_eq!(dock.apply(a, action), Applied::Send("m2".into()));
        let pack = |w: &u32| Ok(("seven".to_owned(), w.to_string()));
        assert_eq!(dock.send(a, "m2", &mut wire, pack), Err("link down".into()));
        assert_eq!(dock.len(), 1, "a failed send keeps the widget");
        wire.up = true;
        assert_eq!(dock.send(a, "m2", &mut wire, pack), Ok(()));
        assert!(dock.is_empty());
        let (machine, parcel) = &wire.got[0];
        assert_eq!(machine, "m2");
        assert_eq!(
            (parcel.title.as_str(), parcel.widget.as_str(), parcel.size),
            ("seven", "7", crate::SizeMode::Wide)
        );
        let arrived = parcel.frame_state();
        assert_eq!(
            (arrived.size, arrived.height),
            (crate::SizeMode::Wide, crate::HeightMode::Tall)
        );
        assert_eq!(dock.apply(a, FrameAction::PopOut), Applied::Gone);
    }

    #[test]
    fn menus_offer_the_remote_only_when_there_is_one() {
        let dock: Dock<u8> = Dock::new();
        assert!(dock.moves(None).machines.is_none());
        let wire = Wire {
            up: true,
            got: Vec::new(),
        };
        let moves = dock.moves(Some(&wire));
        assert_eq!(moves.machines.map(|m| m.len()), Some(1));
        assert_eq!(moves.viewports, [ViewportSlot::MAIN]);
    }
}
