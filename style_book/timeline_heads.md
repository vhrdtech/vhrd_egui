---
level: basic
---

# Timeline heads

A head is the block at the left end of a lane on a timeline. It shows the kind of the lane, its name, a status light,
and the scale of the data.

The light is the part that heads share with every other panel.

<div class="shots" markdown>

![The status lights and their words, dark](pictures/lights_dark.png) ![The status lights and their words, light](pictures/lights_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/design.rs:lights"
```

| Light | It means |
|---|---|
| Green | Data arrives now |
| Blue, a pie that fills | The lane is being computed |
| Amber | The lane is stale or not saved |
| Red | It failed, or its source is missing |
| Grey, without a glow | No data yet |
| No light | Done or recorded |

- The kind, the name, the light, and the scale each keep a fixed column. A state never moves a name.
- The scale takes 46 points at the right edge.
- A head writes its state as a word, except "live", whose word is in the tooltip.
- A lane that is folded to one line is 22 points high.

Use a [`StatusLight`] for a state that changes while you watch. Do not use it for a result that is final: a word or a
[badge](colours.md) is enough. The heads themselves are drawn by eventfull, and
[its drawings](https://github.com/vhrdtech/eventfull/blob/main/docs/design/mockups/track-heads/README.md) show every kind and width.
