use ml::{CropBox, UnitBox};

pub struct Composite {
    width: u32,
    height: u32,
    frame: Vec<f32>,
    refined: Vec<f32>,
    covered: Vec<bool>,
    found: bool,
}

impl Composite {
    pub fn new(width: u32, height: u32, frame: Option<Vec<f32>>) -> Self {
        let pixels = width as usize * height as usize;
        let found = frame.is_some();
        Self {
            width,
            height,
            frame: frame.unwrap_or_else(|| vec![0.0; pixels]),
            refined: vec![0.0; pixels],
            covered: vec![false; pixels],
            found,
        }
    }

    pub fn refine(&mut self, crop: CropBox, mask: &[f32], area: UnitBox) {
        crop.paste_max(&mut self.refined, self.width, mask);
        let (x0, x1) = within(pixel_span(area.x0, area.x1, self.width), crop.x, crop.side);
        let (y0, y1) = within(pixel_span(area.y0, area.y1, self.height), crop.y, crop.side);
        let width = self.width as usize;
        for row in self.covered[y0 * width..y1 * width].chunks_exact_mut(width) {
            row[x0..x1].fill(true);
        }
        self.found = true;
    }

    pub fn finish(self) -> Option<Vec<f32>> {
        if !self.found {
            return None;
        }
        Some(
            self.frame
                .iter()
                .zip(&self.refined)
                .zip(&self.covered)
                .map(|((frame, refined), covered)| if *covered { *refined } else { *frame })
                .collect(),
        )
    }
}

fn within((start, end): (usize, usize), offset: u32, side: u32) -> (usize, usize) {
    let lo = offset as usize;
    let hi = lo + side as usize;
    let start = start.clamp(lo, hi);
    (start, end.clamp(start, hi))
}

fn pixel_span(lo: f32, hi: f32, extent: u32) -> (usize, usize) {
    let start = (lo.clamp(0.0, 1.0) * extent as f32).floor() as usize;
    let end = (hi.clamp(0.0, 1.0) * extent as f32).ceil() as usize;
    (
        start.min(extent as usize),
        end.clamp(start, extent as usize),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(x0: f32, y0: f32, x1: f32, y1: f32) -> UnitBox {
        UnitBox { x0, y0, x1, y1 }
    }

    #[test]
    fn a_refined_face_replaces_the_coarse_frame_only_inside_its_box() {
        let frame = vec![0.5; 16];
        let mut composite = Composite::new(4, 4, Some(frame));
        let crop = CropBox {
            x: 0,
            y: 0,
            side: 2,
        };
        composite.refine(crop, &[1.0, 0.0, 0.0, 0.0], unit(0.0, 0.0, 0.5, 0.5));
        let out = composite.finish().unwrap();
        assert_eq!(&out[..2], &[1.0, 0.0]);
        assert_eq!(&out[4..6], &[0.0, 0.0]);
        assert!(out[2..4].iter().chain(&out[6..]).all(|v| *v == 0.5));
    }

    #[test]
    fn a_face_wider_than_its_crop_covers_only_the_crop() {
        let mut composite = Composite::new(10, 2, Some(vec![0.5; 20]));
        let crop = CropBox {
            x: 4,
            y: 0,
            side: 2,
        };
        composite.refine(crop, &[1.0, 0.0, 0.0, 1.0], unit(0.0, 0.0, 1.0, 1.0));
        let out = composite.finish().unwrap();
        let row: Vec<f32> = out[..10].to_vec();
        assert_eq!(row, [0.5, 0.5, 0.5, 0.5, 1.0, 0.0, 0.5, 0.5, 0.5, 0.5]);
        assert_eq!(&out[14..16], &[0.0, 1.0]);
        assert!(out[10..14].iter().chain(&out[16..]).all(|v| *v == 0.5));
    }

    #[test]
    fn faces_without_a_crop_keep_the_frame_and_nothing_found_is_none() {
        let out = Composite::new(2, 1, Some(vec![0.25, 0.75])).finish();
        assert_eq!(out, Some(vec![0.25, 0.75]));
        assert_eq!(Composite::new(2, 1, None).finish(), None);
        let mut crop_only = Composite::new(2, 1, None);
        crop_only.refine(
            CropBox {
                x: 1,
                y: 0,
                side: 1,
            },
            &[0.9],
            unit(0.5, 0.0, 1.0, 1.0),
        );
        assert_eq!(crop_only.finish(), Some(vec![0.0, 0.9]));
    }
}
