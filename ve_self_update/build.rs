//! Hands the target triple to the crate: a manifest lists its payloads by it.

fn main() {
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_owned());
    println!("cargo:rustc-env=VE_SELF_UPDATE_TARGET={target}");
    println!("cargo:rerun-if-changed=build.rs");
}
