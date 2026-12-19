use super::params::GainMapParams;
use super::plane::{SdrBase, source_gain};
use super::probe::{HdrProbe, probe_hdr};
use super::transfer::HdrEncoding;
use super::{apple, jpeg};

const BASE: usize = 64;

fn params(p: &GainMapParams) -> Vec<f32> {
    [p.min, p.max, p.gamma, p.offset_sdr, p.offset_hdr]
        .concat()
        .into_iter()
        .chain([p.capacity_min, p.capacity_max, p.headroom_stops()])
        .collect()
}

fn gain_map(data: &[u8]) -> Vec<f32> {
    let Some((p, image)) = jpeg::gain_map(data, (BASE, BASE)) else {
        return Vec::new();
    };
    assert!(
        image.width <= BASE && image.height <= BASE,
        "gain map outgrew its base"
    );
    assert_eq!(
        image.recovery.len(),
        image.width * image.height * image.channels
    );
    let rgb8 = vec![128; BASE * BASE * 3];
    let base = SdrBase {
        width: BASE,
        height: BASE,
        rgb8: &rgb8,
    };
    let gain = source_gain(&p, &image, &base);
    params(&p)
        .into_iter()
        .chain(image.recovery)
        .chain(gain.log2.iter().map(|v| v.to_f32()))
        .collect()
}

fn probe(data: &[u8]) -> Vec<f32> {
    match probe_hdr(data) {
        HdrProbe::Hdr(kind) => vec![kind as u8 as f32],
        HdrProbe::Sdr => Vec::new(),
        HdrProbe::Short(needed) => {
            assert!(needed > data.len(), "a short probe asked for what it had");
            vec![needed as f32]
        }
    }
}

pub fn fuzz_hdr_metadata(data: &[u8]) -> Vec<f32> {
    let Some((&pick, rest)) = data.split_first() else {
        return Vec::new();
    };
    match pick % 6 {
        0 => GainMapParams::from_iso(rest).map_or_else(Vec::new, |p| params(&p)),
        1 => GainMapParams::from_xmp(rest).map_or_else(Vec::new, |p| params(&p)),
        2 => apple::headroom_stops(rest).into_iter().collect(),
        3 => HdrEncoding::from_icc(rest)
            .map_or_else(Vec::new, |e| e.to_linear([0.25, 0.5, 1.0]).to_vec()),
        4 => gain_map(rest),
        _ => probe(rest),
    }
}
