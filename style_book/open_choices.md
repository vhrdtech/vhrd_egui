---
level: basic
---

# Open choices

Nobody has decided the looks on this page. The parts use the first variant of each choice until then, or the look they
have today. Pick by name, for example "Waiting 2".

Each choice says how far it reaches. A choice for the panel parts changes only the crate `ve_device`. A choice for the
theme changes every app.

## The colour of a switch that is on

<div class="shots" markdown>

![Switches in brand red, teal, green, and grey, dark](pictures/variant_on_dark.png) ![Switches in brand red, teal, green, and grey, light](pictures/variant_on_light.png)

</div>

A switch that is on is red today, and the UX guide keeps red for trouble. On a switch for power, that can mislead.

| Variant | Look | Weak point |
|---|---|---|
| On 1 | Brand red, as today | Close to the red of a fault |
| On 2 | Teal, the colour of something to notice | Also the colour of the first series in a chart |
| On 3 | Green | Says "works", although on is not always good |
| On 4 | Grey | Little difference from off at a glance |

This choice reaches the whole theme, because all switches are one part. It can be limited to the hardware switch, which
would then differ from the other switches of the same app.

## A switch that waits for the device

<div class="shots" markdown>

![Three looks of a switch that waits, dark](pictures/variant_waiting_dark.png) ![Three looks of a switch that waits, light](pictures/variant_waiting_light.png)

</div>

| Variant | Look | Reach |
|---|---|---|
| Waiting 1 | The turning ring of the theme, which is red, and words | Panel parts |
| Waiting 2 | The blue light that the timeline uses for work under way, and words | Panel parts |
| Waiting 3 | Off and On as two segments, the asked one with its word in red | Panel parts; the switch becomes segments in every state |

## A request the device refused

<div class="shots" markdown>

![Three looks of a refused request, dark](pictures/variant_refused_dark.png) ![Three looks of a refused request, light](pictures/variant_refused_light.png)

</div>

| Variant | Look | Reach |
|---|---|---|
| Refused 1 | The reason in red below the switch | Panel parts |
| Refused 2 | A badge, with the reason on hover | Panel parts; a touch screen cannot show the reason |
| Refused 3 | A notice with a button that asks again | Panel parts; it takes the most room |

## A state nobody knows

<div class="shots" markdown>

![Three looks of an unknown state, dark](pictures/variant_unknown_dark.png) ![Three looks of an unknown state, light](pictures/variant_unknown_light.png)

</div>

| Variant | Look | Reach |
|---|---|---|
| Unknown 1 | The word "unknown" and a button for each position | Panel parts |
| Unknown 2 | The same with a grey light | Panel parts |
| Unknown 3 | Two segments, none picked | Panel parts; goes with Waiting 3 |

## Who set a value

<div class="shots" markdown>

![Three looks of who set a value, dark](pictures/variant_set_by_dark.png) ![Three looks of who set a value, light](pictures/variant_set_by_light.png)

</div>

| Variant | Look | Reach |
|---|---|---|
| Set by 1 | Words beside the value, also for a default | Panel parts |
| Set by 2 | A small line below, only for a changed value | Panel parts |
| Set by 3 | A badge, only for a changed value | Panel parts |

The settings of the apps themselves show this only on hover. If both should look the same, the choice also reaches the
crate `ve_settings` and with it every app.

## Something the device does not offer

<div class="shots" markdown>

![Three looks of something unsupported, dark](pictures/variant_unsupported_dark.png) ![Three looks of something unsupported, light](pictures/variant_unsupported_light.png)

</div>

| Variant | Look | Reach |
|---|---|---|
| Unsupported 1 | The row stays and says so in words | Panel parts |
| Unsupported 2 | The row stays with a hatched button, the reason on hover | Panel parts |
| Unsupported 3 | One line at the end names everything that is missing, as in the lane menu | Panel parts |

## Where accepted designs disagree

| Topic | One design | Another design | Reach |
|---|---|---|---|
| The badge "recording" | The audio panel uses the tone of a fault for recording, no card, and stopped alike | The UX guide keeps that tone for trouble | Panels |
| "Live" and "computing" | The timeline's light is green and blue | The marks in menus are both brand red | Theme |
| What is picked, and the turning ring | Both are brand red | The UX guide keeps red for trouble | Theme |
| Something that is off | Buttons are hatched | Switches, fields, and menu rows are only greyed | Theme |
| Sections | `Fold` is flat with its summary after the title | `SubPane` is a box with its summary at the right | Theme |
| Names beside values | `row` uses body text and a fixed width | `Facts` uses small text and learns its width | Theme |
| Notices | `Notice` has square corners, a tag, advice, and a button | The theme's own notice is one line with round corners | Theme |

One part is missing. The accepted rules for numbers, such as the thin space between thousands, need a number field in
the crate `exact_units` that does not exist yet. Until then, the caller of a reading writes the digits.
