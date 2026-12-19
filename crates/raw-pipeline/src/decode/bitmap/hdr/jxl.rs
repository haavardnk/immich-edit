use std::ffi::c_int;
use std::mem::MaybeUninit;

use jpegxl_sys::color::color_encoding::{JxlColorEncoding, JxlPrimaries, JxlTransferFunction};
use jpegxl_sys::decode::{
    JxlColorProfileTarget, JxlDecoder, JxlDecoderCloseInput, JxlDecoderCreate, JxlDecoderDestroy,
    JxlDecoderGetColorAsEncodedProfile, JxlDecoderProcessInput, JxlDecoderSetInput,
    JxlDecoderStatus, JxlDecoderSubscribeEvents,
};

use super::transfer::{HdrEncoding, Primaries, Transfer};

struct Decoder(*mut JxlDecoder);

impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe { JxlDecoderDestroy(self.0) }
    }
}

fn hdr(encoding: &JxlColorEncoding) -> Option<HdrEncoding> {
    let primaries = match encoding.primaries {
        JxlPrimaries::SRgb => Primaries::Bt709,
        JxlPrimaries::Rec2100 => Primaries::Bt2020,
        JxlPrimaries::P3 => Primaries::P3,
        _ => return None,
    };
    let transfer = match encoding.transfer_function {
        JxlTransferFunction::PQ => Transfer::Pq,
        JxlTransferFunction::HLG => Transfer::Hlg,
        _ => return None,
    };
    Some(HdrEncoding {
        transfer,
        primaries,
    })
}

pub(in crate::decode) struct NeedsInput;

fn read_encoding(data: &[u8], complete: bool) -> Result<Option<HdrEncoding>, NeedsInput> {
    let decoder = Decoder(unsafe { JxlDecoderCreate(std::ptr::null()) });
    if decoder.0.is_null() {
        return Ok(None);
    }
    let ok = |status: JxlDecoderStatus| status == JxlDecoderStatus::Success;
    if !ok(unsafe {
        JxlDecoderSubscribeEvents(decoder.0, JxlDecoderStatus::ColorEncoding as c_int)
    }) || !ok(unsafe { JxlDecoderSetInput(decoder.0, data.as_ptr(), data.len()) })
    {
        return Ok(None);
    }
    if complete {
        unsafe { JxlDecoderCloseInput(decoder.0) };
    }
    match unsafe { JxlDecoderProcessInput(decoder.0) } {
        JxlDecoderStatus::ColorEncoding => {}
        JxlDecoderStatus::NeedMoreInput if !complete => return Err(NeedsInput),
        _ => return Ok(None),
    }
    let encoding = |target: JxlColorProfileTarget| -> Option<HdrEncoding> {
        let mut encoding = MaybeUninit::<JxlColorEncoding>::uninit();
        ok(unsafe { JxlDecoderGetColorAsEncodedProfile(decoder.0, target, encoding.as_mut_ptr()) })
            .then_some(())?;
        let encoding = unsafe { encoding.assume_init() };
        hdr(&encoding)
    };
    let Some(original) = encoding(JxlColorProfileTarget::Original) else {
        return Ok(None);
    };
    Ok((encoding(JxlColorProfileTarget::Data) == Some(original)).then_some(original))
}

pub(in crate::decode) fn hdr_encoding(data: &[u8]) -> Option<HdrEncoding> {
    read_encoding(data, true).ok().flatten()
}

pub(in crate::decode) fn announced(head: &[u8]) -> Result<Option<HdrEncoding>, NeedsInput> {
    read_encoding(head, false)
}
