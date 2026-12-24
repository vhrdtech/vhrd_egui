//! Any bytes as a bug report: a refusal, or a report within every limit whose hidden characters show (the property in
//! props/report.rs). `just fuzz report`.
#![no_main]

#[path = "../props/report.rs"]
mod props;

libfuzzer_sys::fuzz_target!(|data: &[u8]| props::report(data));
