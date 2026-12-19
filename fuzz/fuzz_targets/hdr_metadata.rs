#![no_main]

use immich_edit_fuzz::{abort_on_own_panics, assert_finite};
use libfuzzer_sys::fuzz_target;
use raw_pipeline::decode::fuzz_hdr_metadata;

fuzz_target!(init: abort_on_own_panics(), |data: &[u8]| {
    assert_finite(fuzz_hdr_metadata(data), "hdr gain-map metadata, headroom and gains");
});
