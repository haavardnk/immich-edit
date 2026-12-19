use super::matrix::{identity_3x3, mat3_vec};
use super::{DISPLAY_P3_TO_SRGB_LINEAR, SRGB_LINEAR_TO_DISPLAY_P3};
use crate::frame::OutputColorSpace;
use crate::math::srgb_to_linear;
use crate::tone::{apply_rgb_cs, srgb_oetf_scalar};

pub const ADOBE_RGB_GAMMA: f32 = 563.0 / 256.0;
pub const PROPHOTO_GAMMA: f32 = 1.8;

const SRGB_LINEAR_TO_ADOBE_RGB: [[f32; 3]; 3] = [
    [0.715_125_6, 0.284_874_4, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.041_161_95, 0.958_838_05],
];

const ADOBE_RGB_TO_SRGB_LINEAR: [[f32; 3]; 3] = [
    [1.398_355_7, -0.398_355_77, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -0.042_928_99, 1.042_929],
];

const SRGB_LINEAR_TO_PROPHOTO: [[f32; 3]; 3] = [
    [0.529_280_4, 0.330_153, 0.140_566_61],
    [0.098_366_22, 0.873_463_9, 0.028_169_824],
    [0.016_875_341, 0.117_659_41, 0.865_465_2],
];

const PROPHOTO_TO_SRGB_LINEAR: [[f32; 3]; 3] = [
    [2.034_367_5, -0.727_634_5, -0.306_733_07],
    [-0.228_826_8, 1.231_753_4, -0.002_926_598],
    [-0.008_558_424, -0.153_268_2, 1.161_826_6],
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Transfer {
    Srgb,
    Gamma(f32),
}

impl Transfer {
    pub fn to_linear(self, encoded: f32) -> f32 {
        match self {
            Self::Srgb => srgb_to_linear(encoded),
            Self::Gamma(gamma) => encoded.clamp(0.0, 1.0).powf(gamma),
        }
    }

    pub fn from_linear(self, linear: f32) -> f32 {
        let clamped = linear.clamp(0.0, 1.0);
        match self {
            Self::Srgb => srgb_oetf_scalar(clamped),
            Self::Gamma(gamma) => clamped.powf(1.0 / gamma),
        }
    }

    pub fn from_srgb(self, encoded: f32) -> f32 {
        match self {
            Self::Srgb => encoded,
            Self::Gamma(gamma) => srgb_to_linear(encoded).powf(1.0 / gamma),
        }
    }
}

pub struct OutputSpace {
    pub from_srgb_linear: [[f32; 3]; 3],
    pub to_srgb_linear: [[f32; 3]; 3],
    pub transfer: Transfer,
}

static SRGB: OutputSpace = OutputSpace {
    from_srgb_linear: identity_3x3(),
    to_srgb_linear: identity_3x3(),
    transfer: Transfer::Srgb,
};

static DISPLAY_P3: OutputSpace = OutputSpace {
    from_srgb_linear: SRGB_LINEAR_TO_DISPLAY_P3,
    to_srgb_linear: DISPLAY_P3_TO_SRGB_LINEAR,
    transfer: Transfer::Srgb,
};

static ADOBE_RGB: OutputSpace = OutputSpace {
    from_srgb_linear: SRGB_LINEAR_TO_ADOBE_RGB,
    to_srgb_linear: ADOBE_RGB_TO_SRGB_LINEAR,
    transfer: Transfer::Gamma(ADOBE_RGB_GAMMA),
};

static PROPHOTO: OutputSpace = OutputSpace {
    from_srgb_linear: SRGB_LINEAR_TO_PROPHOTO,
    to_srgb_linear: PROPHOTO_TO_SRGB_LINEAR,
    transfer: Transfer::Gamma(PROPHOTO_GAMMA),
};

impl OutputColorSpace {
    pub const ALL: [Self; 4] = [Self::SRgb, Self::DisplayP3, Self::AdobeRgb, Self::ProPhoto];

    pub fn index(self) -> u32 {
        self as u32
    }

    pub fn spec(self) -> &'static OutputSpace {
        match self {
            Self::SRgb => &SRGB,
            Self::DisplayP3 => &DISPLAY_P3,
            Self::AdobeRgb => &ADOBE_RGB,
            Self::ProPhoto => &PROPHOTO,
        }
    }

    pub fn from_srgb_linear(self, rgb: [f32; 3]) -> [f32; 3] {
        match self {
            Self::SRgb => rgb,
            _ => mat3_vec(&self.spec().from_srgb_linear, rgb),
        }
    }

    pub fn to_srgb_linear(self, rgb: [f32; 3]) -> [f32; 3] {
        match self {
            Self::SRgb => rgb,
            _ => mat3_vec(&self.spec().to_srgb_linear, rgb),
        }
    }

    pub fn from_srgb_display(self, srgb: [f32; 3]) -> [f32; 3] {
        match self {
            Self::SRgb => srgb,
            _ => self
                .from_srgb_linear(srgb.map(srgb_to_linear))
                .map(|v| srgb_oetf_scalar(v.clamp(0.0, 1.0))),
        }
    }

    pub fn encode_display(self, display: [f32; 3]) -> [f32; 3] {
        let transfer = self.spec().transfer;
        display.map(|v| transfer.from_srgb(v))
    }

    pub fn store_display(self, display: [f32; 3], target: Self) -> [f32; 3] {
        if self == target {
            return self.encode_display(display);
        }
        let linear = self.to_srgb_linear(display.map(srgb_to_linear));
        target.encode_display(apply_rgb_cs(linear, target))
    }
}
