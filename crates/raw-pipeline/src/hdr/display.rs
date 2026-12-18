use super::GainPlane;
use crate::color::Transfer;
use crate::frame::Pixels;

pub(crate) struct Display<'a> {
    pixels: Pixels<'a>,
    linear8: [f32; 256],
    transfer: Transfer,
}

impl<'a> Display<'a> {
    pub(crate) fn new(pixels: Pixels<'a>, transfer: Transfer) -> Self {
        Self {
            pixels,
            linear8: std::array::from_fn(|v| transfer.to_linear(v as f32 / 255.0)),
            transfer,
        }
    }

    pub(crate) fn len(&self) -> usize {
        match self.pixels {
            Pixels::Rgb8(rgb) => rgb.len() / 3,
            Pixels::Rgba8(rgba) => rgba.len() / 4,
            Pixels::Rgb16(rgb) => rgb.len() / 3,
        }
    }

    pub(crate) fn transfer(&self) -> Transfer {
        self.transfer
    }

    pub(crate) fn rgb8(&self, i: usize) -> [u8; 3] {
        match self.pixels {
            Pixels::Rgb8(rgb) => [rgb[3 * i], rgb[3 * i + 1], rgb[3 * i + 2]],
            Pixels::Rgba8(rgba) => [rgba[4 * i], rgba[4 * i + 1], rgba[4 * i + 2]],
            Pixels::Rgb16(rgb) => [0, 1, 2].map(|c| (rgb[3 * i + c] >> 8) as u8),
        }
    }

    pub(crate) fn linear(&self, i: usize) -> [f32; 3] {
        match self.pixels {
            Pixels::Rgb16(rgb) => {
                [0, 1, 2].map(|c| self.transfer.to_linear(f32::from(rgb[3 * i + c]) / 65535.0))
            }
            _ => self.rgb8(i).map(|v| self.linear8[usize::from(v)]),
        }
    }

    pub(crate) fn stops(&self, i: usize, plane: &GainPlane) -> f32 {
        let [r, g, b] = self.linear(i);
        r.max(g).max(b).max(f32::MIN_POSITIVE).log2() + plane.log2[i].to_f32()
    }
}
