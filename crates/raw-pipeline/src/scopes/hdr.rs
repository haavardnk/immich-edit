use super::{HDR_ROWS, Level};
use crate::hdr::GainPlane;
use crate::hdr::display::Display;
use crate::histogram::display_luma;

pub(super) struct Sample {
    pub(super) sdr: [u8; 3],
    pub(super) luma: Level,
    pub(super) channels: [Level; 3],
    pub(super) above_white: bool,
}

pub(super) struct Band {
    rows_per_stop: f32,
}

impl Band {
    pub(super) fn new(headroom_stops: f32) -> Self {
        Self {
            rows_per_stop: HDR_ROWS as f32 / headroom_stops.max(f32::MIN_POSITIVE),
        }
    }

    fn level(&self, stops: f32, sdr: impl FnOnce() -> u8) -> Level {
        if stops > 0.0 {
            Level::Above(((stops * self.rows_per_stop) as usize).min(HDR_ROWS - 1))
        } else {
            Level::Sdr(sdr())
        }
    }

    pub(super) fn sample(&self, display: &Display<'_>, plane: &GainPlane, i: usize) -> Sample {
        let sdr = display.rgb8(i);
        let gain = plane.log2[i].to_f32();
        if gain == 0.0 {
            let [r, g, b] = sdr;
            return Sample {
                sdr,
                luma: Level::Sdr(display_luma(r, g, b) as u8),
                channels: sdr.map(Level::Sdr),
                above_white: false,
            };
        }
        let scale = gain.exp2();
        let lifted = display.linear(i).map(|v| v * scale);
        let encode = |v: f32| (display.transfer().from_linear(v) * 255.0).round() as u8;
        let stops = display.stops(i, plane);
        let luma = self.level(stops, || {
            let [r, g, b] = lifted.map(encode);
            display_luma(r, g, b) as u8
        });
        let channels = lifted.map(|v| self.level(v.max(f32::MIN_POSITIVE).log2(), || encode(v)));
        Sample {
            sdr,
            luma,
            channels,
            above_white: stops > 0.0,
        }
    }
}
