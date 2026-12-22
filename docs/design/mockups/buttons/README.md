# Button group and transport mockups

One segmented control for every group of buttons in Scopewright, eventfull and vhrd_egui, and a widget of its own
for the transport in the bottom bar. Nothing here is app code.

Open [index.html](index.html) in a browser. Everything answers clicks, a hover says why a key is off, and the
switches at the top right give slow motion, reduced motion and light or dark.

| Page | Shows |
|---|---|
| In the app ([picture](in-the-app.png)) | today's bars, then a small live session with the new controls |
| The control ([picture](control.png)) | kinds of segments, three marks for the picked one, sizes, too little room |
| Every group ([picture](groups.png)) | 22 groups, today and with the control |
| Transport ([picture](transport.png), [light](transport-light.png)) | three designs, 13 states each, the animations frame by frame |

## The control

Today a picked button has five looks, depending on the place. The control has one.

- **In a bar it has no edge of its own.** Its segments are the bar's: as high as the bar, no outline, no corners, only lines between them. The underline lies on the bar's lower edge. This holds for the bottom bar, the top bar, the tab strip and every toolbar.
- On its own, in a panel or a menu, it has one outline.
- One control holds everything about one subject. A short line parts segments of the same kind, a full line parts kinds.
- Five kinds of segment: choice, toggle, action, menu (with a caret) and value (dragged or typed).
- Off is hatched and says why, as everywhere (THM-41).
- Outside a bar it has three sizes: 16 px in the ruler's head, 20 px in panels and menus, 24 px in settings.
- With too little room, segments lose their text first, then the choice becomes one menu segment.

| Mark of the picked segment | |
|---|---|
| **1 · Tint and underline** | Recommended. The lane menu mockup has it, and it reads on pictures and on text. |
| 2 · Inverted | The strongest. Several toggles that are on beside each other become one white block. |
| 3 · Plate | Closest to `Segmented` today. Its red outline looks like keyboard focus. |

Dialog answers, long lists and single switches stay as they are.

## The transport

| Design | Width | |
|---|---|---|
| A · Strip | 390 px | The segmented control with a display. The plainest. |
| **B · Ring** | 396 px | Recommended. Rewind, Play and Stop in the order of a player. The ring around Play is the place in the session. |
| C · Tape | 468 px | Two reels turn with playback and backward on rewind. The most graphic, the widest, and it moves all the time. |

The transport is part of the bottom bar: it starts at the window's corner and has no edge of its own. Today's is 174 px wide without a time.

- **Record** is grey, or red with the LED's outer glow. It opens Sources and looks pressed while Sources is open. While recording it shows the time recorded, in the same width, so no key moves. A hollow red ring means that another project records.
- **Playback is green.** In the transport, red then only means recording. The page has a switch to compare with white and red.
- **The display** shows the time and a line for the session: played in green, the loop in blue, live data as a red end.

| Animation | Time | Motion |
|---|---|---|
| Play to pause | 0.18 s | each half of the triangle becomes a bar |
| Recording starts | 0.5 s | one ripple leaves the LED |
| While recording | 1.6 s, repeats | the glow breathes, the core stays lit |
| Rewind | 0.35 s | the arrow pulls back, the ring and the line unwind |
| Stop | 0.18 s | the ring and the line go back to where play began |

All ease out as the theme's other motion does (THM-23). With reduced motion the LED glows steadily and the rest changes at once.

## Choices

| Question | Chosen |
|---|---|
| **Q254** Mark for the picked segment | 1 · Tint and underline |
| **Q255** Transport | A · Strip, without the word Record: just the button |
| **Q256** Playback | green |
| **Q257** The ruler's A B C | small pictures of the rulers |

Two more:

- A button group in a bar draws no outer edge.
- The record circle is a bit bigger than drawn here.

The pages and pictures keep the options as they were shown: "Recommended" marks the proposal, and Record still has its word and the smaller circle.

## Not drawn

- The lists behind menu segments, and Sources itself beyond a stand-in.
- Speeds: a click here takes the next one. In the app it opens the list, as today.

Today's pictures are cut from the snapshot tests of Scopewright 0.33.0, eventfull 0.127.0 and vhrd_egui 0.78.0. Groups without a snapshot are described in words.
