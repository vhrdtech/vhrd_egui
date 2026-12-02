//! Where the shell's state is kept between runs: strings by key, as eframe's storage keeps them. The host adapts
//! its own store (`ve_app` has the adapters for eframe's); [`MemoryStorage`] keeps them in memory.

use std::collections::BTreeMap;

/// Reads the saved state at startup.
pub trait Load {
    /// The string saved under `key`, if there is one.
    fn get_string(&self, key: &str) -> Option<String>;
}

/// Takes the state to save.
pub trait Save {
    /// Keep `value` under `key`, in place of what was there.
    fn set_string(&mut self, key: &str, value: String);
}

/// A store in memory: headless runs, tests, a host that writes the strings elsewhere itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryStorage(BTreeMap<String, String>);

impl MemoryStorage {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Every key with its string, in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

impl Load for MemoryStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
}

impl Save for MemoryStorage {
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
}
