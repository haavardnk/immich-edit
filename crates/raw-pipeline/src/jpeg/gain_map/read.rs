pub(super) struct Segment<'a> {
    pub marker: u8,
    pub at: usize,
    pub payload: &'a [u8],
}

pub(super) fn segments(jpeg: &[u8]) -> Vec<Segment<'_>> {
    let mut out = Vec::new();
    let mut at = 2;
    while let [0xFF, marker, hi, lo, ..] = jpeg[at..] {
        if marker == 0xDA {
            break;
        }
        let len = u16::from_be_bytes([hi, lo]) as usize;
        out.push(Segment {
            marker,
            at,
            payload: &jpeg[at + 4..at + 2 + len],
        });
        at += 2 + len;
    }
    out
}

pub(super) fn find<'a>(jpeg: &'a [u8], marker: u8, signature: &[u8]) -> Option<Segment<'a>> {
    segments(jpeg)
        .into_iter()
        .find(|s| s.marker == marker && s.payload.starts_with(signature))
}

fn be32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap())
}

#[derive(Debug)]
pub(super) struct MpEntry {
    pub attribute: u32,
    pub size: u32,
    pub offset: u32,
}

pub(super) fn mp_entries(payload: &[u8]) -> Vec<MpEntry> {
    let tiff = &payload[4..];
    assert_eq!(&tiff[..4], b"MM\0*");
    let ifd = be32(tiff, 4) as usize;
    let count = u16::from_be_bytes([tiff[ifd], tiff[ifd + 1]]) as usize;
    let tag = (0..count)
        .map(|i| ifd + 2 + 12 * i)
        .find(|&t| tiff[t..t + 2] == [0xB0, 0x02])
        .expect("MPEntry tag");
    let bytes = be32(tiff, tag + 4) as usize;
    let at = be32(tiff, tag + 8) as usize;
    (0..bytes / 16)
        .map(|i| at + 16 * i)
        .map(|e| MpEntry {
            attribute: be32(tiff, e),
            size: be32(tiff, e + 4),
            offset: be32(tiff, e + 8),
        })
        .collect()
}

#[derive(Debug, PartialEq)]
pub(super) struct IsoGainMap {
    pub flags: u8,
    pub fields: Vec<f64>,
}

pub(super) fn iso_gain_map(payload: &[u8], urn_len: usize) -> IsoGainMap {
    let body = &payload[urn_len + 4..];
    let fields = body[1..]
        .as_chunks::<8>()
        .0
        .iter()
        .map(|r| be32(r, 0) as i32 as f64 / be32(r, 4) as f64)
        .collect();
    IsoGainMap {
        flags: body[0],
        fields,
    }
}

pub(super) fn xmp_attr<'a>(xmp: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let start = xmp.find(&key)? + key.len();
    let end = xmp[start..].find('"')?;
    Some(&xmp[start..start + end])
}
