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

pub(in crate::decode) fn hdr_encoding(data: &[u8]) -> Option<HdrEncoding> {
    let decoder = Decoder(unsafe { JxlDecoderCreate(std::ptr::null()) });
    if decoder.0.is_null() {
        return None;
    }
    let ok = |status: JxlDecoderStatus| status == JxlDecoderStatus::Success;
    ok(unsafe { JxlDecoderSubscribeEvents(decoder.0, JxlDecoderStatus::ColorEncoding as c_int) })
        .then_some(())?;
    ok(unsafe { JxlDecoderSetInput(decoder.0, data.as_ptr(), data.len()) }).then_some(())?;
    unsafe { JxlDecoderCloseInput(decoder.0) };
    if unsafe { JxlDecoderProcessInput(decoder.0) } != JxlDecoderStatus::ColorEncoding {
        return None;
    }
    let encoding = |target: JxlColorProfileTarget| -> Option<HdrEncoding> {
        let mut encoding = MaybeUninit::<JxlColorEncoding>::uninit();
        ok(unsafe { JxlDecoderGetColorAsEncodedProfile(decoder.0, target, encoding.as_mut_ptr()) })
            .then_some(())?;
        let encoding = unsafe { encoding.assume_init() };
        hdr(&encoding)
    };
    let original = encoding(JxlColorProfileTarget::Original)?;
    (encoding(JxlColorProfileTarget::Data) == Some(original)).then_some(original)
}
