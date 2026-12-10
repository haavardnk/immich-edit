pub(super) const XTRANS_DIM: usize = 6;
pub(super) const XTRANS_LEN: usize = XTRANS_DIM * XTRANS_DIM;

pub fn parse_xtrans(cfa_pattern: &str) -> Option<[u8; XTRANS_LEN]> {
    let bytes = cfa_pattern.as_bytes();
    if bytes.len() != XTRANS_LEN || bytes.iter().any(|b| !matches!(b, b'R' | b'G' | b'B')) {
        return None;
    }
    let mut pattern = [b'G'; XTRANS_LEN];
    pattern.copy_from_slice(bytes);
    Some(pattern)
}

pub(super) fn xtrans_channel(pattern: &[u8; XTRANS_LEN], x: usize, y: usize) -> usize {
    match pattern[(y % XTRANS_DIM) * XTRANS_DIM + x % XTRANS_DIM] {
        b'R' => 0,
        b'B' => 2,
        _ => 1,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::cpu::demosaic) const XTRANS: &str = "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG";

    pub(in crate::cpu::demosaic) fn shifted_xtrans(sx: usize, sy: usize) -> String {
        let pattern = parse_xtrans(XTRANS).expect("valid pattern");
        (0..XTRANS_LEN)
            .map(|i| {
                pattern[((i / XTRANS_DIM + sy) % XTRANS_DIM) * XTRANS_DIM + (i + sx) % XTRANS_DIM]
                    as char
            })
            .collect()
    }

    #[test]
    fn parse_xtrans_rejects_non_xtrans_patterns() {
        for pattern in ["RGGB", "", "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRE"] {
            if parse_xtrans(pattern).is_some() {
                panic!("accepted {pattern}");
            }
        }
    }
}
