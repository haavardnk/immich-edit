#![no_main]

use immich_edit_fuzz::abort_on_own_panics;
use libfuzzer_sys::fuzz_target;
use raw_pipeline::ai_denoise::{decode, encode};

fuzz_target!(init: abort_on_own_panics(), |data: &[u8]| {
    let Ok(plane) = decode(data) else {
        return;
    };
    let bytes = encode(&plane).expect("a decoded plane encodes");
    assert_eq!(decode(&bytes).ok(), Some(plane), "plane must survive a round trip");
});
