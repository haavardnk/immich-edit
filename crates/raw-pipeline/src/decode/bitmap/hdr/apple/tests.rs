use super::headroom_stops;

fn note(entries: &[(u16, u16, i32, u32)]) -> Vec<u8> {
    let mut out = b"Apple iOS\0\0\x01MM".to_vec();
    out.extend_from_slice(&(entries.len() as u16).to_be_bytes());
    let values = 14 + 2 + 12 * entries.len() + 4;
    for (i, (tag, kind, _, _)) in entries.iter().enumerate() {
        out.extend_from_slice(&tag.to_be_bytes());
        out.extend_from_slice(&kind.to_be_bytes());
        out.extend_from_slice(&1u32.to_be_bytes());
        out.extend_from_slice(&((values + 8 * i) as u32).to_be_bytes());
    }
    out.extend_from_slice(&[0; 4]);
    for (_, _, numerator, denominator) in entries {
        out.extend_from_slice(&numerator.to_be_bytes());
        out.extend_from_slice(&denominator.to_be_bytes());
    }
    out
}

#[test]
fn headroom_follows_the_four_branches() {
    let cases = [
        (500, 0, 1.8),
        (500, 100, -0.101 * 0.1 + 1.601),
        (1500, 0, 3.0),
        (1500, 100, -0.303 * 0.1 + 2.303),
    ];
    for (headroom, gain, stops) in cases {
        let bytes = note(&[(33, 10, headroom, 1000), (48, 10, gain, 1000)]);
        let got = headroom_stops(&bytes).unwrap();
        assert!(
            (got - stops).abs() < 1e-5,
            "{headroom} {gain}: {got} != {stops}"
        );
    }
}

#[test]
fn a_missing_gain_tag_reads_as_zero() {
    let bytes = note(&[(33, 5, 878, 1000)]);
    assert!((headroom_stops(&bytes).unwrap() - 1.8).abs() < 1e-6);
}

#[test]
fn notes_without_a_usable_headroom_are_refused() {
    let mut not_apple = note(&[(33, 10, 500, 1000)]);
    not_apple[0] = b'X';
    let mut truncated = note(&[(33, 10, 500, 1000)]);
    truncated.truncate(30);
    let cases = [
        not_apple,
        truncated,
        note(&[(48, 10, 0, 1000)]),
        note(&[(33, 10, 500, 0)]),
        note(&[(33, 3, 500, 1000)]),
        note(&[(33, 10, 1500, 1000), (48, 10, 9000, 1000)]),
    ];
    for bytes in cases {
        assert_eq!(headroom_stops(&bytes), None);
    }
}
