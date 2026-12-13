use serde::{Deserialize, Serialize};

const HDR_HEADROOM_MIN: f64 = 1.0;
const HDR_HEADROOM_MAX: f64 = 4.0;
const HDR_HEADROOM_DEFAULT: f64 = 2.0;

fn headroom_default() -> f64 {
    HDR_HEADROOM_DEFAULT
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct HdrEdits {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "headroom_default")]
    pub headroom_stops: f64,
}

impl Default for HdrEdits {
    fn default() -> Self {
        Self {
            enabled: false,
            headroom_stops: HDR_HEADROOM_DEFAULT,
        }
    }
}

impl HdrEdits {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn clamped(&self) -> Self {
        let headroom_stops = if self.headroom_stops.is_finite() {
            self.headroom_stops
                .clamp(HDR_HEADROOM_MIN, HDR_HEADROOM_MAX)
        } else {
            HDR_HEADROOM_DEFAULT
        };
        Self {
            enabled: self.enabled,
            headroom_stops,
        }
    }
}
