---
level: basic
---

# The whole panel

A device panel answers three questions from top to bottom: which device this is, whether it needs something from you,
and what it does now. Settings and details come last.

<div class="shots" markdown>

![A panel with a header, notices, live levels, inputs, and settings, dark](pictures/panel_dark.png) ![A panel with a header, notices, live levels, inputs, and settings, light](pictures/panel_light.png)

</div>

| Order | Part | What it holds |
|---|---|---|
| 1 | [Header](header_and_folds.md) | The role the device plays, its state, and its name |
| 2 | [Notices](notices.md) | What needs your attention, each with the action that solves it |
| 3 | Live part | The [levels and readings](rows_and_readings.md) that change by themselves |
| 4 | Inputs or pins | A [table](tables.md) of channels, and the [switches](hardware_switch.md) that act on the hardware |
| 5 | [Settings](settings.md) | What you can set, and who set it |
| 6 | Details | Versions and identifiers, closed until somebody opens them |

Every section below the header is a [fold](header_and_folds.md). A closed fold still shows a summary, so a panel with
every fold closed remains a useful overview.

## Rules for the whole panel

- The order stays the same in every state. A section with nothing to show says so with a [state](states.md).
- The panel stays when the device is unplugged. It says what is missing and shows the last values faded.
- A panel never changes the device by itself. The parts report what a person asked for, and the app sends the request.

The first rule comes from [Lists, numbers and layout](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#6-lists-numbers-and-layout) in the UX guide.
