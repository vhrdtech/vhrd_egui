//! The seeds of the fuzz target `report`: made here, kept in `fuzz/seeds/report`, replayed as a test.

use std::fs;
use std::path::PathBuf;

use ve_report::{Body, Kind, Part, read};

use crate::zips::{Entry, all_parts, entries_with, png, text, with_size, zip_of};

#[path = "../../../fuzz/props/report.rs"]
mod report_props;

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fuzz/seeds/report")
}

/// Good files first, then one per way to be refused.
fn seeds() -> Vec<(&'static str, Vec<u8>)> {
    let whole = entries_with(all_parts());
    let log = entries_with(vec![text("log", "x")]);
    let changed = |place: usize, entry: Entry| {
        let mut entries = log.clone();
        entries[place] = entry;
        zip_of(&entries)
    };
    let picture = |bytes: Vec<u8>| {
        let part = Part::new("window", "Window", Kind::Recorded, Body::Png(png(1, 1)));
        let mut entries = entries_with(vec![part]);
        entries[2] = Entry::stored("parts/00.png", &bytes);
        zip_of(&entries)
    };
    let deflated: Vec<Entry> = whole
        .iter()
        .map(|entry| Entry::deflated(&entry.name, &entry.packed))
        .collect();
    let mut twice = log.clone();
    twice.push(log[0].clone());
    let mut lying = log[2].clone();
    lying.size = u32::MAX - 1;
    lying.packed_size = u32::MAX - 1;
    vec![
        ("good-stored", zip_of(&whole)),
        ("good-deflated", zip_of(&deflated)),
        ("good-empty", zip_of(&entries_with(Vec::new()))),
        (
            "good-hidden-characters",
            changed(
                2,
                Entry::stored("parts/00.txt", "\x1b]0;\x07\u{202e}".as_bytes()),
            ),
        ),
        ("good-broken-picture", picture(png(9, 9)[..40].to_vec())),
        (
            "huge-picture",
            picture(with_size(&png(1, 1), 60_000, 60_000)),
        ),
        (
            "bomb",
            changed(1, Entry::deflated("report.md", &vec![0; 17 << 20])),
        ),
        ("lying-sizes", changed(2, lying)),
        ("second-manifest", zip_of(&twice)),
        ("no-manifest", zip_of(&log[1..])),
        ("newer", zip_of(&[Entry::stored("manifest.ww", &[2, 0])])),
        (
            "path-name",
            changed(2, Entry::stored("../../parts/00.txt", b"x")),
        ),
    ]
}

/// `UPDATE_SEEDS=1` writes them again.
#[test]
fn the_seeds_are_current() {
    for (name, bytes) in seeds() {
        let path = folder().join(name);
        if std::env::var_os("UPDATE_SEEDS").is_some() {
            fs::write(&path, &bytes).expect("the seed is written");
        }
        let kept = fs::read(&path).expect("a seed in git");
        assert!(kept == bytes, "{name} is old: run with UPDATE_SEEDS=1");
        assert_eq!(read(&bytes).is_ok(), name.starts_with("good"), "{name}");
    }
}

#[test]
fn every_seed_holds_the_property() {
    let seeds: Vec<_> = fs::read_dir(folder())
        .expect("the seeds")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    assert!(!seeds.is_empty(), "no seeds");
    for seed in seeds {
        report_props::report(&fs::read(&seed).expect("a seed"));
    }
}
