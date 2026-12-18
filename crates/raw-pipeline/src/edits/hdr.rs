use serde::{Deserialize, Serialize};

use crate::hdr::SourceHdrInfo;

const HDR_HEADROOM_MIN: f64 = 1.0;
const HDR_HEADROOM_MAX: f64 = 4.0;
const HDR_HEADROOM_DEFAULT: f64 = 2.0;
const HDR_HEADROOM_STEPS: f64 = 10.0;
const HDR_HEADROOM_ROUNDING: f64 = 1e-4;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct HdrEdits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headroom_stops: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedHdr {
    pub enabled: bool,
    pub headroom_stops: f64,
}

fn file_headroom_stops(source: SourceHdrInfo) -> f64 {
    let stops = f64::from(source.headroom_stops);
    let stepped = (stops * HDR_HEADROOM_STEPS - HDR_HEADROOM_ROUNDING).ceil() / HDR_HEADROOM_STEPS;
    if stepped.is_finite() {
        stepped.clamp(HDR_HEADROOM_MIN, HDR_HEADROOM_MAX)
    } else {
        HDR_HEADROOM_DEFAULT
    }
}

impl HdrEdits {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn clamped(&self) -> Self {
        Self {
            enabled: self.enabled,
            headroom_stops: self
                .headroom_stops
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(HDR_HEADROOM_MIN, HDR_HEADROOM_MAX)),
        }
    }

    pub fn enabled_for(&self, hdr_file: bool) -> bool {
        self.enabled.unwrap_or(hdr_file)
    }

    pub fn resolve(&self, source: Option<SourceHdrInfo>) -> ResolvedHdr {
        let file = source.map(file_headroom_stops);
        ResolvedHdr {
            enabled: self.enabled_for(source.is_some()),
            headroom_stops: self
                .clamped()
                .headroom_stops
                .or(file)
                .unwrap_or(HDR_HEADROOM_DEFAULT),
        }
    }
}
