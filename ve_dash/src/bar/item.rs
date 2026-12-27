//! The items an app puts on the bar.

use ve_theme::Tone;

/// An item the app puts on the bar. The messages and the jobs are the bar's own items.
#[derive(Clone, Debug)]
#[must_use = "pass to BottomBar::left or ::right"]
pub struct Item {
    pub(super) id: String,
    pub(super) kind: ItemKind,
    pub(super) tooltip: String,
    /// Why the item cannot be used now (a button or a choice); `None` when it can.
    pub(super) disabled: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) enum ItemKind {
    Link {
        tone: Tone,
        text: String,
    },
    Recording {
        elapsed: String,
        size: String,
        paused: bool,
    },
    Text(String),
    Readout {
        label: String,
        value: String,
        chars: usize,
        tone: Option<Tone>,
    },
    Button {
        label: String,
        on: Option<bool>,
    },
    Popover(String),
    Choice {
        label: String,
        options: Vec<String>,
        selected: usize,
    },
    Slot {
        name: String,
        width: f32,
        /// The content takes the whole cell, up to its dividers.
        flush: bool,
        /// It never folds, and narrows down to this many points.
        least: Option<f32>,
    },
}

impl Item {
    /// A connection: a light in `tone` and words ("dev0 · USB · 12 Mbit/s").
    pub fn link(tone: Tone, text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            id: "link".into(),
            tooltip: text.clone(),
            disabled: None,
            kind: ItemKind::Link { tone, text },
        }
    }

    /// Recording: a green light, the elapsed time and the size. The size is the first thing of the item
    /// the collapse ladder drops. Belongs on the left.
    pub fn recording(elapsed: impl Into<String>, size: impl Into<String>) -> Self {
        let (elapsed, size) = (elapsed.into(), size.into());
        Self {
            id: "recording".into(),
            tooltip: format!("Recording {elapsed} {size}"),
            disabled: None,
            kind: ItemKind::Recording {
                elapsed,
                size,
                paused: false,
            },
        }
    }

    /// Recording paused: two bars and "Paused".
    pub fn paused(mut self) -> Self {
        if let ItemKind::Recording { paused, .. } = &mut self.kind {
            *paused = true;
            self.tooltip = "Recording paused".into();
        }
        self
    }

    /// Plain text.
    pub fn text(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            id: "text".into(),
            tooltip: text.clone(),
            disabled: None,
            kind: ItemKind::Text(text),
        }
    }

    /// A readout, which belongs on the right: the setting's `id`, a muted `label` (may be empty), the `value`
    /// and the value's width in characters. The cell is that wide whatever the value is, so it never moves its
    /// neighbours; a longer value widens it until the font or the scale changes.
    pub fn readout(
        id: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
        chars: usize,
    ) -> Self {
        let (label, value) = (label.into(), value.into());
        Self {
            id: id.into(),
            tooltip: format!("{label} {value}").trim().to_owned(),
            disabled: None,
            kind: ItemKind::Readout {
                label,
                value,
                chars,
                tone: None,
            },
        }
    }

    /// A button: its words; a click (or Enter) reports the item's id in `BarOutput::clicked`. Give it an
    /// [`Item::id`] and a [`Item::hover`] that says what a click does.
    pub fn button(id: impl Into<String>, label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            id: id.into(),
            tooltip: label.clone(),
            disabled: None,
            kind: ItemKind::Button { label, on: None },
        }
    }

    /// A button that is on or off (follow, mute): on, a short `primary` line sits under it and accessibility
    /// reads it as selected. A click reports the id in `BarOutput::clicked`; the app flips its state.
    pub fn toggle(id: impl Into<String>, label: impl Into<String>, on: bool) -> Self {
        let label = label.into();
        Self {
            id: id.into(),
            tooltip: label.clone(),
            disabled: None,
            kind: ItemKind::Button {
                label,
                on: Some(on),
            },
        }
    }

    /// An item whose click opens a popover of the app's own content ("3 units running"): its words on the bar,
    /// the content drawn by the closure given to [`super::BottomBar::content`] under the same id. Folded, the
    /// content shows in the fold's list under the item's words.
    pub fn popover(id: impl Into<String>, label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            id: id.into(),
            tooltip: format!("{label}: click for more"),
            disabled: None,
            kind: ItemKind::Popover(label),
        }
    }

    /// A choice of one value from `options` ("Speed" of 10 % to 100 %): the muted `label`, the selected value
    /// and a chevron. A click opens a popover listing every option; the one picked is reported in
    /// `BarOutput::chosen` with its index. The cell is as wide as the widest option, so a change never moves the
    /// neighbours. `selected` past the end selects the last option.
    pub fn choice(
        id: impl Into<String>,
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        selected: usize,
    ) -> Self {
        let label = label.into();
        let options: Vec<String> = options.into_iter().map(Into::into).collect();
        let selected = selected.min(options.len().saturating_sub(1));
        let value = options.get(selected).cloned().unwrap_or_default();
        Self {
            id: id.into(),
            tooltip: format!("{label} {value}: click to choose another")
                .trim()
                .to_owned(),
            disabled: None,
            kind: ItemKind::Choice {
                label,
                options,
                selected,
            },
        }
    }

    /// A cell `width` points wide that the app draws itself (CHR-44): the closure given to
    /// [`super::BottomBar::content`] under the same id draws into it each frame, with the app's own widgets, tooltips
    /// and clicks. `name` is what accessibility and the fold call it; folded, the fold's list shows `name` and the
    /// closure draws under it. On either side.
    pub fn slot(id: impl Into<String>, name: impl Into<String>, width: f32) -> Self {
        let name = name.into();
        Self {
            id: id.into(),
            tooltip: String::new(),
            disabled: None,
            kind: ItemKind::Slot {
                name,
                width,
                flush: false,
                least: None,
            },
        }
    }

    /// The slot's content takes the whole cell, `width` points between the dividers and as high as the bar, without
    /// the room other items keep at their sides: for buttons that are one piece with the bar
    /// ([`Segments::in_bar`](ve_theme::segments::Segments::in_bar)). Ignored on other items.
    pub fn flush(mut self) -> Self {
        if let ItemKind::Slot { flush, .. } = &mut self.kind {
            *flush = true;
        }
        self
    }

    /// The slot never folds away: on a narrow bar everything else folds first, then the slot narrows down to `least`
    /// points, and what its closure cannot do without fits there. For what must stay in reach, as the button that stops a
    /// recording. Ignored on other items.
    pub fn pinned(mut self, least: f32) -> Self {
        if let ItemKind::Slot { least: at, .. } = &mut self.kind {
            *at = Some(least);
        }
        self
    }

    /// The button, toggle, choice or popover item cannot be used now, and `reason` says why and what would enable it ("Open a
    /// recording first"). It stays on the bar, muted, reachable by Tab; its tooltip gives the reason, and a click
    /// reports nothing. Ignored on other items.
    pub fn disabled_because(mut self, reason: impl Into<String>) -> Self {
        if matches!(
            self.kind,
            ItemKind::Button { .. } | ItemKind::Choice { .. } | ItemKind::Popover(_)
        ) {
            self.disabled = Some(reason.into());
        }
        self
    }

    /// The value in a tone: [`Tone::Warn`] for a frame time above its budget.
    pub fn tone(mut self, tone: Tone) -> Self {
        if let ItemKind::Readout { tone: t, .. } = &mut self.kind {
            *t = Some(tone);
        }
        self
    }

    /// The id the item answers to in `BarOutput::clicked` and, for a readout, in `BarSettings`.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    /// The tooltip: what it is, its unit, what a click does.
    pub fn hover(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = tooltip.into();
        self
    }

    pub(super) fn is_readout(&self) -> bool {
        matches!(self.kind, ItemKind::Readout { .. })
    }

    /// The readout's label, or its id when it has none.
    pub(super) fn name(&self) -> String {
        match &self.kind {
            ItemKind::Readout { label, .. } if !label.is_empty() => label.clone(),
            _ => self.id.clone(),
        }
    }
}
