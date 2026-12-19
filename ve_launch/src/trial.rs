//! A new release's trial: it runs on probation until it marks itself good, and a release that fails it gives way
//! to the last good one by itself (CHR-48).
//!
//! 1. ve_release's `Layout::switch` puts the new release on trial.
//! 2. Every start goes through [`start`]: it counts the trial's starts, and once `trial_starts_max` starts went by
//!    without the release marking itself good, it goes back to the good release and records why.
//! 3. The app calls [`mark_good`] once its window has drawn and its self-check passed, or [`fail`] when the
//!    self-check failed, which goes back at once.
//! 4. The app shows [`take_fallback`]'s notice once.
//!
//! The launcher does step 2 on every start, before the program runs, so a release that crashes before it can draw
//! still fails its trial. A current release whose program is gone gives way to the good one the same way.

use std::fmt;
use std::path::PathBuf;

use crate::install::{Install, StateError};
use crate::state::{Fallback, ReleaseId, State};

/// Starts a release on trial gets to mark itself good, by default.
pub const TRIAL_STARTS_MAX_DEFAULT: u32 = 2;

/// What a start runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// The release to run.
    pub release: ReleaseId,
    /// Its program.
    pub program: PathBuf,
    /// Whether it runs on trial.
    pub on_trial: bool,
    /// The fall back this start made, if it made one.
    pub fell_back: Option<Fallback>,
}

/// Why a release failed its trial.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// It started this many times without marking itself good.
    NeverGood(u32),
    /// Its self-check failed, in these words.
    SelfCheck(String),
    /// Its program is gone.
    Missing,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NeverGood(starts) => write!(f, "{starts} starts without a good one"),
            Self::SelfCheck(why) => write!(f, "its self-check failed: {why}"),
            Self::Missing => f.write_str("its program is missing"),
        }
    }
}

/// The step before every start: picks the release to run and counts the trial's starts, going back to the good
/// release once the trial has had `trial_starts_max` starts, or at once when the current release's program is
/// gone. A release with no good release to go back to keeps running; the caller finds its program missing.
///
/// # Errors
///
/// Nothing is installed, or the state could not be read or written.
pub fn start(install: &Install, trial_starts_max: u32) -> Result<Start, StateError> {
    install.update(|state| {
        let current = state.current.clone().ok_or(StateError::NotInstalled)?;
        let mut fell_back = None;
        if !install.program(&current).is_file() {
            fell_back = fall_back(install, state, &Failure::Missing);
        } else if state.trial.is_some() && state.trial_starts >= trial_starts_max {
            fell_back = fall_back(install, state, &Failure::NeverGood(state.trial_starts));
        }
        let release = state.current.clone().unwrap_or(current);
        let on_trial = state.trial.is_some();
        if on_trial {
            state.trial_starts = state.trial_starts.saturating_add(1);
        }
        Ok(Start {
            program: install.program(&release),
            release,
            on_trial,
            fell_back,
        })
    })
}

/// Marks `running` good: it ends its trial and becomes the release a failed trial goes back to. Does nothing when
/// `running` is not the release on trial (it is good already, or a switch made another one current meanwhile).
///
/// # Errors
///
/// The state could not be read or written.
pub fn mark_good(install: &Install, running: &ReleaseId) -> Result<(), StateError> {
    install.update(|state| {
        if state.trial.as_ref() == Some(running) {
            state.good = Some(running.clone());
            state.trial = None;
            state.trial_starts = 0;
        }
        Ok(())
    })
}

/// Fails the trial of `running` because its self-check failed: the next start runs the good release. Returns the
/// fall back, or `None` when `running` is not on trial or there is no good release to go back to.
///
/// # Errors
///
/// The state could not be read or written.
pub fn fail(
    install: &Install,
    running: &ReleaseId,
    why: &str,
) -> Result<Option<Fallback>, StateError> {
    install.update(|state| {
        if state.trial.as_ref() != Some(running) {
            return Ok(None);
        }
        Ok(fall_back(
            install,
            state,
            &Failure::SelfCheck(why.to_owned()),
        ))
    })
}

/// The last fall back, cleared so it is shown once.
///
/// # Errors
///
/// The state could not be read or written.
pub fn take_fallback(install: &Install) -> Result<Option<Fallback>, StateError> {
    install.update(|state| Ok(state.fallback.take()))
}

/// Makes the good release current again and records the failure of the current one; `None` and no change when
/// there is no other good release with its program in place.
fn fall_back(install: &Install, state: &mut State, failure: &Failure) -> Option<Fallback> {
    let from = state.current.clone()?;
    let to = state
        .good
        .clone()
        .filter(|good| good != &from && install.program(good).is_file())?;
    state.current = Some(to.clone());
    state.trial = None;
    state.trial_starts = 0;
    state.failed.retain(|f| f != &from);
    state.failed.push(from.clone());
    let fallback = Fallback {
        from,
        to,
        reason: failure.to_string(),
    };
    state.fallback = Some(fallback.clone());
    Some(fallback)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn id(s: &str) -> ReleaseId {
        ReleaseId::new(s).expect("a test id")
    }

    /// An install with releases `a` (good) and `b` (current, on trial), each with its program.
    fn two_releases() -> (tempfile::TempDir, Install) {
        let dir = tempfile::tempdir().expect("a scratch root");
        let install = Install::new(dir.path(), "app");
        for r in ["a", "b"] {
            fs::create_dir_all(install.release_dir(&id(r))).expect("a release folder");
            fs::write(install.program(&id(r)), r).expect("a program");
        }
        install
            .update(|state| {
                state.current = Some(id("b"));
                state.trial = Some(id("b"));
                state.good = Some(id("a"));
                Ok::<_, StateError>(())
            })
            .expect("a state");
        (dir, install)
    }

    #[test]
    fn a_missing_program_gives_way_to_the_good_release() {
        let (_dir, install) = two_releases();
        fs::remove_file(install.program(&id("b"))).expect("removed");
        let start = start(&install, TRIAL_STARTS_MAX_DEFAULT).expect("a start");
        assert_eq!(start.release, id("a"));
        assert!(!start.on_trial, "the good release runs on no trial");
        let fell_back = start.fell_back.expect("a fall back");
        assert_eq!(fell_back.from, id("b"));
        assert_eq!(fell_back.reason, Failure::Missing.to_string());
        let state = install.state().expect("the state");
        assert_eq!(state.failed, vec![id("b")]);
        assert_eq!(state.fallback, Some(fell_back));
    }

    #[test]
    fn a_missing_good_release_is_started_as_it_is() {
        let (_dir, install) = two_releases();
        mark_good(&install, &id("b")).expect("marked");
        fs::remove_file(install.program(&id("b"))).expect("removed");
        let start = start(&install, TRIAL_STARTS_MAX_DEFAULT).expect("a start");
        assert_eq!(start.release, id("b"), "nothing to go back to");
        assert_eq!(start.fell_back, None);
        assert!(!start.program.is_file(), "the caller finds it missing");
    }
}
