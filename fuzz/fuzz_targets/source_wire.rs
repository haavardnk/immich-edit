#![no_main]

use immich_edit_fuzz::abort_on_own_panics;
use libfuzzer_sys::fuzz_target;
use raw_pipeline::source::{SourceCoding, SourceImage, decode, encode};

type Bits = (Vec<u16>, Vec<u32>, (u32, u32));

fn bits(image: &SourceImage) -> Bits {
    let context = image.context.iter().map(|v| v.to_bits()).collect();
    (image.rgb_f16.clone(), context, image.header.dims)
}

fn reload(image: &SourceImage, coding: SourceCoding) -> SourceImage {
    let bytes = encode(image, coding).expect("a decoded source encodes");
    let body = match coding {
        SourceCoding::Framed => bytes,
        SourceCoding::ZstdContent => {
            zstd::stream::decode_all(bytes.as_slice()).expect("zstd content decompresses")
        }
    };
    decode(&body).expect("an encoded source decodes")
}

fuzz_target!(init: abort_on_own_panics(), |data: &[u8]| {
    let Ok(image) = decode(data) else {
        return;
    };
    for coding in [SourceCoding::Framed, SourceCoding::ZstdContent] {
        assert_eq!(bits(&reload(&image, coding)), bits(&image), "source must survive {coding:?}");
    }
});
