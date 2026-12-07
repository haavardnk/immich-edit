#![no_main]

use immich_edit_fuzz::abort_on_own_panics;
use libfuzzer_sys::fuzz_target;
use raw_pipeline::decode::{Develop, decode_within};

const BUDGET_BYTES: u64 = 64 << 20;

fuzz_target!(init: abort_on_own_panics(), |data: &[u8]| {
    let Ok(frame) = decode_within(data, Develop::Fast, Some(BUDGET_BYTES)) else {
        return;
    };
    let expected = frame.meta.width * frame.meta.height * frame.cpp;
    assert_eq!(frame.data.len(), expected, "frame data must match its dimensions");
});
