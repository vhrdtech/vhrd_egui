//! Any bytes as a Touchstone file: a refusal, or a network of finite numbers within every limit (the property in
//! props/touchstone.rs). `just fuzz touchstone`.
#![no_main]

#[path = "../props/touchstone.rs"]
mod props;

libfuzzer_sys::fuzz_target!(|data: &[u8]| props::touchstone(data));
