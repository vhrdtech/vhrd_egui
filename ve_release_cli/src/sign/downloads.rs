//! The downloads of a draft, side by side, each with a bar.

use std::fs;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use vc_steps::{Bars, Step};

use super::SignError;
use super::forge::{Asset, Forge, ForgeError};
use super::kept::{Found, Kept, Partial};

/// The most downloads at the same time. One stream over a slow link gets only a part of it.
const DOWNLOADS_MAX: usize = 4;

/// An asset with its place in the release: `NAME (2 of 10, 72.8 MB)`.
struct Listed<'a> {
    asset: &'a Asset,
    place: String,
}

impl Listed<'_> {
    fn size(&self) -> vc_steps::Bytes {
        vc_steps::Bytes(self.asset.size.0)
    }

    /// With the size, for a line without a bar.
    fn whole(&self) -> String {
        format!("{} ({}, {})", self.asset.name, self.place, self.size())
    }
}

/// Fills `kept` with `assets` of `tag`: those of an earlier run stay when they are still what the release lists, the
/// others are downloaded, [`DOWNLOADS_MAX`] at once. The first that fails ends the others and is the error.
pub(crate) fn download(
    forge: &dyn Forge,
    tag: &str,
    assets: &[&Asset],
    kept: &Kept,
) -> Result<(), SignError> {
    let mut missing = Vec::new();
    for (n, asset) in (1..).zip(assets) {
        let place = format!("{n} of {}", assets.len());
        let listed = Listed { asset, place };
        if !take(&listed, kept)? {
            missing.push(listed);
        }
    }
    let downloads = Downloads {
        forge,
        tag,
        partial: kept.partial()?,
        bars: Bars::new(),
        missing,
        next: AtomicUsize::new(0),
        failed: OnceLock::new(),
    };
    thread::scope(|scope| {
        for _ in 0..downloads.missing.len().min(DOWNLOADS_MAX) {
            scope.spawn(|| downloads.work());
        }
    });
    match downloads.failed.into_inner() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Whether the kept file of `listed` is there and good.
fn take(listed: &Listed<'_>, kept: &Kept) -> Result<bool, SignError> {
    if !kept.has(listed.asset) {
        return Ok(false);
    }
    let name = &listed.asset.name;
    let step = Step::start(format!("Checking the kept {name}"));
    match kept.look(listed.asset)? {
        Found::Good => {
            step.done(&format!("Kept from an earlier run: {}", listed.whole()));
            Ok(true)
        }
        Found::Refused(why) => {
            step.failed(&format!("The kept {name} {why}; downloading it again"));
            Ok(false)
        }
    }
}

/// Downloads that run side by side.
struct Downloads<'a> {
    forge: &'a dyn Forge,
    tag: &'a str,
    partial: Partial<'a>,
    bars: Bars,
    missing: Vec<Listed<'a>>,
    /// The next of `missing` to start.
    next: AtomicUsize,
    /// Why the first one failed; the others stop once it is set.
    failed: OnceLock<SignError>,
}

impl Downloads<'_> {
    /// Takes one download after the other until none is left or one failed.
    fn work(&self) {
        while self.failed.get().is_none() {
            let next = self.next.fetch_add(1, Ordering::Relaxed);
            let Some(listed) = self.missing.get(next) else {
                return;
            };
            if let Err(e) = self.one(listed) {
                // a second failure says no more than the first
                self.failed.set(e).ok();
            }
        }
    }

    fn one(&self, listed: &Listed<'_>) -> Result<(), SignError> {
        let Listed { asset, place } = listed;
        let doing = format!("Downloading {} ({place})", asset.name);
        let mut bar = self.bars.start(&doing, Some(listed.size()));
        let path = self.partial.dir().join(&asset.name);
        let got = self
            .forge
            .download(self.tag, &asset.name, self.partial.dir(), &mut || {
                bar.at(on_disk(&path));
                match self.failed.get() {
                    Some(_) => ControlFlow::Break(()),
                    None => ControlFlow::Continue(()),
                }
            })
            .map_err(SignError::Forge)
            .and_then(|()| self.partial.keep(asset));
        match &got {
            Ok(()) => bar.done(&format!("Downloaded {}", listed.whole())),
            Err(SignError::Forge(ForgeError::Stopped)) => {
                bar.failed(&format!("{doing}: stopped, another one failed"));
            }
            Err(_) => bar.failed(&format!("{doing}: failed")),
        }
        got
    }
}

/// How much of the file is there: the forge writes it as it comes.
fn on_disk(path: &Path) -> vc_steps::Bytes {
    vc_steps::Bytes(fs::metadata(path).map_or(0, |found| found.len()))
}
