//! Each case in `tests/cases/` is a small binary; trybuild compiles it in its own project under the target
//! directory, so the cases' `locales/` goes there first: the macros read it beside the manifest.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The target directory as trybuild finds it: from `cargo metadata`.
fn target_directory() -> PathBuf {
    let cargo = std::env::var_os("CARGO").expect("cargo runs the tests");
    let out = Command::new(cargo)
        .args(["metadata", "--no-deps", "--format-version=1"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    let meta: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("cargo metadata prints JSON");
    PathBuf::from(
        meta["target_directory"]
            .as_str()
            .expect("the metadata names the target directory"),
    )
}

#[test]
fn the_macros_refuse_what_english_lacks() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let project = target_directory()
        .join("tests/trybuild")
        .join(env!("CARGO_PKG_NAME"));
    let en = project.join("locales/en");
    std::fs::create_dir_all(&en).expect("the target directory is writable");
    std::fs::copy(manifest.join("locales/en/cases.ftl"), en.join("cases.ftl"))
        .expect("the cases' English file is readable");

    let t = trybuild::TestCases::new();
    t.pass("tests/cases/pass.rs");
    t.compile_fail("tests/cases/fail_*.rs");
}
