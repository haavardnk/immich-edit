use crate::PipelineError;

const SOI: [u8; 2] = [0xFF, 0xD8];
pub(crate) const APP1: u8 = 0xE1;
pub(crate) const APP2: u8 = 0xE2;
pub(crate) const SEGMENT_MAX: usize = u16::MAX as usize - 2;
pub(crate) const EXIF_SIGNATURE: &[u8] = b"Exif\0\0";
const ICC_SIGNATURE: &[u8] = b"ICC_PROFILE\0";
const ICC_CHUNK: usize = SEGMENT_MAX - ICC_SIGNATURE.len() - 2;

pub(crate) fn tagged(
    jpeg: &[u8],
    exif: Option<&[u8]>,
    icc: &[u8],
) -> crate::PipelineResult<Vec<u8>> {
    let Some(body) = jpeg.strip_prefix(&SOI) else {
        return Err(PipelineError::Encode(
            "jpeg: encoder output lacks SOI".into(),
        ));
    };
    let mut out = Vec::with_capacity(jpeg.len() + 4096);
    out.extend_from_slice(&SOI);
    if let Some(tiff) = exif {
        segment(&mut out, APP1, &[EXIF_SIGNATURE, tiff])?;
    }
    let total = icc.len().div_ceil(ICC_CHUNK);
    for (index, chunk) in icc.chunks(ICC_CHUNK).enumerate() {
        let sequence = [index as u8 + 1, total as u8];
        segment(&mut out, APP2, &[ICC_SIGNATURE, &sequence, chunk])?;
    }
    out.extend_from_slice(body);
    Ok(out)
}

pub(crate) fn segment_bytes(marker: u8, parts: &[&[u8]]) -> crate::PipelineResult<Vec<u8>> {
    let mut out = Vec::with_capacity(4 + parts.iter().map(|p| p.len()).sum::<usize>());
    segment(&mut out, marker, parts)?;
    Ok(out)
}

fn segment(out: &mut Vec<u8>, marker: u8, parts: &[&[u8]]) -> crate::PipelineResult<()> {
    let len: usize = parts.iter().map(|p| p.len()).sum();
    if len > SEGMENT_MAX {
        return Err(PipelineError::Encode(format!(
            "jpeg: {len}-byte APP{} payload exceeds the segment limit",
            marker - 0xE0
        )));
    }
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&((len + 2) as u16).to_be_bytes());
    parts.iter().for_each(|p| out.extend_from_slice(p));
    Ok(())
}
