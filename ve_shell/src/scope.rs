//! Keeping a shell's egui ids apart from another shell's in the same context (CHR-39,
//! [`crate::ShellOptions::scope`]): a second shell in an OS window of its own.

use std::hash::{Hash, Hasher};

use egui::Id;

/// The id salt of a part of the chrome: its base name, and the shell's scope when it has one. An unscoped salt
/// hashes exactly as its base `&str` does, so an unscoped shell keeps the ids it always had.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Salt<'a> {
    base: &'a str,
    scope: Option<&'a str>,
}

impl<'a> Salt<'a> {
    pub(crate) fn new(base: &'a str, scope: Option<&'a str>) -> Self {
        Self { base, scope }
    }

    /// The egui id of the salt itself, as `Id::unique(base)` for an unscoped one.
    pub(crate) fn id(self) -> Id {
        Id::unique(self)
    }
}

impl Hash for Salt<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.base.hash(state);
        if let Some(scope) = self.scope {
            ("ve_shell::scope", scope).hash(state);
        }
    }
}

/// `base` kept apart for the shell scoped `scope`; `base` itself without a scope.
pub fn scoped_id(base: Id, scope: Option<&str>) -> Id {
    match scope {
        None => base,
        Some(scope) => base.with(("ve_shell::scope", scope)),
    }
}

/// The storage key of a shell's saved state: `base`, with the scope after a dot when it has one.
pub fn scoped_key(base: &str, scope: Option<&str>) -> String {
    match scope {
        None => base.to_owned(),
        Some(scope) => format!("{base}.{scope}"),
    }
}

/// Swaps the temporary value of type `T` at `id` in `ctx`'s memory for `value`; returns the one it held.
pub(crate) fn swap_temp<T: Clone + Send + Sync + 'static>(
    ctx: &egui::Context,
    id: Id,
    value: T,
) -> Option<T> {
    ctx.data_mut(|d| {
        let before = d.get_temp::<T>(id);
        d.insert_temp(id, value);
        before
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unscoped_salt_is_its_base() {
        assert_eq!(
            Salt::new("ve_shell_top_bar", None).id(),
            Id::unique("ve_shell_top_bar")
        );
        assert_eq!(
            Id::unique((
                "ve_theme::SidePanel",
                Salt::new("ve_shell_side_panel", None)
            )),
            Id::unique(("ve_theme::SidePanel", "ve_shell_side_panel")),
        );
        assert_eq!(scoped_id(Id::unique("x"), None), Id::unique("x"));
        assert_eq!(scoped_key("ve_shell", None), "ve_shell");
    }

    #[test]
    fn scopes_keep_salts_apart() {
        let a = Salt::new("ve_shell_top_bar", Some("a")).id();
        let b = Salt::new("ve_shell_top_bar", Some("b")).id();
        assert_ne!(a, b, "two scopes");
        assert_ne!(a, Id::unique("ve_shell_top_bar"), "a scope and none");
        assert_ne!(scoped_id(Id::unique("x"), Some("a")), Id::unique("x"));
        assert_eq!(scoped_key("ve_shell", Some("p1")), "ve_shell.p1");
    }
}
