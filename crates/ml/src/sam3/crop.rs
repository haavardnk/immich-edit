use crate::instances::UnitBox;

const MIN_SIDE: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropBox {
    pub x: u32,
    pub y: u32,
    pub side: u32,
}

impl CropBox {
    pub fn around(area: UnitBox, scale: f32, width: u32, height: u32) -> Option<Self> {
        let limit = width.min(height);
        if limit == 0 || !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let x0 = area.x0.clamp(0.0, 1.0) * width as f32;
        let x1 = area.x1.clamp(0.0, 1.0) * width as f32;
        let y0 = area.y0.clamp(0.0, 1.0) * height as f32;
        let y1 = area.y1.clamp(0.0, 1.0) * height as f32;
        let wanted = ((x1 - x0).abs().max((y1 - y0).abs()) * scale).round() as u32;
        let side = wanted.clamp(MIN_SIDE.min(limit), limit);
        let cx = (x0 + x1) / 2.0;
        let cy = (y0 + y1) / 2.0;
        Some(Self {
            x: start(cx, side, width),
            y: start(cy, side, height),
            side,
        })
    }

    pub fn rgb8(&self, frame: &[u8], width: u32) -> Vec<u8> {
        let row = self.side as usize * 3;
        let stride = width as usize * 3;
        let left = self.x as usize * 3;
        let mut out = Vec::with_capacity(row * self.side as usize);
        for y in self.y as usize..(self.y + self.side) as usize {
            let at = y * stride + left;
            out.extend_from_slice(&frame[at..at + row]);
        }
        out
    }

    pub fn paste_max(&self, frame: &mut [f32], width: u32, mask: &[f32]) {
        let side = self.side as usize;
        for (dy, src) in mask.chunks_exact(side).enumerate() {
            let at = (self.y as usize + dy) * width as usize + self.x as usize;
            for (out, value) in frame[at..at + side].iter_mut().zip(src) {
                *out = out.max(*value);
            }
        }
    }

    pub fn local(&self, area: UnitBox, width: u32, height: u32) -> UnitBox {
        let side = self.side as f32;
        let map = |v: f32, extent: u32, offset: u32| -> f32 {
            ((v * extent as f32 - offset as f32) / side).clamp(0.0, 1.0)
        };
        UnitBox {
            x0: map(area.x0, width, self.x),
            y0: map(area.y0, height, self.y),
            x1: map(area.x1, width, self.x),
            y1: map(area.y1, height, self.y),
        }
    }
}

fn start(centre: f32, side: u32, extent: u32) -> u32 {
    let wanted = (centre - side as f32 / 2.0).round().max(0.0) as u32;
    wanted.min(extent - side)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(x0: f32, y0: f32, x1: f32, y1: f32) -> UnitBox {
        UnitBox { x0, y0, x1, y1 }
    }

    #[test]
    fn a_crop_is_a_square_around_the_face() {
        let crop = CropBox::around(unit(0.4, 0.4, 0.5, 0.6), 1.6, 1000, 500).unwrap();
        assert_eq!(crop.side, 160);
        assert_eq!((crop.x, crop.y), (370, 170));
    }

    #[test]
    fn a_crop_near_the_edge_shifts_inside_the_frame() {
        let crop = CropBox::around(unit(0.0, 0.9, 0.1, 1.0), 1.6, 1000, 500).unwrap();
        assert_eq!(crop.side, 160);
        assert_eq!((crop.x, crop.y), (0, 340));
        let huge = CropBox::around(unit(0.0, 0.0, 1.0, 1.0), 1.6, 1000, 500).unwrap();
        assert_eq!(huge.side, 500);
        assert_eq!((huge.x, huge.y), (250, 0));
    }

    #[test]
    fn a_tiny_face_gets_a_minimum_crop() {
        let crop = CropBox::around(unit(0.5, 0.5, 0.5, 0.5), 1.6, 1000, 500).unwrap();
        assert_eq!(crop.side, MIN_SIDE);
        let small = CropBox::around(unit(0.5, 0.5, 0.6, 0.6), 1.6, 40, 30).unwrap();
        assert_eq!(small.side, 30);
        assert!(CropBox::around(unit(0.0, 0.0, 1.0, 1.0), 1.6, 0, 10).is_none());
        assert!(CropBox::around(unit(0.0, 0.0, 1.0, 1.0), f32::NAN, 10, 10).is_none());
    }

    #[test]
    fn cropping_and_pasting_land_on_the_same_pixels() {
        let width = 5u32;
        let height = 4u32;
        let frame: Vec<u8> = (0..width * height * 3).map(|i| i as u8).collect();
        let crop = CropBox {
            x: 2,
            y: 1,
            side: 2,
        };
        let pixels = crop.rgb8(&frame, width);
        assert_eq!(pixels.len(), 12);
        assert_eq!(&pixels[..3], &frame[(5 + 2) * 3..(5 + 2) * 3 + 3]);
        assert_eq!(&pixels[9..], &frame[(2 * 5 + 3) * 3..(2 * 5 + 3) * 3 + 3]);

        let mut plane = vec![0.25f32; (width * height) as usize];
        crop.paste_max(&mut plane, width, &[1.0, 0.0, 0.5, 0.75]);
        let hot: Vec<usize> = (0..plane.len()).filter(|i| plane[*i] != 0.25).collect();
        assert_eq!(hot, [7, 12, 13]);
        assert_eq!(
            (plane[7], plane[8], plane[12], plane[13]),
            (1.0, 0.25, 0.5, 0.75)
        );
    }

    #[test]
    fn a_frame_box_maps_into_crop_units() {
        let crop = CropBox {
            x: 100,
            y: 50,
            side: 200,
        };
        let local = crop.local(unit(0.15, 0.2, 0.2, 0.6), 1000, 500);
        assert_eq!(local, unit(0.25, 0.25, 0.5, 1.0));
    }
}
