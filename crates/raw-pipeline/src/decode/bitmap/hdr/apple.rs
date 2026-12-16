const SIGNATURE: &[u8] = b"Apple iOS\0";
const IFD_AT: usize = 14;
const HEADROOM_TAG: u16 = 33;
const GAIN_TAG: u16 = 48;
const RATIONAL: u16 = 5;
const SRATIONAL: u16 = 10;
const ENTRY_BYTES: usize = 12;

fn be16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn rational(note: &[u8], tag: u16) -> Option<f32> {
    if !note.starts_with(SIGNATURE) || note.get(12..14)? != b"MM" {
        return None;
    }
    let count = usize::from(be16(note, IFD_AT)?);
    let entry = (0..count)
        .map(|i| IFD_AT + 2 + ENTRY_BYTES * i)
        .find(|&e| be16(note, e) == Some(tag))?;
    let kind = be16(note, entry + 2)?;
    let at = usize::try_from(be32(note, entry + 8)?).ok()?;
    let numerator = be32(note, at)?;
    let denominator = be32(note, at + 4)?;
    let numerator = match kind {
        RATIONAL => f64::from(numerator),
        SRATIONAL => f64::from(numerator.cast_signed()),
        _ => return None,
    };
    let denominator = match kind {
        RATIONAL => f64::from(denominator),
        _ => f64::from(denominator.cast_signed()),
    };
    (denominator != 0.0).then(|| (numerator / denominator) as f32)
}

pub(in crate::decode) fn headroom_stops(maker_note: &[u8]) -> Option<f32> {
    let headroom = rational(maker_note, HEADROOM_TAG)?;
    let gain = rational(maker_note, GAIN_TAG).unwrap_or(0.0);
    let stops = match (headroom < 1.0, gain <= 0.01) {
        (true, true) => -20.0 * gain + 1.8,
        (true, false) => -0.101 * gain + 1.601,
        (false, true) => -70.0 * gain + 3.0,
        (false, false) => -0.303 * gain + 2.303,
    };
    (stops.is_finite() && stops > 0.0).then_some(stops)
}

#[cfg(test)]
mod tests;
