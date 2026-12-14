//! A draft of a value, edited apart from the value in force, with bounded undo.

use std::collections::VecDeque;

/// The most earlier draft states a [`Draft`] keeps for undo by default; an older one goes when a new one comes.
pub const DRAFT_UNDO_MAX: usize = 32;

/// A draft the person edits apart from the value in force, with undo back through its earlier states.
///
/// For any editor that applies its edits only when asked (a policy, a settings form): it keeps the value in force,
/// the draft, and up to [`DRAFT_UNDO_MAX`] earlier states of the draft (see [`Draft::with_undo_max`]).
///
/// - [`Draft::follow`] takes a new value in force, read back after a save or changed elsewhere; the draft follows it
///   while it has no edits.
/// - [`Draft::edited`] says whether the draft differs from the value in force: what a title's "(edited, not saved)"
///   and an enabled Save go by.
/// - [`Draft::edit`] changes the draft; a call that changed it keeps the state before as one undo step.
/// - [`Draft::undo`] takes back the last step.
///
/// Pure logic, no egui: the caller draws the editor and its buttons and applies [`Draft::draft`] its own way.
///
/// ```
/// use ve_basics::Draft;
///
/// let mut rules = Draft::new(vec!["read: allow"]);
/// rules.edit(|d| d.push("write: ask"));
/// assert!(rules.edited());
/// assert!(rules.undo());
/// assert!(!rules.edited());
///
/// // after a save, the value in force comes back: the draft equals it again
/// rules.edit(|d| d.push("write: ask"));
/// rules.follow(vec!["read: allow", "write: ask"]);
/// assert!(!rules.edited());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft<T> {
    in_force: T,
    draft: T,
    undo: VecDeque<T>,
    undo_max: usize,
}

impl<T: Default> Default for Draft<T> {
    fn default() -> Self {
        Self {
            in_force: T::default(),
            draft: T::default(),
            undo: VecDeque::new(),
            undo_max: DRAFT_UNDO_MAX,
        }
    }
}

impl<T: Clone + PartialEq> Draft<T> {
    /// A draft of `in_force`, unedited, with nothing to undo.
    pub fn new(in_force: T) -> Self {
        Self {
            draft: in_force.clone(),
            in_force,
            undo: VecDeque::new(),
            undo_max: DRAFT_UNDO_MAX,
        }
    }

    /// Keeps at most `undo_max` undo steps instead of [`DRAFT_UNDO_MAX`]; 0 keeps none.
    #[must_use]
    pub fn with_undo_max(mut self, undo_max: usize) -> Self {
        self.undo_max = undo_max;
        self.trim_undo();
        self
    }

    /// Takes `in_force` as the value in force; an unedited draft follows it, an edited one stays as it is.
    ///
    /// The undo steps stay: an undo after a save goes back past it, and the draft is then edited again.
    pub fn follow(&mut self, in_force: T) {
        if self.draft == self.in_force {
            self.draft.clone_from(&in_force);
        }
        self.in_force = in_force;
    }

    /// Whether the draft differs from the value in force.
    pub fn edited(&self) -> bool {
        self.draft != self.in_force
    }

    /// The value in force, as last given to [`Self::new`] or [`Self::follow`].
    pub fn in_force(&self) -> &T {
        &self.in_force
    }

    /// The draft, to show and to apply.
    pub fn draft(&self) -> &T {
        &self.draft
    }

    /// Changes the draft in `change`; when it changed, the state before becomes the newest undo step and the oldest
    /// goes past the limit. Returns what `change` returns.
    ///
    /// One call is one step: wrap a frame's editing UI in one call, or each button's change in its own.
    pub fn edit<R>(&mut self, change: impl FnOnce(&mut T) -> R) -> R {
        let before = self.draft.clone();
        let out = change(&mut self.draft);
        if self.draft != before && self.undo_max > 0 {
            self.undo.push_back(before);
            self.trim_undo();
        }
        out
    }

    /// Whether there is a step to undo.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// How many steps [`Self::undo`] can take back, at most the undo limit.
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// Takes back the last step of [`Self::edit`]: the draft is the state before it. `false` when there was none.
    pub fn undo(&mut self) -> bool {
        match self.undo.pop_back() {
            Some(earlier) => {
                self.draft = earlier;
                true
            }
            None => false,
        }
    }

