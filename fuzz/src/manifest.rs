//! Any bytes as a release manifest: a refusal, or a manifest that reads back as written and passes `check` only
//! when signed by a trusted key (the property in props/manifest.rs). `just fuzz manifest`.
#![no_main]

#[path = "../props/manifest.rs"]
mod props;

libfuzzer_sys::fuzz_target!(|data: &[u8]| props::manifest(data));
