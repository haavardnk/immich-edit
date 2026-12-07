#![no_main]

use immich_edit_fuzz::abort_on_own_panics;
use libfuzzer_sys::fuzz_target;
use raw_pipeline::frame::OutputColorSpace;
use raw_pipeline::metadata::exif::{block, orientation};
use raw_pipeline::metadata::{Corrections, read};

const EXIF_BUDGET: usize = 64 * 1024;

fuzz_target!(init: abort_on_own_panics(), |data: &[u8]| {
    let Some(meta) = read(data) else {
        return;
    };
    let _ = orientation(&meta);
    let rewritten = block(
        &meta,
        true,
        &Corrections::default(),
        Some(EXIF_BUDGET),
        OutputColorSpace::SRgb,
        (24, 16),
    );
    if let Ok(rewritten) = rewritten {
        assert!(rewritten.tiff.len() <= EXIF_BUDGET, "exif block exceeds its budget");
        assert!(read(&rewritten.tiff).is_some(), "a written exif block must parse again");
    }
});
