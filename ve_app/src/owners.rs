//! The owners of the open tiles and each one's turn for its band colour (CHR-64).

use egui::Color32;
use ve_theme::Palette;
use ve_widget::{Owner, Widget};

use crate::views::Views;

/// The owners with tiles open, by turn. An owner keeps its turn, and so its colour, while it has tiles open; a
/// turn it leaves goes to the next new owner.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Owners {
    turns: Vec<Option<String>>,
    /// More than one owner has tiles open: the bands show.
    shown: bool,
}

impl Owners {
    /// The owners of this frame's tiles, in the order the tiles come.
    pub(crate) fn update(&mut self, seen: &[Owner]) {
        let mut keys: Vec<&str> = Vec::new();
        for owner in seen {
            if !keys.contains(&owner.key.as_str()) {
                keys.push(&owner.key);
            }
        }
        for turn in &mut self.turns {
            if turn.as_deref().is_some_and(|k| !keys.contains(&k)) {
                *turn = None;
            }
        }
        for key in &keys {
            if self.turn(key).is_some() {
                continue;
            }
            match self.turns.iter_mut().find(|t| t.is_none()) {
                Some(free) => *free = Some((*key).to_owned()),
                None => self.turns.push(Some((*key).to_owned())),
            }
        }
        while self.turns.last().is_some_and(Option::is_none) {
            self.turns.pop();
        }
        self.shown = keys.len() > 1;
    }

    fn turn(&self, key: &str) -> Option<usize> {
        self.turns.iter().position(|t| t.as_deref() == Some(key))
    }

    /// The band colour of `owner`: its own colour, else the palette's by its turn; `None` while the bands don't
    /// show or the owner has no tiles open.
    pub(crate) fn band(&self, owner: &Owner, palette: &Palette) -> Option<Color32> {
        if !self.shown {
            return None;
        }
        let turn = self.turn(&owner.key)?;
        Some(owner.color.unwrap_or_else(|| palette.owner(turn)))
    }
}

/// The owner of `widget`; for an app view, the one the app's [`Views`] names.
pub(crate) fn owner_of(widget: &dyn Widget, views: &dyn Views) -> Option<Owner> {
    match widget.app_view() {
        Some(key) => views.owner(key),
        None => widget.owner(),
    }
}

/// The band's tooltip for `owner`.
pub(crate) fn why(owner: &Owner) -> String {
    format!("Belongs to {}", owner.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ve_theme::Tokens;

    fn owners(keys: &[&str]) -> Vec<Owner> {
        keys.iter().map(|k| Owner::new(*k, *k)).collect()
    }

    #[test]
    fn one_owner_has_no_band() {
        let palette = Tokens::dark().colors;
        let mut o = Owners::default();
        o.update(&owners(&["a", "a"]));
        assert_eq!(o.band(&Owner::new("a", "a"), &palette), None);
        o.update(&[]);
        assert_eq!(o.band(&Owner::new("a", "a"), &palette), None);
    }

    #[test]
    fn two_owners_take_the_palette_by_turn() {
        let palette = Tokens::dark().colors;
        let mut o = Owners::default();
        o.update(&owners(&["a", "b", "a"]));
        assert_eq!(
            o.band(&Owner::new("a", "A"), &palette),
            Some(palette.owner(0))
        );
        assert_eq!(
            o.band(&Owner::new("b", "B"), &palette),
            Some(palette.owner(1))
        );
        assert_ne!(palette.owner(0), palette.owner(1));
        assert_eq!(
            o.band(&Owner::new("c", "C"), &palette),
            None,
            "no tiles open"
        );
    }

    #[test]
    fn an_owner_keeps_its_colour_while_others_come_and_go() {
        let palette = Tokens::dark().colors;
        let mut o = Owners::default();
        o.update(&owners(&["a", "b", "c"]));
        o.update(&owners(&["c", "b"]));
        assert_eq!(
            o.band(&Owner::new("b", "b"), &palette),
            Some(palette.owner(1))
        );
        assert_eq!(
            o.band(&Owner::new("c", "c"), &palette),
            Some(palette.owner(2))
        );
        o.update(&owners(&["c", "b", "d"]));
        assert_eq!(
            o.band(&Owner::new("d", "d"), &palette),
            Some(palette.owner(0)),
            "a's free turn"
        );
    }

    #[test]
    fn the_app_colour_wins() {
        let palette = Tokens::dark().colors;
        let mut o = Owners::default();
        o.update(&owners(&["a", "b"]));
        let mine = Owner::new("b", "b").color(Color32::from_rgb(1, 2, 3));
        assert_eq!(o.band(&mine, &palette), Some(Color32::from_rgb(1, 2, 3)));
    }
}
