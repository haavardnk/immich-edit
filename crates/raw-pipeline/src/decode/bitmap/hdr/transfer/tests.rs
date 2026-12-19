use super::{HdrEncoding, Primaries, Transfer};
use crate::encode::pq::{SDR_WHITE_NITS, pq_encode};
use crate::hdr::SourceHdrKind;

fn icc_with_cicp(primaries: u8, transfer: u8) -> Vec<u8> {
    let mut icc = vec![0u8; 128];
    icc.extend_from_slice(&2u32.to_be_bytes());
    icc.extend_from_slice(b"desc");
    icc.extend_from_slice(&0u32.to_be_bytes());
    icc.extend_from_slice(&0u32.to_be_bytes());
    let at = (icc.len() + 12) as u32;
    icc.extend_from_slice(b"cicp");
    icc.extend_from_slice(&at.to_be_bytes());
    icc.extend_from_slice(&12u32.to_be_bytes());
    icc.extend_from_slice(b"cicp\0\0\0\0");
    icc.extend_from_slice(&[primaries, transfer, 0, 1]);
    icc
}

#[test]
fn cicp_codes_name_pq_and_hlg_only() {
    let pq = HdrEncoding::from_cicp(9, 16).unwrap();
    assert_eq!(pq.transfer, Transfer::Pq);
    assert_eq!(pq.primaries, Primaries::Bt2020);
    assert_eq!(pq.kind(), SourceHdrKind::Pq);
    assert_eq!(
        HdrEncoding::from_cicp(12, 18).unwrap().kind(),
        SourceHdrKind::Hlg
    );
    assert_eq!(HdrEncoding::from_cicp(1, 13), None);
    assert_eq!(HdrEncoding::from_cicp(5, 16), None);
}

#[test]
fn an_icc_cicp_tag_is_read() {
    assert_eq!(
        HdrEncoding::from_icc(&icc_with_cicp(9, 16)),
        HdrEncoding::from_cicp(9, 16)
    );
    assert_eq!(HdrEncoding::from_icc(&icc_with_cicp(1, 13)), None);
    assert_eq!(HdrEncoding::from_icc(&[0; 140]), None);
    assert_eq!(HdrEncoding::from_icc(&[]), None);
}

#[test]
fn pq_sdr_white_lands_at_one() {
    let pq = HdrEncoding::from_cicp(9, 16).unwrap();
    let white = pq_encode(SDR_WHITE_NITS);
    let rgb = pq.to_linear([white; 3]);
    rgb.iter()
        .for_each(|v| assert!((v - 1.0).abs() < 0.01, "{rgb:?}"));
    let bright = pq.to_linear([pq_encode(4.0 * SDR_WHITE_NITS); 3]);
    assert!((bright[1] - 4.0).abs() < 0.04, "{bright:?}");
}

#[test]
fn hlg_reference_white_lands_near_one() {
    let hlg = HdrEncoding::from_cicp(9, 18).unwrap();
    let rgb = hlg.to_linear([0.75; 3]);
    rgb.iter()
        .for_each(|v| assert!((v - 1.0).abs() < 0.03, "{rgb:?}"));
    assert!(hlg.to_linear([1.0; 3])[1] > 4.0);
}

#[test]
fn wide_primaries_clip_negative_srgb_to_zero() {
    let pq = HdrEncoding::from_cicp(9, 16).unwrap();
    let green = pq.to_linear([0.0, pq_encode(SDR_WHITE_NITS), 0.0]);
    assert_eq!(green[0], 0.0);
    assert!(green[1] > 1.0);
}
