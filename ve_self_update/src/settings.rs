//! The updater's settings, as an app's settings file holds them, such as under `[updates]`.

use std::num::NonZeroU32;
use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ve_release::layout::KEEP_RELEASES_DEFAULT;
use ve_release::manifest::{Bytes, Channel};

/// What the updater does on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Checks, downloads and verifies a newer release, then offers Restart.
    #[default]
    Download,
    /// Checks and shows a newer release; downloads it only when a person asks.
    Notify,
    /// Never checks, not even when asked.
    Off,
}

/// A span of whole hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct Hours(pub NonZeroU32);

/// A span of whole seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct Secs(pub u32);

/// A size in mebibytes (2^20 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct Mib(pub NonZeroU32);

impl Hours {
    /// The span as a [`Duration`].
    pub fn duration(self) -> Duration {
        Duration::from_secs(u64::from(self.0.get()) * 3600)
    }
}

impl Secs {
    /// The span as a [`Duration`].
    pub fn duration(self) -> Duration {
        Duration::from_secs(u64::from(self.0))
    }
}

impl Mib {
    /// The size in bytes.
    pub fn bytes(self) -> Bytes {
        Bytes(u64::from(self.0.get()) << 20)
    }
}

/// What names the channel of the [`Settings`], and so whether it is a person's choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChannelFrom {
    /// A settings file that reads: the install follows it, also to and from nightly.
    #[default]
    File,
    /// Only a default, a variable or a flag, which may be gone at the next start or stand in for a file that is: it
    /// takes no install off nightly.
    Elsewhere,
    /// The settings file, or the channel in it, did not read: the install stays on the channel it follows.
    Unread,
}

/// How and how often the updater checks, what it downloads, and how long it waits on the network.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Settings {
    /// What the updater does on its own: `download` (check, download and verify, then offer Restart), `notify`
    /// (check and show; download on click) or `off`
    pub mode: Mode,
    /// The release channel: `stable`; `beta`, which offers the newer of the latest beta and stable release; or
    /// `nightly`, the newest work, in a build that has that channel
    pub channel: Channel,
    /// What names `channel`. The app sets it; no settings file does.
    #[serde(skip)]
    pub channel_from: ChannelFrom,
    /// Hours between checks, after the first one at the start
    pub check_interval: Hours,
    /// Releases kept besides the installed, the running and the last good one
    pub keep_releases: usize,
    /// The largest release download in MiB; a release that announces more is refused
    pub download_max: Mib,
    /// Seconds after the start before the first check, so the check never slows a start
    pub start_delay: Secs,
    /// Seconds a connection to the release server may take to open
    pub connect_timeout: Secs,
    /// Seconds the whole fetch of a manifest may take
    pub manifest_timeout: Secs,
    /// Seconds a download may go without a byte before its connection is given up
    pub stall_timeout: Secs,
    /// Times a download that broke off goes on by itself before it waits for the next check; counted anew once
    /// another MiB arrived
    pub retries_max: u32,
    /// Seconds before the first of these tries; each next wait is 4 times as long, an hour at most
    pub retry_wait: Secs,
}

/// Hours between checks by default.
const CHECK_INTERVAL_DEFAULT: NonZeroU32 = NonZeroU32::new(24).expect("not zero");

/// The largest download by default, in MiB.
const DOWNLOAD_MAX_DEFAULT: NonZeroU32 = NonZeroU32::new(512).expect("not zero");

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            channel: Channel::Stable,
            channel_from: ChannelFrom::File,
            check_interval: Hours(CHECK_INTERVAL_DEFAULT),
            keep_releases: KEEP_RELEASES_DEFAULT,
            download_max: Mib(DOWNLOAD_MAX_DEFAULT),
            start_delay: Secs(30),
            connect_timeout: Secs(10),
            manifest_timeout: Secs(30),
            stall_timeout: Secs(30),
            retries_max: 5,
            retry_wait: Secs(5),
        }
    }
}

/// The longest wait before a download goes on by itself.
const RETRY_WAIT_MAX: Duration = Duration::from_secs(3600);

impl Settings {
    /// The wait before try `retry` of a broken download, the first one 0.
    pub(crate) fn wait_before(&self, retry: u32) -> Duration {
        self.retry_wait
            .duration()
            .saturating_mul(4u32.saturating_pow(retry))
            .min(RETRY_WAIT_MAX)
    }

    /// What a check does and sends, in the words of the update bar's menu.
    pub fn about(&self) -> String {
        if self.mode == Mode::Off {
            return "Updates are off: nothing is checked and nothing is sent.".to_owned();
        }
        let hours = self.check_interval.0.get();
        let every = if hours == 24 {
            "once a day".to_owned()
        } else {
            format!("every {hours} h")
        };
        format!(
            "Checks the {} channel at the start and {every}; sends one request for its signed manifest and \
             nothing else.",
            self.channel
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_table_is_the_defaults_and_a_partial_one_keeps_the_rest() {
        let empty: Settings = serde_json::from_str("{}").expect("an empty table");
        assert_eq!(empty, Settings::default());
        let some: Settings =
            serde_json::from_str(r#"{ "mode": "notify", "channel": "beta", "check_interval": 6 }"#)
                .expect("a partial table");
        assert_eq!(some.mode, Mode::Notify);
        assert_eq!(some.channel, Channel::Beta);
        assert_eq!(
            some.check_interval.duration(),
            Duration::from_secs(6 * 3600)
        );
        assert_eq!(some.download_max, Settings::default().download_max);
        assert!(
            serde_json::from_str::<Settings>(r#"{ "check_interval": 0 }"#).is_err(),
            "no check interval of zero"
        );
    }

    #[test]
    fn the_waits_between_tries_grow_and_end_at_an_hour() {
        let s = Settings::default();
        let waits: Vec<u64> = (0..6).map(|n| s.wait_before(n).as_secs()).collect();
        assert_eq!(waits, [5, 20, 80, 320, 1280, 3600]);
        assert_eq!(s.wait_before(u32::MAX), RETRY_WAIT_MAX);
    }

    #[test]
    fn about_says_what_a_check_sends() {
        let mut s = Settings::default();
        assert_eq!(
            s.about(),
            "Checks the stable channel at the start and once a day; sends one request for its signed manifest \
             and nothing else."
        );
        s.mode = Mode::Off;
        assert!(s.about().starts_with("Updates are off"));
    }
}
