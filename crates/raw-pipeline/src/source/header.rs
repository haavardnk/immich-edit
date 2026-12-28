use std::sync::Arc;

use super::wire::{BASELINE_SINCE, HDR_SINCE, wire_pixels};
use super::{ContextGrid, ContextPart, LinearKind, SourceContext, SourceHeader, SourceWindow};
use crate::frame::{FrameMeta, MAX_BASELINE_EV};
use crate::hdr::{SourceGain, SourceHdr, SourceHdrKind};
use crate::{PipelineError, PipelineResult};

const MAX_COLOR_MATRICES: usize = 8;

#[cfg(feature = "native")]
pub(super) fn write(
    header: &SourceHeader,
    gain: Option<&SourceGain>,
    out: &mut Vec<u8>,
) -> PipelineResult<()> {
    let meta = &header.meta;
    let too_long = |what: &str| PipelineError::Encode(format!("source header: {what} too long"));
    let matrices = u8::try_from(meta.color_matrices.len())
        .ok()
        .filter(|n| *n as usize <= MAX_COLOR_MATRICES)
        .ok_or_else(|| too_long("colour matrix list"))?;
    let model_len = u8::try_from(meta.model.len()).map_err(|_| too_long("model"))?;
    put_u32(out, meta.width as u32);
    put_u32(out, meta.height as u32);
    put_f32s(out, &meta.wb_coeffs);
    put_f32s(out, meta.xyz_to_cam.as_flattened());
    out.push(matrices);
    for (illuminant, matrix) in &meta.color_matrices {
        put_f32s(out, &[*illuminant]);
        put_f32s(out, matrix.as_flattened());
    }
    let (transpose, flip_h, flip_v) = meta.orientation;
    out.extend([transpose, flip_h, flip_v, meta.is_raw].map(u8::from));
    put_optional(out, meta.capture_sigma.map(|s| [s]).as_ref());
    put_f32s(out, &[meta.baseline_ev]);
    out.push(model_len);
    out.extend_from_slice(meta.model.as_bytes());
    out.push(
        meta.source_hdr
            .as_ref()
            .map_or(0, |s| hdr_kind_code(s.kind)),
    );
    if let Some(source) = &meta.source_hdr {
        put_f32s(out, &[source.headroom_stops]);
        let (width, height) = gain.map_or((0, 0), |g| (g.width, g.height));
        put_u32(out, width);
        put_u32(out, height);
    }
    out.push(match header.kind {
        LinearKind::PreWb => 0,
        LinearKind::PostWb => 1,
    });
    put_u32(out, header.dims.0);
    put_u32(out, header.dims.1);
    put_optional(out, header.atmosphere.as_ref());
    out.push(u8::from(header.window.is_some()));
    if let Some(window) = header.window {
        for v in [
            window.origin.0,
            window.origin.1,
            window.full.0,
            window.full.1,
        ] {
            put_u32(out, v);
        }
    }
    out.push(u8::from(header.context.is_some()));
    if let Some(context) = &header.context {
        for part in ContextPart::ALL {
            let grid = context.get(part);
            out.push(u8::from(grid.is_some()));
            if let Some(grid) = grid {
                for v in [
                    grid.level,
                    grid.origin.0,
                    grid.origin.1,
                    grid.dims.0,
                    grid.dims.1,
                ] {
                    put_u32(out, v);
                }
            }
        }
    }
    Ok(())
}

