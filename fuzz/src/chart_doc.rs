//! Any bytes as the document of a chart: a refusal, or a whole picture with its answer (the property in
//! props/chart_doc.rs). `just fuzz chart_doc`.
#![no_main]

#[path = "../props/chart_doc.rs"]
mod props;

libfuzzer_sys::fuzz_target!(|data: &[u8]| props::chart_doc(data));
