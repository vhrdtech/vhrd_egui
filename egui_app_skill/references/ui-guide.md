# UI guide for vhrd egui apps: the egui code

The rules every app on vhrd_egui follows are in the UX guide,
[`docs/ux-guide.md`](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md) in vhrd_egui: each rule once,
with why, an example and its source. This page is its egui half: for each rule, the helper to call and a snippet
(helpers in `ve_basics`, `ve_dash`, `ve_theme`, `ve_frame`). Read both before writing UI, and apply them to every
widget you write or touch. The headings follow the guide's sections; a rule without egui code (bots, web pages,
the keyboard layer still to come) is only in the guide.

The parts of a panel with pictures are in the style book,
[`style_book/`](https://github.com/vhrdtech/vhrd_egui/blob/main/style_book/index.md) (`just book` there builds it).

## Rules for every UI ([guide §2](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#2-rules-for-every-ui))

### Nothing is hidden: the rest goes under a fold

A list cut for room never ends in "N more" alone: the rest goes under a `FoldRest`, collapsed by default, whose
header says what and how many (BAS-5). A tooltip listing the items is an extra, not a replacement.

```rust
// header and rest in one call
let (header, _) = ve_basics::fold_rest(ui, ("idle", session_id), format!("{n} more subagents, not busy"), |ui| {
    for a in &idle {
        agent_row(ui, a);
    }
});
header.on_hover_text(names);

// or the header in your own row (indent, glyph), the rest below it
let mut fold = ve_basics::FoldRest::new(ui, ("idle", session_id));
ui.horizontal(|ui| {
    ui.add_space(indent);
    fold.header(ui, muted(format!("↳ {n} more subagents, not busy")));
});
fold.body(ui, |ui| for a in &idle { agent_row(ui, a); });
```

In a grid or a table, put `fold.header(..)` in a row and draw the rest as rows of your own while
`fold.is_open()`. The open state lives in egui memory like a collapsing header's, so it persists and
`reset_egui_memory` folds it again.

The two exceptions: a widget's smallest fixed form (`min` of its size switch) may sum a list up as a count
("usb 3 devices") when the count's tooltip lists the items and names the switch; a popup on a `+N` is the fold's
stand-in where a fixed-width cell has no room for rows below it.

### Disabled things say why

Show it disabled, never hide it; the tooltip says why and what would enable it, and when the cause is on screen
the disabled item and the cause share a `hover_link` key:

```rust
let why_not = (!node.running).then(|| format!("not clickable: {} is stopped; start it first", node.name));
let deploy = ve_theme::ActionButton::new("Deploy", "Deploys the build to the node");
let r = ui.add(deploy.disabled_because(why_not));
ve_basics::hover_link(ui, ("node", &node.name), &r); // the same key on the node's status light
```

## Look: theme, colour, type ([guide §3](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#3-look-theme-colour-type))

### Theme and tokens

`ve_theme::setup(&cx.egui_ctx)` once at startup installs the fonts and the dark and light styles; egui follows
the system preference. Colours, spacing, radii and type come from the tokens through `ve_theme::UiExt`:

```rust
use ve_theme::UiExt;
let t = ui.tokens();
ui.colored_label(t.colors.warn, "disk 91 %"); // never Color32::from_rgb(..) in app code
```

A desktop app follows the desktop theme's colours (THM-18; `ve_app`'s Shell does it already): keep the
`ColorSource` in the app's settings and show its control.

```rust
let look = ve_theme::Look::setup(&cx.egui_ctx, settings.colors); // instead of ve_theme::setup
// in the settings UI:
if let Some(source) = look.ui(ui) {
    settings.colors = source; // save it
}
```

What `Style` can't express goes into a `UiExt` helper in `ve_theme` (primary / danger button, section header,
muted label, badge). Tune the look in the gallery (`cargo run -p ve_demo -- --page gallery`) and update its
snapshots.

### Status colour never alone, categorical colours avoid red and orange