pub(super) fn read(bytes: &[u8], version: u32) -> PipelineResult<SourceHeader> {
    let mut r = Reader { bytes, pos: 0 };
    let width = r.u32()? as usize;
    let height = r.u32()? as usize;
    let wb_coeffs = r.f32s::<4>()?;
    let xyz_to_cam = rows(r.f32s::<12>()?);
    let count = r.u8()? as usize;
    if count > MAX_COLOR_MATRICES {
        return Err(invalid("too many colour matrices"));
    }
    let color_matrices = (0..count)
        .map(|_| Ok((r.f32s::<1>()?[0], rows(r.f32s::<12>()?))))
        .collect::<PipelineResult<Vec<_>>>()?;
    let orientation = (r.flag()?, r.flag()?, r.flag()?);
    let is_raw = r.flag()?;
    let capture_sigma = r.optional::<1>()?.map(|[s]| s);
    let baseline_ev = match version >= BASELINE_SINCE {
        true => r.f32s::<1>()?[0],
        false => 0.0,
    };
    if !(-MAX_BASELINE_EV..=MAX_BASELINE_EV).contains(&baseline_ev) {
        return Err(invalid("baseline exposure out of range"));
    }
    let model_len = r.u8()? as usize;
    let model = String::from_utf8(r.take(model_len)?.to_vec())
        .map_err(|_| invalid("model is not utf-8"))?;
    let carried = if version >= HDR_SINCE { r.u8()? } else { 0 };
    let source_hdr = match carried {
        0 => None,
        code => Some(SourceHdr {
            kind: hdr_kind(code)?,
            headroom_stops: r.f32s::<1>()?[0],
            gain: gain_shape(r.u32()?, r.u32()?)?.map(Arc::new),
        }),
    };
    if source_hdr
        .as_ref()
        .is_some_and(|s| !s.headroom_stops.is_finite() || s.headroom_stops < 0.0)
    {
        return Err(invalid("hdr headroom out of range"));
    }
    let kind = match r.u8()? {
        0 => LinearKind::PreWb,
        1 => LinearKind::PostWb,
        other => return Err(invalid(&format!("unknown source kind {other}"))),
    };
    let dims = (r.u32()?, r.u32()?);
    let atmosphere = r.optional::<3>()?;
    let window = match r.flag()? {
        true => Some(SourceWindow {
            origin: (r.u32()?, r.u32()?),
            full: (r.u32()?, r.u32()?),
        }),
        false => None,
    };
    if let Some(w) = window {
        let fits = |origin: u32, size: u32, full: u32| {
            origin.checked_add(size).is_some_and(|end| end <= full)
        };
        if !fits(w.origin.0, dims.0, w.full.0) || !fits(w.origin.1, dims.1, w.full.1) {
            return Err(invalid("window lies outside the full source"));
        }
    }
    let context = match r.flag()? {
        true => Some(r.context()?),
        false => None,
    };
    if let Some(context) = &context {
        let Some(window) = window else {
            return Err(invalid("a context needs a window"));
        };
        if context
            .grids()
            .any(|(_, grid)| !grid.fits(window.full, dims))
        {
            return Err(invalid("context grid lies outside its level"));
        }
        if context.get(ContextPart::Haze).is_some() && atmosphere.is_none() {
            return Err(invalid("a haze grid needs an atmosphere"));
        }
    }
    if r.pos != bytes.len() {
        return Err(invalid("trailing header bytes"));
    }
    Ok(SourceHeader {
        meta: FrameMeta {
            width,
            height,
            wb_coeffs,
            xyz_to_cam,
            color_matrices,
            orientation,
            is_raw,
            capture_sigma,
            baseline_ev,
            source_hdr,
            model,
        },
        kind,
        dims,
        atmosphere,
        window,
        context,
    })
}

fn invalid(why: &str) -> PipelineError {
    PipelineError::Decode(format!("source header: {why}"))
}

fn rows(flat: [f32; 12]) -> [[f32; 3]; 4] {
    [0, 1, 2, 3].map(|r| [flat[r * 3], flat[r * 3 + 1], flat[r * 3 + 2]])
}

#[cfg(feature = "native")]
fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

#[cfg(feature = "native")]
fn put_f32s(out: &mut Vec<u8>, values: &[f32]) {
    out.extend(values.iter().flat_map(|v| v.to_bits().to_le_bytes()));
}

#[cfg(feature = "native")]
fn hdr_kind_code(kind: SourceHdrKind) -> u8 {
    match kind {
        SourceHdrKind::GainMap => 1,
        SourceHdrKind::Pq => 2,
        SourceHdrKind::Hlg => 3,
    }
}

fn gain_shape(width: u32, height: u32) -> PipelineResult<Option<SourceGain>> {
    if (width, height) == (0, 0) {
        return Ok(None);
    }
    wire_pixels(width.into(), height.into())
        .ok_or_else(|| invalid(&format!("hdr gain {width}x{height} out of range")))?;
    Ok(Some(SourceGain {
        width,
        height,
        log2: Vec::new(),
    }))
}

fn hdr_kind(code: u8) -> PipelineResult<SourceHdrKind> {
    match code {
        1 => Ok(SourceHdrKind::GainMap),
        2 => Ok(SourceHdrKind::Pq),
        3 => Ok(SourceHdrKind::Hlg),
        other => Err(invalid(&format!("unknown hdr kind {other}"))),
    }
}

#[cfg(feature = "native")]
fn put_optional<const N: usize>(out: &mut Vec<u8>, values: Option<&[f32; N]>) {
    out.push(u8::from(values.is_some()));
    if let Some(values) = values {
        put_f32s(out, values);
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> PipelineResult<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|end| *end <= self.bytes.len())
            .ok_or_else(|| invalid("truncated"))?;
        let out = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(out)
    }

    fn u8(&mut self) -> PipelineResult<u8> {
        Ok(self.take(1)?[0])
    }

    fn flag(&mut self) -> PipelineResult<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(invalid("flag is not 0 or 1")),
        }
    }

    fn u32(&mut self) -> PipelineResult<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f32s<const N: usize>(&mut self) -> PipelineResult<[f32; N]> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = f32::from_bits(self.u32()?);
        }
        Ok(out)
    }

    fn optional<const N: usize>(&mut self) -> PipelineResult<Option<[f32; N]>> {
        match self.flag()? {
            true => self.f32s::<N>().map(Some),
            false => Ok(None),
        }
    }

    fn context(&mut self) -> PipelineResult<SourceContext> {
        let mut context = SourceContext::default();
        for part in ContextPart::ALL {
            if self.flag()? {
                let grid = ContextGrid {
                    level: self.u32()?,
                    origin: (self.u32()?, self.u32()?),
                    dims: (self.u32()?, self.u32()?),
                };
                context.set(part, grid);
            }
        }
        Ok(context)
    }
}
