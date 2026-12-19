//! The fuzz targets' seeds, replayed: every file of `fuzz/seeds/TARGET` run through the target's property.

use std::path::{Path, PathBuf};

#[path = "../../../fuzz/props/manifest.rs"]
mod manifest_props;

fn seeds(target: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fuzz/seeds")
        .join(target);
    let mut seeds: Vec<_> = std::fs::read_dir(&dir)
        .expect("the seeds folder")
        .map(|e| e.expect("an entry").path())
        .collect();
    seeds.sort();
    assert!(!seeds.is_empty(), "no seed in {dir:?}");
    seeds
}

#[test]
fn every_manifest_seed_holds_the_property() {
    for seed in seeds("manifest") {
        let bytes = std::fs::read(&seed).expect("a seed");
        manifest_props::manifest(&bytes);
    }
}

/// The good seed is a manifest, so the replay reaches the signed path and not only refusals.
#[test]
fn the_good_manifest_seed_parses() {
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fuzz/seeds/manifest/good.json");
    let bytes = std::fs::read(seed).expect("the good seed");
    ve_release::manifest::Manifest::parse(&bytes).expect("the good seed is a manifest");
}
