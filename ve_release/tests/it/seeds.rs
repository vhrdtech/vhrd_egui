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

#[path = "../../../fuzz/props/unpack.rs"]
mod unpack_props;

/// The unpack seeds: the format byte (0 tar, 1 tar.gz, 2 zip), then an archive, good ones and refused ones.
fn unpack_seeds() -> Vec<(&'static str, Vec<u8>)> {
    use crate::archives::{Tar, Zip, gz, tar, zip};
    let release = tar(&[
        Tar::File("scopewright", b"program", 0o755),
        Tar::Dir("share/"),
        Tar::File("share/scopewright.svg", b"<svg/>", 0o644),
    ]);
    let seeds = [
        ("tar-good", 0, release.clone()),
        ("tar-gz-good", 1, gz(&release)),
        ("tar-escape", 0, tar(&[Tar::File("../escape", b"x", 0o644)])),
        (
            "tar-absolute",
            0,
            tar(&[Tar::File("/etc/escape", b"x", 0o644)]),
        ),
        (
            "tar-symlink",
            0,
            tar(&[Tar::Other("link", tar::EntryType::Symlink, "/etc")]),
        ),
        (
            "tar-device",
            0,
            tar(&[Tar::Other("dev", tar::EntryType::Char, "")]),
        ),
        (
            "tar-lying-size",
            0,
            tar(&[Tar::Lying("big", 1 << 40, b"x")]),
        ),
        (
            "tar-case-clash",
            0,
            tar(&[Tar::File("a", b"1", 0o644), Tar::File("A", b"2", 0o644)]),
        ),
        (
            "tar-through-file",
            0,
            tar(&[Tar::File("a", b"1", 0o644), Tar::File("a/b", b"2", 0o644)]),
        ),
        (
            "zip-good",
            2,
            zip(&[
                Zip::File("scopewright", b"program", 0o755),
                Zip::Dir("share/"),
                Zip::File("share/a", b"a", 0o644),
            ]),
        ),
        ("zip-escape", 2, zip(&[Zip::File("../escape", b"x", 0o644)])),
        ("zip-symlink", 2, zip(&[Zip::Symlink("link", "/etc")])),
    ];
    seeds
        .into_iter()
        .map(|(name, format, archive)| (name, [&[format][..], &archive].concat()))
        .collect()
}

/// `fuzz/seeds/unpack` holds exactly the seeds above; `UPDATE_SEEDS=1` writes them.
#[test]
fn the_unpack_seeds_are_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fuzz/seeds/unpack");
    let seeds = unpack_seeds();
    if std::env::var_os("UPDATE_SEEDS").is_some() {
        std::fs::create_dir_all(&dir).expect("the seeds folder");
        for (name, bytes) in &seeds {
            std::fs::write(dir.join(name), bytes).expect("a seed");
        }
    }
    let mut names: Vec<&str> = seeds.iter().map(|(name, _)| *name).collect();
    names.sort_unstable();
    let on_disk: Vec<PathBuf> = self::seeds("unpack");
    let disk_names: Vec<&str> = on_disk
        .iter()
        .map(|p| p.file_name().and_then(|n| n.to_str()).expect("a seed name"))
        .collect();
    assert_eq!(
        disk_names, names,
        "the seeds on disk; run with UPDATE_SEEDS=1 to write them"
    );
    for (name, bytes) in &seeds {
        assert_eq!(
            &std::fs::read(dir.join(name)).expect("a seed"),
            bytes,
            "{name}: run with UPDATE_SEEDS=1"
        );
    }
}

#[test]
fn every_unpack_seed_holds_the_property() {
    for seed in seeds("unpack") {
        let bytes = std::fs::read(&seed).expect("a seed");
        unpack_props::unpack(&bytes);
    }
}
