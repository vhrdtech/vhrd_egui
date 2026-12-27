//! `ROOT/updates.json`: what the updater saw, kept between starts.
//!
//! - The highest manifest serial per channel, so a replayed older manifest is refused. Each channel counts its own
//!   serials, and the beta channel reads the stable manifest too, so one serial for both would refuse one of them.
//! - When the last check ended and the newest release it saw, for the update bar's menu.
//!
//! The nightly channel has such a file of its own, `ROOT/updates-nightly.json`: a release from before that channel
//! refuses an `updates.json` that names it, and would show a nightly's version there as the newest release. It counts
//! the serials per key: what a lost or leaked key signed is no measure for the key in its place.
//!
//! Changed under `ROOT/updates.lock`, written by rename, so two instances of the app never lose a serial.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ve_release::manifest::Channel;

use crate::stored::{RecordError, Stored};

/// The record file.
const RECORD: &str = "updates.json";

/// The record file of the nightly channel.
const NIGHTLY: &str = "updates-nightly.json";

/// What the updater saw.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    /// The highest serial of a manifest that passed its check, per channel.
    #[serde(default)]
    pub serials: BTreeMap<Channel, u64>,
    /// The highest serial of a nightly manifest that passed its check, by the public key that signed it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub nightly_serials: BTreeMap<String, u64>,
    /// When the last check ended, in Unix seconds.
    #[serde(default)]
    pub last_checked_unix: Option<i64>,
    /// The newest release the last check saw.
    #[serde(default)]
    pub newest_seen: Option<String>,
}

impl Stored for Record {
    const FILE: &'static str = RECORD;
}

/// The [`Record`] of the nightly channel, in its own file.
#[derive(Default, Serialize, Deserialize)]
#[serde(transparent)]
struct NightlyRecord(Record);

impl Stored for NightlyRecord {
    const FILE: &'static str = NIGHTLY;
}

impl Record {
    /// The record an app on `channel` keeps in the install at `root`.
    pub(crate) fn read_of(root: &Path, channel: Channel) -> Result<Self, RecordError> {
        match channel {
            Channel::Stable | Channel::Beta => Self::read(root),
            Channel::Nightly => NightlyRecord::read(root).map(|r| r.0),
        }
    }

    /// Changes the record an app on `channel` keeps in the install at `root`.
    pub(crate) fn update_of(
        root: &Path,
        channel: Channel,
        change: impl FnOnce(&mut Self),
    ) -> Result<Self, RecordError> {
        match channel {
            Channel::Stable | Channel::Beta => Self::update(root, change),
            Channel::Nightly => NightlyRecord::update(root, |r| change(&mut r.0)).map(|r| r.0),
        }
    }

    /// The highest serial seen on `channel`, for nightly from the key `key`.
    pub(crate) fn seen(&self, channel: Channel, key: &str) -> Option<u64> {
        match channel {
            Channel::Stable | Channel::Beta => self.serials.get(&channel).copied(),
            Channel::Nightly => self.nightly_serials.get(key).copied(),
        }
    }

    /// Records the serial of a manifest of `channel` that `key` signed and that passed its check; a lower one leaves
    /// the record as is.
    pub(crate) fn saw(&mut self, channel: Channel, key: &str, serial: u64) {
        let seen = match channel {
            Channel::Stable | Channel::Beta => self.serials.entry(channel).or_insert(serial),
            Channel::Nightly => self.nightly_serials.entry(key.to_owned()).or_insert(serial),
        };
        *seen = (*seen).max(serial);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn serials_only_rise_per_channel_and_survive_a_new_read() {
        let root = tempfile::tempdir().expect("a scratch root");
        assert_eq!(
            Record::read(root.path()).expect("none yet"),
            Record::default()
        );
        Record::update(root.path(), |r| {
            r.saw(Channel::Stable, "a key", 41);
            r.saw(Channel::Beta, "a key", 7);
        })
        .expect("written");
        Record::update(root.path(), |r| {
            r.saw(Channel::Stable, "a key", 40);
            r.saw(Channel::Beta, "a key", 8);
        })
        .expect("written");
        let r = Record::read(root.path()).expect("read");
        assert_eq!(
            r.serials.get(&Channel::Stable),
            Some(&41),
            "a lower one is no change"
        );
        assert_eq!(r.serials.get(&Channel::Beta), Some(&8));
    }

    /// Releases from before the nightly channel read `updates.json` and know two channel names.
    #[test]
    fn a_nightly_leaves_the_record_of_the_other_channels_as_it_is() {
        let root = tempfile::tempdir().expect("a scratch root");
        Record::update_of(root.path(), Channel::Beta, |r| {
            r.saw(Channel::Beta, "a key", 7)
        })
        .expect("written");
        let before = fs::read(root.path().join(RECORD)).expect("the record");
        Record::update_of(root.path(), Channel::Nightly, |r| {
            r.saw(Channel::Nightly, "a key", 202_612_270_001);
            r.newest_seen = Some("0.28.0-nightly.20261227.1".to_owned());
        })
        .expect("written");
        assert_eq!(
            fs::read(root.path().join(RECORD)).expect("the record"),
            before
        );
        let nightly = Record::read_of(root.path(), Channel::Nightly).expect("read");
        assert_eq!(nightly.serials, BTreeMap::new());
        assert_eq!(
            nightly.seen(Channel::Nightly, "a key"),
            Some(202_612_270_001)
        );
        assert_eq!(nightly.seen(Channel::Nightly, "another key"), None);
        let beta = Record::read_of(root.path(), Channel::Beta).expect("read");
        assert_eq!(beta.serials, BTreeMap::from([(Channel::Beta, 7)]));
        assert_eq!(beta.newest_seen, None);
    }

    #[test]
    fn a_malformed_or_huge_record_is_an_error_not_a_fresh_start() {
        let root = tempfile::tempdir().expect("a scratch root");
        fs::write(root.path().join(RECORD), b"{ not json").expect("a broken record");
        assert!(matches!(
            Record::read(root.path()),
            Err(RecordError::Malformed { .. })
        ));
        assert!(
            Record::update(root.path(), |r| r.saw(Channel::Stable, "a key", 1)).is_err(),
            "no write over a record that lost its serials"
        );
        fs::write(root.path().join(RECORD), vec![b' '; 20 << 10]).expect("a huge record");
        assert!(matches!(
            Record::read(root.path()),
            Err(RecordError::Malformed { .. })
        ));
    }
}
