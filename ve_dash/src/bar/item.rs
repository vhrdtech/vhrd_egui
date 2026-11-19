//! The items an app puts on the bar.

use ve_theme::Tone;

/// An item the app puts on the bar. The messages and the jobs are the bar's own items.
#[derive(Clone, Debug)]
#[must_use = "pass to BottomBar::left or ::right"]
pub struct Item {
    pub(super) id: String,
    pub(super) kind: ItemKind,
    pub(super) tooltip: String,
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
}

impl Item {
    /// A connection: a light in `tone` and words ("dev0 · USB · 12 Mbit/s").
    pub fn link(tone: Tone, text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            id: "link".into(),
            tooltip: text.clone(),
            kind: ItemKind::Link { tone, text },
        }
    }

    /// Recording: a `primary` light, the elapsed time and the size. The size is the first thing of the item
    /// the collapse ladder drops. Belongs on the left.
    pub fn recording(elapsed: impl Into<String>, size: impl Into<String>) -> Self {
        let (elapsed, size) = (elapsed.into(), size.into());
        Self {
            id: "recording".into(),
            tooltip: format!("Recording {elapsed} {size}"),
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
            kind: ItemKind::Readout {
                label,
                value,
                chars,
                tone: None,
            },
        }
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
