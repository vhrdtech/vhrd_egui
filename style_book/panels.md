---
level: basic
---

# Panels

A panel shows one part of a device and lets a person change it. This page builds a small one, then shows a large one,
and then the same device with less room.

## Three pieces: the data, the drawing, and the requests

Keep these three apart, and the panel stays easy to test and to draw again elsewhere.

1. The data is what the device last said. It is a plain struct that knows nothing about the screen.
2. The drawing is one function. It reads the data and changes nothing.
3. The requests are what the person asked for. The function returns them, and the app sends them to the device.

```rust
--8<-- "ve_demo/tests/it/style_book/panel.rs:data"
```

The panel changes only when the device has answered. A person therefore never sees a state that the device does not
have.

## A small panel

<div class="shots" markdown>

![A panel with a switch in a wire, a current, and a power cycle, dark](pictures/panel_dark.png) ![A panel with a switch in a wire, a current, and a power cycle, light](pictures/panel_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/panel.rs:panel"
```

The app calls the function in every frame:

```rust
--8<-- "ve_demo/tests/it/style_book/panel.rs:call"
```

- A [`PanelCard`] is the frame: the name, what the thing is, its state, and the actions that belong to all of it.
- A [`ve_device::Section`] is a group with a picture and a name. Its main button or a fact can stand at the right of the name.
- A [`ve_device::row`] puts a name before a control, so that the controls of a panel start at the same place.
- One [`ve_device::State`] goes to every part. When the device leaves, all of them turn grey together.

## A large panel

Six states of one panel: live, live with a limit, in a power cycle, cut by its guard, before the first answer, and with
its device away. Nothing moves between them.

![The Power panel in six states, dark](pictures/power_dark.png)

![The Power panel in six states, light](pictures/power_light.png)

Its code is the best start for a panel of your own:
[gallery/power.rs](https://github.com/vhrdtech/vhrd_egui/blob/main/ve_device/src/gallery/power.rs).

## Values that can turn round

A battery can take current and give it back. Give a [`ve_device::Lane`] for such a value a lower edge below zero with
`Lane::bottom`. The lane then shows a line at zero, and the area under the trace starts at that line, so a person sees the
direction without its colour. Pass the same span while the values move. A lane that changes its scale all the time is
hard to read.

Write the totals with `Number::amp_hours` and `Number::watt_hours`. They take coulombs and joules, and they always show
the same number of decimals for a unit. A charge that flowed back has a minus sign.

A Meter panel with both is in
[gallery/meter.rs](https://github.com/vhrdtech/vhrd_egui/blob/main/ve_device/src/gallery/meter.rs).

## Draw the thing, not a form

- Show a control as the thing it changes. A switch for power sits in the wire that it opens, and a limit is a mark on the
  value that it limits.
- Put the main thing first and largest. A person must find it without reading.
- Say on the button what a click does and how much: "Cut 500 ms", or "Cut 5" when it acts on five devices.
- Keep a control in its place when it cannot be used now, and pass `State::not_now` with the reason.
- Name what this device never has in one quiet line at the foot, with `PanelCard::not_here`.

## A picture of the board

When a panel is about pins, show the board itself, so that a person finds the pin on the bench. A [`ve_device::Board`]
is data: an outline, parts, contacts, and holes in millimetres. The outline is an SVG path, which a drawing exported
from the board's design contains.

<div class="shots" markdown>

![A small board with a plug, a chip, and a header, dark](pictures/small_board_dark.png) ![A small board with a plug, a chip, and a header, light](pictures/small_board_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/panel.rs:board"
```

A [`BoardPicture`] draws it. The panel says what each contact and each piece of copper carries now, and the picture
gives them their colours:

```rust
--8<-- "ve_demo/tests/it/style_book/panel.rs:board_picture"
```

A [`PlugFront`] shows the contacts of a USB-C plug where they sit. Here are a board and its plug: live, plugged in the
other way round, before the first answer, and away.

![A board and the front of its plug in four states, dark](pictures/board_dark.png)

![A board and the front of its plug in four states, light](pictures/board_light.png)

Do not use a board as decoration. If nobody has to find a pin or a part, a wire or a name is quicker to read.

## One line for each panel

A bench with several devices needs all of them in view. A [`PanelLine`] shows a panel in one line: the main value, its
last seconds, one fact, and one control.

<div class="shots" markdown>

![A device in one line, dark](pictures/line_dark.png) ![A device in one line, light](pictures/line_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/panel.rs:line"
```

With less room, the line gives up the least important part first: the second fact, then the lane, and then the name. The
value and the control always stay. Here are the lines of a device in four states, and then at three smaller widths:

![The lines of a device, dark](pictures/lines_dark.png)

![The lines of a device, light](pictures/lines_light.png)

## A strip at the edge of a window

A [`Strip`] is 64 points wide. Use it when the window belongs to something else, such as a recording, and a person still
needs the main switch and the main value.

<div class="shots" markdown>

![Five strips, dark](pictures/strips_dark.png) ![Five strips, light](pictures/strips_light.png)

</div>

The code of both is in
[gallery/small.rs](https://github.com/vhrdtech/vhrd_egui/blob/main/ve_device/src/gallery/small.rs).
Do not make a smaller copy of a panel yourself: a person who knows one line or one strip then knows them all.
