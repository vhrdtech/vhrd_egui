//! `ROOT/updates.json`: what the updater saw, kept between starts.
//!
//! - The highest manifest serial per channel, so a replayed older manifest is refused. Each channel counts its own
//!   serials, and the beta channel reads the stable manifest too, so one serial for both would refuse one of them.
//! - When the last check ended and the newest release it saw, for the update bar's menu.
//!
//! Changed under `ROOT/updates.lock`, written by rename, so two instances of the app never lose a serial.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ve_release::manifest::Channel;

use crate::stored::Stored;

/// The record file.
const RECORD: &str = "updates.json";

/// What the updater saw.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    /// The highest serial of a manifest that passed its check, per channel.
    #[serde(default)]
    pub serials: BTreeMap<Channel, u64>,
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

impl Record {
    /// Records the serial of a manifest of `channel` that passed its check; a lower one leaves the record as is.
    pub(crate) fn saw(&mut self, channel: Channel, serial: u64) {
        let seen = self.serials.entry(channel).or_insert(serial);
        *seen = (*seen).max(serial);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::stored::RecordError;

    #[test]
    fn serials_only_rise_per_channel_and_survive_a_new_read() {
        let root = tempfile::tempdir().expect("a scratch root");
        assert_eq!(
            Record::read(root.path()).expect("none yet"),
            Record::default()
        );
        Record::update(root.path(), |r| {
            r.saw(Channel::Stable, 41);
            r.saw(Channel::Beta, 7);
        })
        .expect("written");
        Record::update(root.path(), |r| {
            r.saw(Channel::Stable, 40);
            r.saw(Channel::Beta, 8);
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

    #[test]
    fn a_malformed_or_huge_record_is_an_error_not_a_fresh_start() {
        let root = tempfile::tempdir().expect("a scratch root");
        fs::write(root.path().join(RECORD), b"{ not json").expect("a broken record");
        assert!(matches!(
            Record::read(root.path()),
            Err(RecordError::Malformed { .. })
        ));
        assert!(
            Record::update(root.path(), |r| r.saw(Channel::Stable, 1)).is_err(),
            "no write over a record that lost its serials"
        );
        fs::write(root.path().join(RECORD), vec![b' '; 20 << 10]).expect("a huge record");
        assert!(matches!(
            Record::read(root.path()),
            Err(RecordError::Malformed { .. })
        ));
    }
}
