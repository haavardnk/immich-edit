mod bayer;
mod markesteijn;
mod rcd;
mod superpixel;
mod tiles;
mod xtrans;

pub use bayer::bilinear;
pub(crate) use markesteijn::stencils::SLOTS as MARKESTEIJN_SLOTS;
#[cfg(feature = "native")]
pub(crate) use markesteijn::stencils::Stencils as MarkesteijnStencils;
pub use markesteijn::{BORDER as MARKESTEIJN_BORDER, markesteijn};
pub use rcd::{BORDER as RCD_BORDER, rcd};
pub use superpixel::superpixel;

pub const DEMOSAIC_SUPPORT: usize = if RCD_BORDER > MARKESTEIJN_BORDER {
    RCD_BORDER
} else {
    MARKESTEIJN_BORDER
};
pub use xtrans::parse_xtrans;

pub fn mosaic_to_rgb(
    data: &[f32],
    w: usize,
    h: usize,
    cfa_pattern: &str,
    gains: [f32; 3],
) -> Vec<f32> {
    match parse_xtrans(cfa_pattern) {
        Some(pattern) => markesteijn(data, w, h, &pattern, gains),
        None => rcd(data, w, h, cfa_pattern, gains),
    }
}
