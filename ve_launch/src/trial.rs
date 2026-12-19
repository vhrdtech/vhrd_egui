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
//! still fails its trial.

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
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NeverGood(starts) => write!(f, "{starts} starts without a good one"),
            Self::SelfCheck(why) => write!(f, "its self-check failed: {why}"),
        }
    }
}

/// The step before every start: picks the release to run and counts the trial's starts, going back to the good
/// release once the trial has had `trial_starts_max` starts. A release on trial with no good release to go back
/// to keeps running.
///
/// # Errors
///
/// Nothing is installed, or the state could not be read or written.
pub fn start(install: &Install, trial_starts_max: u32) -> Result<Start, StateError> {
    install.update(|state| {
        let current = state.current.clone().ok_or(StateError::NotInstalled)?;
        let mut fell_back = None;
        if state.trial.is_some() && state.trial_starts >= trial_starts_max {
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

/// Makes the good release current again and records the failure; `None` and no change when there is no good
/// release with its program in place.
fn fall_back(install: &Install, state: &mut State, failure: &Failure) -> Option<Fallback> {
    let from = state.trial.clone()?;
    let to = state
        .good
        .clone()
        .filter(|good| install.program(good).is_file())?;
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