Status colours (good / warn / crit / off) always come with a text label or icon; the two series accents get
direct labels on charts. Categorical colours (labels, chips, tags, series, hosts, models) stay out of
`ve_theme::hue::ALERT_HUES` (OKLCH 5°-85°), which belong to `crit`, `warn` and `red`; a unit test checks the
colours of a view in dark and light with `hue::is_alert_hue`, `hue::delta_e` and `hue::hue_gap`.

Brand red (`red`) marks what is picked or where you are, as a thin line. It never fills a state (THM-61): on and
live take `good`, work under way takes `status.info`, trouble takes `crit`, and the ground of a picked row is `selection`:

```rust
let c = &ve_theme::Tokens::of_ui(ui).colors;
let ink = if is_live { c.good } else { c.text_muted };
ui.colored_label(ink, if is_live { "live" } else { "off" });
```

### A status glyph is drawn in its tone

egui draws every glyph as a one-colour mask, so a status emoji (✅ 🚧 ⛔ ...) inside a label takes the text
colour. In a `Ui`: `ve_theme::status_icon(ui, name, tooltip)` (THM-15). In a widget that paints its own labels (a
`ve_dash::GanttRow`, a `BurnSeries` legend entry): the glyph goes in the item's `glyph` field as
`ve_dash::Glyph::new(s.glyph, s.tone.ink(&tokens))` (DASH-25), not in its text; the status word goes in the
item's hover.

## Help and explanation ([guide §4](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#4-help-and-explanation))

### Generous tooltips

Every control, number, badge, status light and abbreviation gets one, adding to the label rather than repeating
it; multi-line is fine.

```rust
ui.button("Deploy")
    .on_hover_text("Builds the release binary and installs it on this PC (just install); no server is touched");
ui.label(format!("{rtt:.1} ms"))
    .on_hover_text("Round trip to the node over the mesh, median of the last 10 pings");
```

A button's card is a `ve_theme::Tip` (THM-64): name, key, what a click does now, or the reason after "Off:". The
theme's own buttons make it from their arguments (`ActionButton::key` adds the key); a button of your own calls it:

```rust
let r = ui.add_enabled(selected, egui::Button::new("Loop"));
let why_not = (!selected).then_some("nothing is selected. Drag on the ruler to select a stretch.");
ve_theme::Tip::new("Loop the selection")
    .key("Ctrl+L")
    .text("Plays the selected stretch again and again.")
    .off_because(why_not)
    .show(r);
```

### Build info and the app menu

`ve_basics::build_info_label(ui, &build_info!())` at the right of the top bar shows `version · sha ·
debug|release`, with the full version, SHA, build time and profile in its tooltip (BAS-1). The version badge is
the app menu, the same in every app: `ve_basics::AppMenu::badge` (or `attach` on a badge the app draws itself)
opens name, description, build and *Reset storage to defaults…* (asks first; the app puts its saved state back to
the defaults when it returns `AppMenuAction::ResetStorage`, BAS-4). `ve_app` has it in *Help* and on the status
bar. The window title shows the app name.

## Hover, selection and copy ([guide §5](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#5-hover-selection-and-copy))

### Highlight related items on hover

```rust
let r = ui.label("eth0");
ve_basics::hover_link(ui, "iface-eth0", &r);   // and the same key on the rx chart and the status light of eth0
```

`hover_link(ui, key, &response) -> bool` registers the item under the key and returns whether it is highlighted
now (hovered itself or linked to the hovered one), so custom painters can draw the highlight (BAS-3).
The highlight is an outline in the selection colour; `hover_link_outline` draws it in a stroke and radius of
your own instead, such as the theme's accent (BAS-19):

```rust
let t = ve_theme::Tokens::of_ui(ui);
let stroke = egui::Stroke::new(t.stroke.medium, t.colors.accent);
ve_basics::hover_link_outline(ui, ("actor", id), &r, stroke, t.radius.s); // and on the actor's calls and grants
```

