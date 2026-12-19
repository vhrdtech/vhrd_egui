//! Any bytes as a release archive (tar, tar.gz or zip, by the first byte): a refusal, or only files and folders
//! below the unpack folder within the caps (the property in props/unpack.rs). `just fuzz unpack`.
#![no_main]

#[path = "../props/unpack.rs"]
mod props;

libfuzzer_sys::fuzz_target!(|data: &[u8]| props::unpack(data));
