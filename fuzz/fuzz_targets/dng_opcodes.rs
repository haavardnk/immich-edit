#![no_main]

use immich_edit_fuzz::{abort_on_own_panics, assert_finite};
use libfuzzer_sys::fuzz_target;
use raw_pipeline::decode::fuzz_opcodes;

fn split_blobs(mut data: &[u8]) -> [Vec<u8>; 3] {
    std::array::from_fn(|_| {
        let Some((len, rest)) = data.split_first_chunk::<2>() else {
            return Vec::new();
        };
        let (blob, rest) = rest.split_at(usize::from(u16::from_le_bytes(*len)).min(rest.len()));
        data = rest;
        blob.to_vec()
    })
}

fuzz_target!(init: abort_on_own_panics(), |data: &[u8]| {
    let Some((&shape, rest)) = data.split_first() else {
        return;
    };
    let dims = (2 + usize::from(shape & 0x0f), 2 + usize::from(shape >> 4));
    let (values, sites) = fuzz_opcodes(split_blobs(rest), dims);
    assert_finite(values, "gained pixels and warped coordinates");
    for [x, y] in sites {
        assert!(x < dims.0 && y < dims.1, "bad pixel site {x},{y} outside {dims:?}");
    }
});
