# Moving an app from egui 0.36 to 0.38

This page lists what an app on the stack changes for egui 0.38.1. The first section is about losses that no compiler reports, so read it even when the app builds. egui_tabular, im_promise, and vhrd_egui were moved with these steps.

## Changes the compiler does not report

| What happens | Before (0.36) | After (0.38) |
|---|---|---|
| Copy and paste stop reaching other programs | `eframe = { default-features = false, .. }` includes the system clipboard | Add `"clipboard"` to the features of `eframe` |
| Emoji and many symbols turn into boxes | `default_fonts` includes the emoji fonts | `egui = { features = ["monochrome_emoji_fonts"] }`; `ve_theme` with its feature `fonts` does it for you |
| The window opens once at its default size and place | eframe saves the place in its old form | Nothing to change: eframe cannot read the old form, ignores it, and saves the new one |
| A tooltip becomes the accessible name of a widget without one | Such a widget has no name | `.labelled_by(label.id)` or `.accessible_name("Rate")`, called before `.on_hover_text(..)` |
| Ctrl+Tab switches the tabs of an `egui_tiles` container | The keys reach the app | `fn cycle_tabs_with_keyboard(&self) -> bool { false }` in the `Behavior`; `ve_app` does it for you |
| egui's own look has larger padding, rounder corners, and other greys | `button_padding` 4 × 1, `interact_size.y` 18 | 8 × 2 and 20; an app with `ve_theme::setup` keeps its look |
| A submenu gets the fill, line, and margin of the whole app | It takes `Frame::menu` of the `Ui` it is opened in | Give the style along: `SubMenu::new().config(MenuConfig::new().style(style))` |
| The text of a field moves by a point under the pointer | `TextEdit::margin(..)` is safe with a theme whose widgets grow on hover | Set `ui.spacing_mut().button_padding` in a scope and leave `margin` out |
| The theme picker of egui shows icons without words | `egui::global_theme_preference_buttons(ui)` | `ve_theme::theme_picker(ui)` keeps the words |
| Tables have stripes by default | `visuals.striped` | `visuals.table.striped` and `visuals.grid.striped` |
| `request_repaint_after(d)` wakes after `d` | It wakes one predicted frame earlier | Remove code that makes up for the early frame |
| A flick on a touch screen scrolls further and springs back at the end | Constant friction, hard stop | `spacing.scroll.kinetic` sets both |

## Cargo.toml

| Before | After |
|---|---|
| `egui`, `eframe`, `egui-wgpu`, `egui-winit`, `egui_kittest`, `epaint` 0.36 | 0.38.1 |
| `egui_tiles` 0.17 | 0.19 |
| `egui-phosphor` 0.14 | 0.15 |
| `wgpu` 30 | 30, unchanged |

Run `cargo tree -d | grep egui` afterwards. A second egui in the list means that a dependency still needs its own move, because one app cannot mix two versions.

## Ids

| Before | After |
|---|---|
| `Id::new("x")` | `Id::unique("x")`, with the same value, so saved state is still found |
| `Glide::new("x")`, `Tree::empty("x")`, and other `impl Into<Id>` | `Glide::new(Id::unique("x"))` |
| `ui.id()` | `ui.scope_id()` |
| `UiStack::id` | `unique_id`, never `scope_id`: scopes side by side share that one |
| `UiBuilder::new().id(id)` | `UiBuilder::new().scope_id(id)` |
| `impl AsId` | `impl AsIdSalt` |

## Accessibility roles

| Before | After |
|---|---|
| `WidgetType` | `egui::Role`, which is `accesskit::Role` |
| `WidgetInfo { typ, .. }` | `WidgetInfo { role, .. }` |
| `WidgetType::Other`, `TextEdit`, `Checkbox` | `Role::Unknown`, `TextInput`, `CheckBox` |
| `WidgetType::SelectableLabel`, `DragValue`, `ColorButton` | `Role::Button`, `SpinButton`, `ColorWell` |
| `WidgetType::Panel`, `ResizeHandle` | `Role::Pane`, `Splitter` |
| `WidgetType::CollapsingHeader`, seen as `Role::Button` | `Role::DisclosureTriangle`; a test that looks for a button changes too |

## Widgets and style

| Before | After |
|---|---|
| `TextEdit::vertical_align(Align::Center)`, `horizontal_align(..)` | `.align(Align2::LEFT_CENTER)`; one line is centred vertically without it |
| `visuals.code_bg_color` | `visuals.code.bg_color` |
| `scroll_area::State::offset`, read | `state.clamped_offset()` |
| `scroll_area::State::offset`, written | `ScrollArea::vertical_scroll_offset(y)` or `horizontal_scroll_offset(x)` |
| `Atom::custom(id, ..)` | `Atom::custom(IdSalt::new(id), ..)` |
| The text `"⏵"` in the label of a submenu button | A painted arrow, so the label is the plain text |

## Pictures and rendering

| Before | After |
|---|---|
| `ViewportCommand::Screenshot(UserData)`, then `Event::Screenshot` | `ViewportCommand::Screenshot(callback)`; the callback asks for the repaint that uses the picture |
| `image.size`, `image.pixels` of a `ColorImage` | `image.resolution()`, `image.pixels()`, `image.pixels_mut()` |
| `texture.size()` | `texture.resolution()` |
| `ClippedShape { clip_rect, shape }` | `ClippedShape::new(clip_rect, shape)` |
| `Event::MouseWheel { .. }` built by hand | One field more: `source: MouseWheelSource::Unknown` |
| `render_state.surface_config` | `frame.set_wgpu_surface_config(..)` |

## Tests with egui_kittest

| What the test says | What to change |
|---|---|
| `No glyph for ..`, naming a character of the app's own fonts | Install fonts before the first pass: `Harness::builder().with_context_setup(ve_theme::setup)` in place of `setup(&h.ctx)` after `build_ui` |
| `No glyph for ..`, for a character that no font has | Use another character. Where a box is right, call `.allow_missing_glyphs()` |
| `.. widget(s) lack accessible name` | Name the widget. `ve_theme`'s `PropertyRow` and settings rows name their controls |
| `Found two or more nodes` for the text of a tooltip | The widget took the tooltip as its name. Give it one of its own |
| The last node that a query finds is not in the newest menu | Menus and popups now hang under the widget that opened them, so look for the entry that was not there before |
| Animations stand still after moving `setup` | The harness switches them off after `with_context_setup`. Set `animation_time` after `build_ui` where a test measures one |

Redraw the pictures with `UPDATE_SNAPSHOTS=1` and compare each one with the old one before you accept it.

## Saved state

The zoom, the theme, the places of `egui::Window`s, and an `egui_tiles` layout that 0.36 saved open in 0.38. `ve_app/tests/ui/restore.rs` proves it with files that 0.36 wrote.

Two things start anew, without an error. The place of the main window is lost once, as the first table says. Open headers, panel widths, and scroll offsets are lost too, because egui saves them under a number of their Rust type. That number changes with every version of egui, so this happens at each update, not only at this one.
