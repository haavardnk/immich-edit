#![no_main]

use std::sync::Arc;

use immich_edit_fuzz::{abort_on_own_panics, render_tiny, tiny_options};
use libfuzzer_sys::fuzz_target;
use raw_pipeline::RenderOptions;
use raw_pipeline::edits::Edits;
use raw_pipeline::finish::decode_watermark;
use raw_pipeline::frame::{Align, Watermark, WatermarkAnchor};

fuzz_target!(init: abort_on_own_panics(), |data: &[u8]| {
    let Ok(image) = decode_watermark(data) else {
        return;
    };
    let expected = image.width as usize * image.height as usize * 4;
    assert_eq!(image.rgba.len(), expected, "rgba buffer must match its dimensions");
    let options = RenderOptions {
        watermark: Some(Watermark {
            image: Arc::new(image),
            size: 0.5,
            opacity: 0.8,
            anchor: WatermarkAnchor {
                x: Align::End,
                y: Align::End,
            },
            inset: 0.05,
        }),
        ..tiny_options()
    };
    render_tiny(&Edits::default(), &options);
});