### Labels

`ve_basics::setup_labels(ctx)` once at startup makes labels unselectable (BAS-2). Text worth copying (ids, paths,
commands, SHAs) uses `ve_basics::copyable_label(ui, text)`; a region of it (a detail panel, a log) goes inside
`ve_basics::copyable(ui, |ui| ..)` (BAS-7).

## Lists, numbers and layout ([guide §6](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#6-lists-numbers-and-layout))

### Numbers and bars

Percent bars are `ve_dash::Meter` with a fixed block count, 10 by default, `Meter::blocks(Blocks)` for 20, 25,
50 or 100; `Blocks::Auto` grows the count with the width (DASH-4, DASH-13). Any non-zero value lights at least one
block; the tooltip says the percentage and the block count (`"63 % (6 of 10 blocks)"`). Jumpy per-frame values go
through `ve_dash::Decay` (fast attack, slow release) before they drive a bar.

A live number is a `ve_dash::Reading` (an exact_units `Field`, the value or `None`, the unit) in a `Readout`,
`StatTile::reading` or `ActionChip::reading`; in a device panel a `ve_device::Number`. Never `format!` one.
Widths are learned: names, text and shared columns use `ve_dash::steady_width` or a learned-width helper in ve_dash; no fixed pixel widths in app code. Numbers use tabular digits.

### Every widget sits in the frame

`ve_frame::WidgetFrame` (FRM-1) has the parts; no home-made title bars, panel borders or size toggles. Its state
goes on the LED (`.led(status, why)`), what it is and its stats into the ⓘ (`.about`, `.info`), its forms into
the sizes (`.sizes(SizeHints::new(min, nom, wide))`: min is a fixed size, nom and wide are arrangements the body
picks from the `Size` it is given; `.tall(h)` adds the height axis, read as `area.height` in `show_area`), extra
controls on the sides or in the footer. Content that can outgrow its place scrolls (`.scroll(..)`; otherwise the
frame scrolls it anyway and warns). A `ve_app` widget returns these from `Widget::frame_spec` and draws by size
and height in `Widget::ui_sized`; the shell adds the menu (pop out, other window, other machine). Try:
`cargo run -p ve_demo -- --page frames`.

### Widgets and OS windows

Every widget can move to another OS window. One that cannot keeps the menu entries *Own OS window* and *Send to OS
window*, off and with the reason. `ve_app`'s frames do this by themselves: an app view (WID-12) is drawn from the main
window's state, so it stays there. An app's own menu or button for the same move asks the same function:

```rust
let stays = ve_app::can_leave_main_window(widget).err(); // for a view of the app: ViewInfo::can_leave_main_window
let button = ve_theme::ActionButton::new("Own window", "Moves the widget to a window of its own");
if ui.add(button.disabled_because(stays)).clicked() { /* move it */ }
```

A host without `ve_app` gives the frame its own reason: `Moves::new(viewports).leave(Err(why))`.

A widget may be drawn by another thread with another egui `Context` after a move (WID-24). It is `Send`, and
`Widget::moved(ctx)` drops its textures and paint resources and gives its threads wakers of the new `ctx`.
Connections and caches stay. More on windows: `stack.md`, "Windows".

### Panels

`egui::Panel::top(id).show(ui, ..)` / `Panel::left` and `CentralPanel::default().show(ui, ..)` inside
`WindowApp::ui` (egui 0.34+; the old `TopBottomPanel` / `SidePanel` on a `Context` are gone, and 0.36
deprecated `show_inside` in favour of `show` on a `Ui`).

### Property panels

An editor's side panel (a selected thing's properties, a review's controls) is built from `ve_theme::props`
(THM-17), not from headings, separators and grids: a `Pane` (tool bar on top, stays put while the body scrolls),
`SubPane` sections that fold and keep a summary on their header (so a folded one still says what is inside),
`Group`s of related properties, `PropertyRow` (label above the input) and `Facts` for read-only pairs. Numbers are
`ScalarField` / `VecField` with their unit, one-of-few choices `Segmented`, on/off `ToggleChip`, lists `ListView`.
Buttons that belong together outside a panel are one `ve_theme::segments::Segments` (THM-58), `in_bar` inside a bar.

