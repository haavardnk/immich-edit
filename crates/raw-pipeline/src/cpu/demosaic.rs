mod bayer;
mod rcd;
mod superpixel;
mod xtrans;

pub use bayer::bilinear;
pub use rcd::{BORDER as RCD_BORDER, rcd};
pub use superpixel::superpixel;
pub use xtrans::{parse_xtrans, xtrans};

pub fn mosaic_to_rgb(
    data: &[f32],
    w: usize,
    h: usize,
    cfa_pattern: &str,
    gains: [f32; 3],
) -> Vec<f32> {
    match parse_xtrans(cfa_pattern) {
        Some(pattern) => xtrans(data, w, h, &pattern, gains),
        None => rcd(data, w, h, cfa_pattern, gains),
    }
}
