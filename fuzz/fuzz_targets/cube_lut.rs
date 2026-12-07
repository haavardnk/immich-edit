#![no_main]

use std::sync::Arc;

use immich_edit_fuzz::{abort_on_own_panics, assert_finite, render_tiny, tiny_options};
use libfuzzer_sys::fuzz_target;
use raw_pipeline::edits::Edits;
use raw_pipeline::{CubeLut, LutMap, RenderOptions};

const LUT_ID: &str = "fuzz";

fuzz_target!(init: abort_on_own_panics(), |data: &[u8]| {
    let Ok(lut) = CubeLut::parse(data) else {
        return;
    };
    let probes = [[0.0; 3], [0.5; 3], [1.0; 3], [0.2, 0.6, 0.9]];
    assert_finite(probes.into_iter().flat_map(|rgb| lut.sample(rgb)), "lut sample");
    let mut edits = Edits::default();
    edits.color.lut_3d.lut_id = Some(LUT_ID.to_string());
    edits.color.lut_3d.amount = 100.0;
    let options = RenderOptions {
        luts: LutMap::from([(LUT_ID.to_string(), Arc::new(lut))]),
        ..tiny_options()
    };
    render_tiny(&edits, &options);
});