    fn trim_undo(&mut self) {
        while self.undo.len() > self.undo_max {
            self.undo.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DRAFT_UNDO_MAX, Draft};

    #[test]
    fn a_new_draft_is_the_value_in_force_unedited() {
        let d = Draft::new(vec![1, 2]);
        assert_eq!(d.draft(), &vec![1, 2]);
        assert_eq!(d.in_force(), &vec![1, 2]);
        assert!(!d.edited());
        assert!(!d.can_undo());
        assert_eq!(d.undo_len(), 0);
    }

    #[test]
    fn default_is_the_default_value_unedited() {
        let d: Draft<Vec<u8>> = Draft::default();
        assert!(d.draft().is_empty());
        assert!(!d.edited());
        assert!(!d.can_undo());
    }

    #[test]
    fn an_edit_marks_the_draft_edited_and_keeps_one_step() {
        let mut d = Draft::new(vec![1]);
        d.edit(|v| v.push(2));
        assert!(d.edited());
        assert_eq!(d.draft(), &vec![1, 2]);
        assert_eq!(d.in_force(), &vec![1]);
        assert_eq!(d.undo_len(), 1);
    }

    #[test]
    fn an_edit_that_changes_nothing_keeps_no_step() {
        let mut d = Draft::new(vec![1]);
        d.edit(|v| {
            v.push(2);
            v.pop();
        });
        d.edit(|_| {});
        assert!(!d.edited());
        assert!(!d.can_undo());
    }

    #[test]
    fn edit_returns_what_the_change_returns() {
        let mut d = Draft::new(vec![1, 2, 3]);
        assert_eq!(d.edit(Vec::pop), Some(3));
        assert_eq!(d.edit(|v| v.len()), 2);
        assert_eq!(d.undo_len(), 1);
    }

    #[test]
    fn undo_goes_back_step_by_step_to_the_value_in_force() {
        let mut d = Draft::new(vec![0]);
        for n in 1..=3 {
            d.edit(|v| v.push(n));
        }
        assert!(d.undo());
        assert_eq!(d.draft(), &vec![0, 1, 2]);
        assert!(d.undo());
        assert!(d.undo());
        assert_eq!(d.draft(), &vec![0]);
        assert!(!d.edited());
        assert!(!d.undo(), "nothing left to undo");
        assert_eq!(d.draft(), &vec![0]);
    }

    #[test]
    fn an_edit_back_to_the_value_in_force_is_unedited_but_undoable() {
        let mut d = Draft::new(5);
        d.edit(|v| *v = 6);
        d.edit(|v| *v = 5);
        assert!(!d.edited());
        assert_eq!(d.undo_len(), 2);
        assert!(d.undo());
        assert_eq!(*d.draft(), 6);
        assert!(d.edited());
    }

    #[test]
    fn undo_keeps_at_most_the_limit_and_drops_the_oldest() {
        let mut d = Draft::new(0_usize);
        for n in 1..=DRAFT_UNDO_MAX + 5 {
            d.edit(|v| *v = n);
        }
        assert_eq!(d.undo_len(), DRAFT_UNDO_MAX);
        while d.undo() {}
        assert_eq!(*d.draft(), 5, "the 5 oldest states went past the limit");
        assert!(d.edited());
    }

    #[test]
    fn with_undo_max_sets_the_limit_and_zero_keeps_none() {
        let mut d = Draft::new(0).with_undo_max(2);
        for n in 1..=4 {
            d.edit(|v| *v = n);
        }
        assert_eq!(d.undo_len(), 2);
        while d.undo() {}
        assert_eq!(*d.draft(), 2);

        let mut none = Draft::new(0).with_undo_max(0);
        none.edit(|v| *v = 1);
        assert!(none.edited());
        assert!(!none.can_undo());
        assert!(!none.undo());
    }

    #[test]
    fn with_undo_max_drops_the_oldest_steps_already_kept() {
        let mut d = Draft::new(0);
        for n in 1..=4 {
            d.edit(|v| *v = n);
        }
        let mut d = d.with_undo_max(1);
        assert_eq!(d.undo_len(), 1);
        assert!(d.undo());
        assert_eq!(*d.draft(), 3);
    }

    #[test]
    fn an_unedited_draft_follows_the_value_in_force() {
        let mut d = Draft::new(1);
        d.follow(2);
        assert_eq!(*d.draft(), 2);
        assert_eq!(*d.in_force(), 2);
        assert!(!d.edited());
        assert!(!d.can_undo(), "following is not an edit");
    }

    #[test]
    fn an_edited_draft_stays_when_the_value_in_force_changes() {
        let mut d = Draft::new(1);
        d.edit(|v| *v = 10);
        d.follow(2);
        assert_eq!(*d.draft(), 10);
        assert_eq!(*d.in_force(), 2);
        assert!(d.edited());
    }

    #[test]
    fn a_saved_draft_is_unedited_once_the_value_comes_back() {
        let mut d = Draft::new(1);
        d.edit(|v| *v = 10);
        d.follow(10);
        assert!(!d.edited());
        d.follow(11);
        assert_eq!(*d.draft(), 11, "unedited again, so it follows");
    }

    #[test]
    fn undo_after_a_save_goes_back_past_it() {
        let mut d = Draft::new(1);
        d.edit(|v| *v = 10);
        d.follow(10);
        assert!(d.undo());
        assert_eq!(*d.draft(), 1);
        assert_eq!(*d.in_force(), 10);
        assert!(d.edited());
    }

    #[test]
    fn a_draft_edited_back_to_the_old_value_follows_the_next_one() {
        let mut d = Draft::new(1);
        d.edit(|v| *v = 10);
        d.undo();
        d.follow(2);
        assert_eq!(*d.draft(), 2);
    }
}
