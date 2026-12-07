#![no_main]

use std::sync::Arc;

use immich_edit_fuzz::{abort_on_own_panics, assert_finite, render_tiny, tiny_options};
use libfuzzer_sys::fuzz_target;
use raw_pipeline::RenderOptions;
use raw_pipeline::dcp::{DcpProfile, HueSatMap};
use raw_pipeline::edits::{DcpMode, Edits};
use raw_pipeline::parse_dcp;

fn check_table(table: &HueSatMap) {
    let cells = table.hue_div as usize * table.sat_div as usize * table.val_div.max(1) as usize;
    assert_eq!(
        table.data.len(),
        cells,
        "hue/sat table size must match its divisions"
    );
    assert_finite(table.data.iter().flatten().copied(), "hue/sat table");
}

fn check_profile(profile: &DcpProfile) {
    let matrices = [
        Some(profile.color_matrix1),
        profile.color_matrix2,
        profile.forward_matrix1,
        profile.forward_matrix2,
    ];
    assert_finite(
        matrices.iter().flatten().flatten().flatten().copied(),
        "matrix",
    );
    assert_finite(
        [profile.baseline_exposure_offset],
        "baseline exposure offset",
    );
    [
        &profile.huesatmap1,
        &profile.huesatmap2,
        &profile.look_table,
    ]
    .into_iter()
    .flatten()
    .for_each(|table| check_table(table));
    if let Some(curve) = &profile.tone_curve {
        assert_finite(curve.points().iter().flatten().copied(), "tone curve");
    }
}

fuzz_target!(init: abort_on_own_panics(), |data: &[u8]| {
    let Ok(profile) = parse_dcp(data) else {
        return;
    };
    check_profile(&profile);
    let mut edits = Edits::default();
    edits.color.dcp.mode = DcpMode::Profile;
    let options = RenderOptions {
        dcp: Some(Arc::new(profile)),
        ..tiny_options()
    };
    render_tiny(&edits, &options);
});
