use crate::color::mat3_vec;
use crate::encode::pq::{SDR_WHITE_NITS, pq_decode};
use crate::frame::OutputColorSpace;
use crate::hdr::SourceHdrKind;

const CICP_BT709: u8 = 1;
const CICP_BT2020: u8 = 9;
const CICP_P3: u8 = 12;
const CICP_PQ: u8 = 16;
const CICP_HLG: u8 = 18;
const HLG_A: f32 = 0.178_832_77;
const HLG_B: f32 = 0.284_668_92;
const HLG_C: f32 = 0.559_910_7;
const HLG_PEAK_NITS: f32 = 1000.0;
const HLG_GAMMA: f32 = 1.2;
const ICC_HEADER: usize = 128;
const ICC_TAG: usize = 12;

const REC2020_TO_SRGB_LINEAR: [[f32; 3]; 3] = [
    [1.660_491, -0.587_641_1, -0.072_849_87],
    [-0.124_550_47, 1.132_899_9, -0.008_349_423],
    [-0.018_150_765, -0.100_578_9, 1.118_729_7],
];
const LUMA_BT2020: [f32; 3] = [0.2627, 0.6780, 0.0593];
const LUMA_P3: [f32; 3] = [0.228_975, 0.691_739, 0.079_287];
const LUMA_BT709: [f32; 3] = [0.2126, 0.7152, 0.0722];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::decode) enum Transfer {
    Pq,
    Hlg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::decode) enum Primaries {
    Bt709,
    P3,
    Bt2020,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::decode) struct HdrEncoding {
    pub transfer: Transfer,
    pub primaries: Primaries,
}

impl Primaries {
    fn from_cicp(code: u8) -> Option<Self> {
        match code {
            CICP_BT709 => Some(Self::Bt709),
            CICP_P3 => Some(Self::P3),
            CICP_BT2020 => Some(Self::Bt2020),
            _ => None,
        }
    }

    fn to_srgb(self, rgb: [f32; 3]) -> [f32; 3] {
        match self {
            Self::Bt709 => rgb,
            Self::P3 => OutputColorSpace::DisplayP3.to_srgb_linear(rgb),
            Self::Bt2020 => mat3_vec(&REC2020_TO_SRGB_LINEAR, rgb),
        }
    }

    fn luma(self) -> [f32; 3] {
        match self {
            Self::Bt709 => LUMA_BT709,
            Self::P3 => LUMA_P3,
            Self::Bt2020 => LUMA_BT2020,
        }
    }
}

fn hlg_inverse_oetf(signal: f32) -> f32 {
    let e = signal.clamp(0.0, 1.0);
    if e <= 0.5 {
        e * e / 3.0
    } else {
        (((e - HLG_C) / HLG_A).exp() + HLG_B) / 12.0
    }
}

impl HdrEncoding {
    pub fn from_cicp(primaries: u8, transfer: u8) -> Option<Self> {
        let transfer = match transfer {
            CICP_PQ => Transfer::Pq,
            CICP_HLG => Transfer::Hlg,
            _ => return None,
        };
        Some(Self {
            transfer,
            primaries: Primaries::from_cicp(primaries)?,
        })
    }

    pub fn from_icc(icc: &[u8]) -> Option<Self> {
        let be32 = |at: usize| -> Option<usize> {
            let b: [u8; 4] = icc.get(at..at + 4)?.try_into().ok()?;
            usize::try_from(u32::from_be_bytes(b)).ok()
        };
        let count = be32(ICC_HEADER)?;
        (0..count.min(icc.len() / ICC_TAG)).find_map(|i| {
            let entry = ICC_HEADER + 4 + ICC_TAG * i;
            if icc.get(entry..entry + 4)? != b"cicp" {
                return None;
            }
            let at = be32(entry + 4)?;
            let tag = icc.get(at..at + 12)?;
            (&tag[..4] == b"cicp").then_some(())?;
            Self::from_cicp(tag[8], tag[9])
        })
    }

    pub fn kind(&self) -> SourceHdrKind {
        match self.transfer {
            Transfer::Pq => SourceHdrKind::Pq,
            Transfer::Hlg => SourceHdrKind::Hlg,
        }
    }

    pub fn to_linear(self, signal: [f32; 3]) -> [f32; 3] {
        let display = match self.transfer {
            Transfer::Pq => signal.map(pq_decode),
            Transfer::Hlg => {
                let scene = signal.map(hlg_inverse_oetf);
                let luma = self.primaries.luma();
                let ys = scene[0] * luma[0] + scene[1] * luma[1] + scene[2] * luma[2];
                let scale = HLG_PEAK_NITS * ys.max(0.0).powf(HLG_GAMMA - 1.0);
                scene.map(|e| e * scale)
            }
        };
        self.primaries
            .to_srgb(display.map(|nits| nits / SDR_WHITE_NITS))
            .map(|v| v.max(0.0))
    }
}

#[cfg(test)]
mod tests;
