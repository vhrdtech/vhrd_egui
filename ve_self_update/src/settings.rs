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

/// How and how often the updater checks, what it downloads, and how long it waits on the network.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Settings {
    /// What the updater does on its own: `download` (check, download and verify, then offer Restart), `notify`
    /// (check and show; download on click) or `off`
    pub mode: Mode,
    /// The release channel: `stable`, or `beta`, which offers the newer of the latest beta and stable release
    pub channel: Channel,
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
    /// Seconds a download may go without a byte before it is given up
    pub stall_timeout: Secs,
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
            check_interval: Hours(CHECK_INTERVAL_DEFAULT),
            keep_releases: KEEP_RELEASES_DEFAULT,
            download_max: Mib(DOWNLOAD_MAX_DEFAULT),
            start_delay: Secs(30),
            connect_timeout: Secs(10),
            manifest_timeout: Secs(30),
            stall_timeout: Secs(30),
        }
    }
}

impl Settings {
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
