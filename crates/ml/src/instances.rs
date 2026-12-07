use crate::image::{Placement, mask_crop, mask_to_source};
use crate::segmenter::Mask;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitBox {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaneBox {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

pub struct Instances {
    pub planes: Vec<Vec<f32>>,
    pub side: usize,
    place: Placement,
    width: u32,
    height: u32,
}

impl Instances {
    pub(crate) fn new(
        planes: Vec<Vec<f32>>,
        side: usize,
        place: Placement,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            planes,
            side,
            place,
            width,
            height,
        }
    }

    pub fn plane_box(&self, area: UnitBox) -> PlaneBox {
        let crop = mask_crop(self.side, self.side, &self.place);
        let (x0, x1) = span(area.x0, area.x1, crop.x, crop.w);
        let (y0, y1) = span(area.y0, area.y1, crop.y, crop.h);
        PlaneBox { x0, y0, x1, y1 }
    }

    pub fn to_source(&self, plane: &[f32]) -> Mask {
        let width = self.width as usize;
        let height = self.height as usize;
        Mask {
            values: mask_to_source(plane, self.side, self.side, &self.place, width, height),
            width,
            height,
        }
    }
}

pub fn union<'a>(masks: impl IntoIterator<Item = &'a Vec<f32>>) -> Option<Vec<f32>> {
    masks.into_iter().fold(None, |acc, mask| match acc {
        None => Some(mask.clone()),
        Some(mut out) => {
            for (o, v) in out.iter_mut().zip(mask) {
                *o = o.max(*v);
            }
            Some(out)
        }
    })
}

fn span(lo: f32, hi: f32, offset: usize, len: usize) -> (usize, usize) {
    let start = ((lo.clamp(0.0, 1.0) * len as f32).floor() as usize).min(len - 1);
    let end = ((hi.clamp(0.0, 1.0) * len as f32).ceil() as usize).clamp(start + 1, len);
    (offset + start, offset + end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Fit;

    fn letterboxed(planes: Vec<Vec<f32>>) -> Instances {
        let place = Placement::compute(Fit::Contain, 8, 16, 8);
        Instances::new(planes, 8, place, 16, 8)
    }

    #[test]
    fn a_unit_box_lands_inside_the_letterboxed_plane() {
        let instances = letterboxed(Vec::new());
        let area = UnitBox {
            x0: 0.5,
            y0: 0.5,
            x1: 1.0,
            y1: 1.0,
        };
        assert_eq!(
            instances.plane_box(area),
            PlaneBox {
                x0: 4,
                y0: 4,
                x1: 8,
                y1: 6,
            }
        );
    }

    #[test]
    fn a_tiny_box_at_the_edge_keeps_one_plane_pixel() {
        let instances = letterboxed(Vec::new());
        let area = UnitBox {
            x0: 1.0,
            y0: 1.0,
            x1: 1.0,
            y1: 1.0,
        };
        assert_eq!(
            instances.plane_box(area),
            PlaneBox {
                x0: 7,
                y0: 5,
                x1: 8,
                y1: 6,
            }
        );
    }

    #[test]
    fn the_union_keeps_the_strongest_value_per_pixel() {
        let a = vec![0.2, 0.9, 0.0];
        let b = vec![0.7, 0.1, 0.0];
        assert_eq!(union([&a, &b]), Some(vec![0.7, 0.9, 0.0]));
        assert_eq!(union([&a]), Some(a.clone()));
        assert_eq!(union(Vec::<&Vec<f32>>::new()), None);
    }

    #[test]
    fn a_selected_plane_maps_back_to_the_source_size() {
        let plane = Vec::from_fn(64, |i| if (16..48).contains(&i) { 1.0 } else { 0.0 });
        let instances = letterboxed(vec![plane.clone()]);
        let mask = instances.to_source(&plane);
        assert_eq!((mask.width, mask.height), (16, 8));
        assert_eq!(mask.values.len(), 128);
        assert!(
            mask.values.iter().all(|v| (v - 1.0).abs() < 1e-6),
            "{mask:?}",
            mask = mask.values
        );
    }
}
