use super::GainMapParams;

fn rational(out: &mut Vec<u8>, numerator: i32, denominator: u32) {
    out.extend_from_slice(&numerator.to_be_bytes());
    out.extend_from_slice(&denominator.to_be_bytes());
}

fn single_channel(flags: u8, alternate: i32, max: i32) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 0, flags];
    rational(&mut out, 0, 1);
    rational(&mut out, alternate, 1);
    rational(&mut out, 0, 1);
    rational(&mut out, max, 1);
    rational(&mut out, 1, 1);
    rational(&mut out, 1, 64);
    rational(&mut out, 1, 64);
    out
}

#[test]
fn a_single_channel_iso_block_fills_every_channel() {
    let params = GainMapParams::from_iso(&single_channel(0x40, 2, 2)).unwrap();
    assert_eq!(params.max, [2.0; 3]);
    assert_eq!(params.min, [0.0; 3]);
    assert_eq!(params.gamma, [1.0; 3]);
    assert_eq!(params.offset_sdr, [1.0 / 64.0; 3]);
    assert_eq!(params.headroom_stops(), 2.0);
}

#[test]
fn a_common_denominator_multichannel_block_reads_each_channel() {
    let mut out = vec![0, 0, 0, 0, 0x80 | 0x08];
    out.extend_from_slice(&4u32.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&6u32.to_be_bytes());
    for max in [4i32, 5, 6] {
        out.extend_from_slice(&(-1i32).to_be_bytes());
        out.extend_from_slice(&max.to_be_bytes());
        out.extend_from_slice(&4u32.to_be_bytes());
        out.extend_from_slice(&0i32.to_be_bytes());
        out.extend_from_slice(&0i32.to_be_bytes());
    }
    let params = GainMapParams::from_iso(&out).unwrap();
    assert_eq!(params.max, [1.0, 1.25, 1.5]);
    assert_eq!(params.min, [-0.25; 3]);
    assert_eq!(params.headroom_stops(), 1.5);
}

#[test]
fn iso_blocks_that_cannot_be_applied_are_refused() {
    let cases: [(&str, Vec<u8>); 5] = [
        ("base is hdr", single_channel(0x04, 2, 2)),
        ("newer version", {
            let mut b = single_channel(0, 2, 2);
            b[1] = 1;
            b
        }),
        ("truncated", single_channel(0, 2, 2)[..20].to_vec()),
        ("no headroom", single_channel(0, 0, 2)),
        ("zero denominator", {
            let mut b = single_channel(0, 2, 2);
            b[16..20].copy_from_slice(&0u32.to_be_bytes());
            b
        }),
    ];
    for (name, bytes) in cases {
        assert_eq!(GainMapParams::from_iso(&bytes), None, "{name}");
    }
}

const ATTRIBUTES: &str = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" hdrgm:Version="1.0" hdrgm:GainMapMax="2.5" hdrgm:HDRCapacityMax="2.5"/></rdf:RDF></x:xmpmeta>"#;

const SEQUENCES: &str = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" hdrgm:Version="1.0" hdrgm:HDRCapacityMax="1.3" hdrgm:OffsetSDR="0"><hdrgm:GainMapMax><rdf:Seq><rdf:li>1.1</rdf:li><rdf:li>1.2</rdf:li><rdf:li>1.3</rdf:li></rdf:Seq></hdrgm:GainMapMax><hdrgm:Gamma><rdf:Seq><rdf:li>0.9</rdf:li><rdf:li>0.9</rdf:li><rdf:li>0.8</rdf:li></rdf:Seq></hdrgm:Gamma></rdf:Description></rdf:RDF></x:xmpmeta>"#;

#[test]
fn hdrgm_xmp_reads_attributes_with_spec_defaults() {
    let params = GainMapParams::from_xmp(ATTRIBUTES.as_bytes()).unwrap();
    assert_eq!(params.max, [2.5; 3]);
    assert_eq!(params.min, [0.0; 3]);
    assert_eq!(params.gamma, [1.0; 3]);
    assert_eq!(params.offset_hdr, [1.0 / 64.0; 3]);
    assert_eq!(params.capacity_min, 0.0);
    assert_eq!(params.headroom_stops(), 2.5);
}

#[test]
fn hdrgm_xmp_reads_per_channel_sequences() {
    let params = GainMapParams::from_xmp(SEQUENCES.as_bytes()).unwrap();
    assert_eq!(params.max, [1.1, 1.2, 1.3]);
    assert_eq!(params.gamma, [0.9, 0.9, 0.8]);
    assert_eq!(params.offset_sdr, [0.0; 3]);
    assert_eq!(params.headroom_stops(), 1.3);
}

#[test]
fn hdrgm_xmp_without_a_usable_gain_map_is_refused() {
    let hdr_base = ATTRIBUTES.replace(
        "Version=\"1.0\"",
        "Version=\"1.0\" hdrgm:BaseRenditionIsHDR=\"True\"",
    );
    let no_max = ATTRIBUTES.replace(" hdrgm:GainMapMax=\"2.5\"", "");
    for xmp in [hdr_base.as_str(), no_max.as_str(), "<not xml", ""] {
        assert_eq!(GainMapParams::from_xmp(xmp.as_bytes()), None, "{xmp}");
    }
}