```rust
use ve_theme::props::*;
SubPane::new("Placement").summary(format!("{x:.2}, {y:.2} mm · {rot:.0}°")).show(ui, |ui| {
    PropertyRow::new("Position").show(ui, |ui| {
        ui.add(VecField::new([&mut x, &mut y]).unit("mm").tooltip("The footprint's origin on the page"))
    });
    Segmented::new(&mut blend)
        .item(Blend::Normal, "Normal", "The footprint over the page")
        .item_if(Blend::Screen, "Screen", "Light where either is", (!gpu).then_some("needs wgpu"))
        .show(ui);
});
```

A text the app sets somewhere (a device's label, a setting) is a `TextField` (THM-48): Enter or a click elsewhere
commits, Escape takes it back, and the draft survives a new read of the value. It gives the text back once and sets
nothing; a text the app cannot take stays in the field as a draft.

```rust
let r = TextField::new(&device.label).label(format!("Label of {serial}")).tooltip("Your own words for it").show(ui);
if let Some(label) = &r.committed
    && let Err(e) = commands.set_label(serial, label)
{
    r.refuse(ui.ctx()); // the text stays in the field, to be fixed
    toasts.warn(e.to_string());
}
```

A card standing on a panel (a device in a list, a call waiting for an answer) is a `Group` too (THM-52):
`.raised()` fills it a step lighter, `.edge(Option<Tone>)` draws a thick edge in a tone while it is set. The
edge keeps its width when the tone goes, so a lit edge moves nothing:

```rust
Group::untitled().raised().show(ui, |ui| device_card(ui, &device));
Group::untitled().raised().edge(lit.then_some(Tone::Warn)).show(ui, |ui| approval(ui, &call));
```

An app that keeps egui's own style elsewhere calls `ve_theme::props::style_ui(ui)` at the top of the panel.

A thing's settings menu is built from `ve_theme::menu` (THM-55): one `menu_panel` with a `Header` and `Group`s, a
`FlyoutMenu` of short rows (THM-56), or `SideTabs` (THM-57). What does not apply stays named, with its reason:

```rust
use ve_theme::menu::*;
Row::new("Channels").disabled_because(mono.then_some("One value per sample")).show(ui, |ui| channels(ui));
NotFor::new("Not for a series:").item("Levels", "Only a heat map has levels").show(ui);
```

## Controls, menus and dialogs ([guide §7](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#7-controls-menus-and-dialogs))

### A list of checkboxes stays open while it is ticked

`ui.menu_button` closes after every click inside (egui 0.38): use `ve_basics::Checklist` (BAS-6) for a dropdown
of checkboxes, with the rows your own (tooltips, a greyed row saying why, a fold with the rest) or
`ve_theme::checklist_item` for a plain one:

```rust
ve_basics::Checklist::new(format!("tracks: {}", picked.len())).ui(ui, |ui| {
    for t in &tracks {
        ve_theme::checklist_item(ui, &mut picked, t, t.as_str());
    }
}).response.on_hover_text("Only tasks with one of these tracks");
```

A menu of actions (one click does one thing) stays a `menu_button`.

### Entries known only at run time (File > Recent)

A submenu whose entries change while the app runs (CHR-54): give it a `DynamicMenu` each frame; newest first as listed.
A pick comes back from `Actions::take_fired` as a `Fired` with the menu's id and the entry's `key`. An empty list
shows one disabled entry with its reason; a disabled entry says why under its label and as its tooltip.

```rust
use ve_basics::actions::{DynamicEntry, DynamicMenu};

actions.set_dynamic(
    DynamicMenu::new("file.recent", "File/Recent")
        .order(20)
        .when_empty("No recent projects", "Open or save a project and it is listed here")
        .entries(recent.iter().map(|p| {
            DynamicEntry::new(&p.id, &p.name).mark(if p.autosave { "autosave" } else { "saved" })
                .tooltip(&p.path)
        })),
);
for fired in actions.take_fired() {
    if fired.id == "file.recent" && let Some(key) = fired.key { open_project(&key); }
}
```

### A widget that needs most keys (a terminal, a remote screen)

A focused widget keeps its keys from the app's actions with a `KeyGrab` (CHR-69), declared each frame while it wants
them. The app keeps Ctrl+Shift chords (on macOS Command chords), so the keyboard always gets out; name the ones the
widget uses itself. Read no keys while `is_covered`: a menu or a dialog has them then.

```rust
use ve_basics::actions::{Chord, KeyGrab, is_covered};

const COPY: Chord = Chord { shift: true, ..Chord::command(egui::Key::C) };
KeyGrab::new(&[COPY]).declare(&response);
if response.has_focus() && !is_covered(&response) {
    send(ui.input(|i| i.events.clone()));
}
```

`ve_terminal` does this by itself. Code that reads a key without an action asks `is_grabbed(ctx, chord)` first.

### Buttons, confirms and notices

A button is a `ve_theme::ActionButton` (THM-49): its tooltip is an argument, `.primary()` makes it the prominent
one, `.danger()` the filled destructive one, `ActionButton::icon(glyph, name, tooltip)` a glyph with a name for
screen readers. `.disabled_because(why_not)` turns it off with the reason, whatever its role: it is hatched, never
filled (THM-41), and says why on hover. `UiExt::primary_button` and `danger_button` are the short form of a button
that is never off.

```rust
use ve_theme::ActionButton;

let why_not = draft.is_empty().then_some("Nothing to save: the draft has no edits");
let save = ActionButton::new("Save policy", "Puts the draft in force"); // plain: a Save is never red
if ui.add(save.disabled_because(why_not)).clicked() {
    store(&draft);
}
```

`ve_theme::ConfirmButton` (THM-51) is the helper for the rule "a tap that throws work away asks first". The
first click arms it in place, with no popup: the question in plain words, a plain Cancel and the confirm in the
crit tone, never filled or prominent. Cancel or Escape disarms it, and `show` returns whether it was confirmed
this frame. Its armed state lives in egui memory under its id salt: give each row its own. It takes
`.disabled_because(why_not)` as an `ActionButton` does.

```rust
use ve_theme::ConfirmButton;

let asked = ConfirmButton::new(("remove", &name), "Remove…", "Takes this role out of the session")
    .question(format!("Remove {name}? Its device gets a new role when it comes back."))
    .confirm("Confirm remove", "Takes this role out of the session")
    .disabled_because(busy.then_some("The last command for this role is still on its way"))
    .show(ui);
if asked.confirmed {
    remove(&name);
}
```

A question the work cannot go on without is a `ve_theme::Dialog` (THM-53), the one modal layer: a title, the
body, and `ActionButton`s that each give a typed answer. Escape or a click outside dismisses it; Enter takes the
first button that is on and `.primary()` or `.takes_enter()`; a Save is the latter, so it stays plain. Show it each frame while it is open and stop once `show` returned an outcome.

```rust
use ve_theme::{ActionButton, Dialog, DialogOutcome};

let asked = Dialog::new("import", format!("Import {name}")).show(ctx, |ui, answers| {
    ui.radio_value(&mut self.onto, Onto::New, "New track");
    answers.button(ActionButton::new("Don't import", "Leaves the file unread"), Import::Skip);
    answers.button(ActionButton::new("Import", "Reads the file").primary().disabled_because(why_not), Import::Go);
});
match asked {
    Some(DialogOutcome::Answer(Import::Go)) => self.import(),
    Some(DialogOutcome::Answer(Import::Skip) | DialogOutcome::Dismissed) => self.asking = None,
    None => {}
}
```

The guide's rules for toasts and alerts, and messages next to a field have no helper of their own yet: label
buttons with a verb (`"Reset storage to defaults…"`), and keep a validation message right under its field in
`ui.tokens().colors.warn`.

An editor that applies its edits only on Save (a policy, a form) keeps them in a `ve_basics::Draft` (BAS-16): the
value in force, the draft, and up to `DRAFT_UNDO_MAX` steps of undo. Each `edit` that changes the draft is one
step; the steps are not named, so the Undo button's tooltip says what it takes back.

```rust
// each frame: the value in force as read; an unedited draft follows it
self.rules.follow(shown.policy.clone());
let title = if self.rules.edited() { "Policy (edited, not saved)" } else { "Policy" };
self.rules.edit(|draft| rules_ui(ui, draft)); // the frame's edits are one step
let undo = ui
    .add_enabled(self.rules.can_undo(), egui::Button::new("Undo"))
    .on_hover_text("Takes back the last change to the draft")
    .on_disabled_hover_text("Nothing to undo: the draft has not changed");
if undo.clicked() {
    self.rules.undo();
}
```

### Device panels

The panel of a device (a power switch, a probe, a sound card) is built from `ve_device` (DEV-2). A control shows the
thing it changes: `WireSwitch` is a gap in the wire, `LimitBar` a mark on the live value, `Dip` the time as the dip it
makes. The others: `WordSwitch`, `Value` of a `Number`, `PanelButton`, `Choice`, `Tile`, `Pin`, `Lane`, `Steps`,
`TextEntry`. Each takes one `State`, looks the same in it as every other, and only asks. The demo page `device` shows
them all; the style book (`just book`) says when to use which.

```rust
use ve_device::{State, WireSwitch};

let state = match self.asked {
    Some(on) => State::switching(on),
    None => State::Ready,
};
// The switch only asks: it moves when the device's answer changes `self.reported`.
let vbus = WireSwitch::new("Plug VBUS", "Power to the device", self.reported).state(state).show(ui);
if let Some(on) = vbus.wanted {
    self.asked = Some(on);
    self.dongle.set_vbus(on);
}
```

### Settings forms come from the settings schema

An app's settings are one serde type declared with vhrd_cli's `vc_settings` (a doc line and a default per field).
`ve_settings::Layered` loads its layers and makes the rows of the settings panel from it (CHR-35): no row is
written by hand. A change goes into the user's file; one not saved comes back for the bottom bar.

```rust
let tool = vc_settings::Tool::<MySettings>::new("my_app", env!("CARGO_PKG_VERSION"));
let sources = ve_settings::Sources::new(&tool, vc_settings::Files::of_process("my_app"), |k| std::env::var_os(k), sets);
let mut layered = ve_settings::Layered::load(tool, sources);
// in the Settings window:
panel.show(ui, &mut state, |s| layered.category(s, "net", "Network", "Where the app listens"));
for failed in layered.take_failed() {
    bar.warn(format!("The setting was not saved: {failed}"));
}
```

Something that needs attention blinks in place instead of popping up: `ve_theme::motion::blink` while it waits,
`motion::blink_after` for a while (8 s) after it arrives, then steady (THM-50). Both stay on under reduced motion
and repaint only at a flip.

```rust
use ve_theme::motion;
let edge = if motion::blink(ui) { t.colors.warn } else { t.colors.line }; // a card waiting for an answer
let shown = if motion::blink_after(ui, arrived) { waiting } else { 0 }; // arrived: ui.input(|i| i.time) then
```

## Speed, state and errors ([guide §9](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#9-speed-state-and-errors))

- Keep the UI thread free: no blocking I/O or long computation inside `ui()`; workers send results and wake the
  UI. A worker that fails sends its error too. For what a screen shows, publish a snapshot (below); for events
  that must each arrive, use a channel, wake the window and drain it per frame. A thread never holds an
  `egui::Context` (BAS-20). What wakes the window it works for ([stack.md](stack.md), "Shared state"):
  - a window's app gives the thread the window's `WindowHandle`: `wake()`;
  - a `ve_app` widget gives it `Repainter::new(ctx.clone())`: `repaint()`. It makes a new one in `Widget::moved`, for
    the window it is in then. `shell.repainter()` wakes the main window only.
- For an async API, poll its futures from the frames (below).
- Three kinds of state: *settings* or *seed* (what the user configured, serialized), *visual* (layout, view
  state, serialized), *transient* (connections, caches, rebuilt at start, in `Widget::init` for a `ve_app`
  widget, never serialized). Saved structs carry `#[serde(default)]` so new fields load from old files;
  transient fields are `#[serde(skip)]`, e.g. `conn: Option<Device>`.
- No `unwrap` / `expect` on data from disk, the network or the user: show the error in the UI with the next
  step.
- `ve_basics::StartupGuard` moves the saved state aside when the last start died (PLT-4); the template wires it
  in `main.rs`.

### Calls as promises

A panel that calls an async API (a device, a session, the disk) makes each call an `im_promise::Promise` and reads
it once per frame (BAS-17). The call runs on the app's runtime, never in a frame; its answer asks for a frame, so
nothing polls while nothing moves. Dropping the promise cancels the call. Each call has a `Spec`: a read retries
transient errors by itself, a command runs once unless marked `idempotent()`. `Feed` runs a panel's reads on a
timer and its commands beside them; a finished command reads again. `calls::status` draws one promise: nothing for
the first 200 ms, then a spinner with its progress or its retry, then a failure with Retry.

```rust
use ve_basics::calls::im_promise::{Promise, Runtime, Spec};
use ve_basics::calls::{Feed, status};

struct DevicesPanel {
    api: Api,
    calls: Runtime,                      // transient: the app's runtime, handed in by Widget::init
    feed: Feed<Done, ApiError>,          // transient: #[serde(skip)]
    devices: Option<Vec<Device>>,
    failed: Option<String>,              // why the last rescan failed
}

// in ui(): take what finished, then draw
let (api, calls) = (self.api.clone(), self.calls.clone());
for done in self.feed.poll(ui.ctx(), || {
    let api = api.clone();
    Promise::call(&calls, Spec::read("devices.list"), move || read(api.clone()))
}) {
    match done {
        Ok(Done::Read(devices)) => self.devices = Some(devices),
        Ok(Done::Sent) => {}
        Err(failure) => self.failed = Some(t!("devices-rescan-failed", reason = failure.to_string())),
    }
}
if let Some(reading) = self.feed.reading_mut() {
    status(ui, reading, &t!("devices-reading")); // spinner, retry line, or the failure with Retry
}
let why = self.feed.is_full().then(|| t!("devices-rescan.full"));
let rescan = ui.add(ActionButton::new(t!("devices-rescan"), t!("devices-rescan.tooltip")).disabled_because(why));
if rescan.clicked() {
    let (api, calls) = (self.api.clone(), self.calls.clone());
    let _sent = self.feed.send(move || Promise::call(&calls, Spec::command("devices.rescan"), move || rescan_bus(api.clone())));
}
for command in self.feed.commands_mut() {
    status(ui, command, &t!("devices-rescanning"));
}
```

- The app makes one `Runtime` at start (`Runtime::tokio(handle, Wake::from_fn(move || repainter.repaint()), Settings::default())`) and hands
  it to `ShellOptions::calls`: the Debug window then lists every call in flight, and a slow frame's warning
  (`ui.frame.slow`) names the calls started in it.
- Disk and other blocking work run on the runtime's blocking threads (`spawn_blocking`), never in `ui()`.
- `Feed::new(period)` reads in the first frame, then each period; `read_within(ctx, after)` brings the next read
  forward for something that ends at a known time. A failed read stays on `read_failure()` until Retry reads again.
- A read that follows something other than a timer (a change feed) is a `calls::Trigger` of the app's own:
  `Feed::with_trigger(trigger)`.
- A single call without reads is a `Promise` field of its own, drawn with `status`; `calls::waker(ctx)` serves any
  API that takes a `Waker` to tell the UI of a change.
- Tests run the calls on `Runtime::manual` (feature `test-support`): `settle()` runs what is ready, `advance(d)`
  moves its clock.

### Comes back fast

The worker owns the full data and publishes the compact view with `ve_basics::snapshot` (BAS-12); `ui()` takes
the latest one each frame and only draws it.

```rust
use ve_basics::{perf, snapshot};

struct LogPanel {
    path: PathBuf,                           // seed
    view: Option<snapshot::Reader<LogView>>, // transient: #[serde(skip)]
}

fn start(ctx: &egui::Context, path: PathBuf) -> snapshot::Reader<LogView> {
    let (out, view) = snapshot::channel(ctx);
    std::thread::spawn(move || {
        let mut log = Log::default(); // the big data stays here
        loop {
            let read = log.read_more(&path); // blocks until there is more
            let failed = read.is_err();
            // LogView: the rows on screen and the totals, formatted; the error, if any
            if !out.publish(LogView::of(&log, read)) || failed {
                break;
            }
        }
    });
    view
}

// in ui()
let view = self.view.get_or_insert_with(|| start(ui.ctx(), self.path.clone()));
let Some(log) = view.take(ui.ctx()) else {
    ui.label(if view.is_closed() {
        "The log reader stopped before its first result. Reopen the panel to retry."
    } else {
        "Reading the log…"
    });
    return;
};
```

- Drop the `Arc` with the frame; keeping it in `self` moves the freeing of old views onto the UI thread.
- Publish when the view changed, at the rate the screen should follow: each publish asks for a frame.
- What the user picks (filter, scroll position) goes to the worker through a channel; `ui()` keeps drawing the
  last view until the new one arrives.
- `view.is_closed()` after a first result means the data stopped: say so beside it.
- The helper starts no thread. On the web, publish from a task or a message handler.
- Name the scopes of what can take long, so a stall says which part it was. `ve_app` already has one per widget;
  add the parts inside:

```rust
let rec = perf::recorder(ui.ctx()); // None without a recording host; in a widget, fetch once and keep it
let _scope = rec.as_ref().map(|r| r.scope("log.rows"));
```

### Coming back from swap: warm gate and trim

The template's `App` keeps a `ve_shell::ResumeGuard` (presence, prefetch, return stages) and calls it in
`WindowApp::logic`, which also runs while the window is hidden (CHR-32, OS-9). A part that is costly to
draw goes through `ve_shell::resume::part`: while a return warms, parts are drawn one by one under the frame
budget and the rest show "Coming back…".

```rust
// in ui(): the guard already ran in logic()
ve_shell::resume::part(ui, egui::Id::unique("plot"), |ui| self.plot.show(ui));
```

A part that holds memory it can rebuild (decoded images, caches) registers a trimmer once; the app trims at
`TrimLevel::Hidden` after a long hide (the template does) and may at `TrimLevel::Pressure` (BAS-13):

```rust
use ve_basics::trim::{self, TrimLevel, Trimmer};
impl Trimmer for Thumbs { /* name, bytes, trim */ }
trim::register(ctx, &thumbs); // the registry holds a weak reference: keep the Arc
```

- `part` ids are stable per part; the first frames of a return draw at least one new part, so the window answers.
- Trim only what rebuilds on demand; a trim never changes what the next frame draws.

## Where the code lives ([guide §12](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#12-where-the-code-lives-and-how-it-is-checked))

A widget or layout helper another app could use goes into vhrd_egui (ve_frame, ve_dash, ve_basics, ve_theme)
with a doc example, not the app. UI behaviour is tested headless with egui_kittest (`kittest.md`).
