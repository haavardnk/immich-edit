use ml::catalog::Part;
use ml::{PlaneBox, UnitBox};

mod compose;

pub use compose::Composite;

pub const INSIDE_SHARE: f32 = 0.5;
pub const PERSON_DILATE: usize = 2;
pub const FACE_CROP_SCALE: f32 = 1.6;
pub const FACE_REGION_SCALE: f32 = 1.25;
pub const MAX_FACES: usize = 8;
const MASK_ON: f32 = 0.5;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PartMaskError {
    #[error("no {0} found")]
    NothingFound(String),
}

impl PartMaskError {
    pub fn nothing(part: &Part) -> Self {
        Self::NothingFound(part.noun.to_owned())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PartScope {
    Everyone { faces: Vec<UnitBox> },
    Person { face: UnitBox },
}

pub fn inside_region<'a>(planes: &'a [Vec<f32>], region: &[f32]) -> Vec<&'a Vec<f32>> {
    planes
        .iter()
        .filter(|plane| share_inside_region(plane, region) >= INSIDE_SHARE)
        .collect()
}

pub fn inside_box(planes: &[Vec<f32>], side: usize, area: PlaneBox) -> Vec<&Vec<f32>> {
    planes
        .iter()
        .filter(|plane| share_inside_box(plane, side, area) >= INSIDE_SHARE)
        .collect()
}

pub fn weighted(plane: &[f32], weight: &[f32]) -> Vec<f32> {
    plane.iter().zip(weight).map(|(p, w)| p * w).collect()
}

pub fn clip_to_box(plane: &[f32], side: usize, area: PlaneBox) -> Vec<f32> {
    Vec::from_fn(plane.len(), |i| {
        let (x, y) = (i % side, i / side);
        let inside = (area.x0..area.x1).contains(&x) && (area.y0..area.y1).contains(&y);
        if inside { plane[i] } else { 0.0 }
    })
}

pub fn dilate(plane: &[f32], side: usize, radius: usize) -> Vec<f32> {
    let rows = Vec::from_fn(plane.len(), |i| {
        let (x, y) = (i % side, i / side);
        let lo = x.saturating_sub(radius);
        let hi = (x + radius + 1).min(side);
        plane[y * side + lo..y * side + hi]
            .iter()
            .copied()
            .fold(0.0, f32::max)
    });
    let height = plane.len() / side.max(1);
    Vec::from_fn(plane.len(), |i| {
        let (x, y) = (i % side, i / side);
        let lo = y.saturating_sub(radius);
        let hi = (y + radius + 1).min(height);
        (lo..hi).map(|r| rows[r * side + x]).fold(0.0, f32::max)
    })
}

fn share_inside_region(mask: &[f32], region: &[f32]) -> f32 {
    let total: f32 = mask.iter().sum();
    if total <= 0.0 {
        return 0.0;
    }
    let inside: f32 = mask.iter().zip(region).map(|(m, r)| m.min(*r)).sum();
    inside / total
}

fn share_inside_box(mask: &[f32], side: usize, area: PlaneBox) -> f32 {
    let total: f32 = mask.iter().sum();
    if total <= 0.0 {
        return 0.0;
    }
    let inside: f32 = (area.y0..area.y1)
        .filter_map(|y| mask.get(y * side + area.x0..y * side + area.x1))
        .map(|row| row.iter().sum::<f32>())
        .sum();
    inside / total
}

pub fn widen(area: UnitBox, factor: f32) -> UnitBox {
    let cx = (area.x0 + area.x1) / 2.0;
    let cy = (area.y0 + area.y1) / 2.0;
    let half_w = (area.x1 - area.x0).abs() * factor / 2.0;
    let half_h = (area.y1 - area.y0).abs() * factor / 2.0;
    UnitBox {
        x0: (cx - half_w).max(0.0),
        y0: (cy - half_h).max(0.0),
        x1: (cx + half_w).min(1.0),
        y1: (cy + half_h).min(1.0),
    }
}

pub fn largest_faces(mut faces: Vec<UnitBox>, cap: usize) -> Vec<UnitBox> {
    faces.sort_by(|a, b| area(b).total_cmp(&area(a)));
    faces.truncate(cap);
    faces
}

fn area(face: &UnitBox) -> f32 {
    (face.x1 - face.x0).abs() * (face.y1 - face.y0).abs()
}

pub fn mask_box(plane: &[f32], side: usize) -> Option<UnitBox> {
    let mut lo = (side, side);
    let mut hi = (0, 0);
    for (i, _) in plane.iter().enumerate().filter(|(_, v)| **v > MASK_ON) {
        let (x, y) = (i % side, i / side);
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x + 1), hi.1.max(y + 1));
    }
    if hi.0 <= lo.0 {
        return None;
    }
    let unit = |v: usize| v as f32 / side as f32;
    Some(UnitBox {
        x0: unit(lo.0),
        y0: unit(lo.1),
        x1: unit(hi.0),
        y1: unit(hi.1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: usize = 4;

    fn mask(on: &[usize]) -> Vec<f32> {
        Vec::from_fn(SIDE * SIDE, |i| if on.contains(&i) { 1.0 } else { 0.0 })
    }

    fn unit(x0: f32, y0: f32, x1: f32, y1: f32) -> UnitBox {
        UnitBox { x0, y0, x1, y1 }
    }

    #[test]
    fn only_instances_mostly_inside_the_person_are_kept() {
        let person = mask(&[0, 1, 4, 5, 8, 9]);
        let own_hand = mask(&[8, 9, 12]);
        let neighbours_hand = mask(&[2, 3, 6]);
        let straddling = mask(&[5, 6]);
        let planes = vec![own_hand.clone(), neighbours_hand, straddling.clone()];
        let kept = inside_region(&planes, &person);
        assert_eq!(kept, [&own_hand, &straddling]);
        assert!(inside_region(&[mask(&[])], &person).is_empty());
    }

    #[test]
    fn an_instance_spanning_two_people_keeps_only_the_chosen_one() {
        let person = mask(&[0, 1, 4, 5, 8, 9]);
        let spanning = mask(&[4, 5, 6, 7, 8, 9]);
        let kept = inside_region(std::slice::from_ref(&spanning), &person);
        assert_eq!(kept, [&spanning]);
        let clipped = weighted(kept[0], &dilate(&person, SIDE, 0));
        assert_eq!(clipped, mask(&[4, 5, 8, 9]));
    }

    #[test]
    fn dilation_grows_by_the_radius_in_both_directions() {
        assert_eq!(
            dilate(&mask(&[5]), SIDE, 1),
            mask(&[0, 1, 2, 4, 5, 6, 8, 9, 10])
        );
        assert_eq!(dilate(&mask(&[5]), SIDE, 0), mask(&[5]));
        assert_eq!(dilate(&mask(&[0]), SIDE, 1), mask(&[0, 1, 4, 5]));
    }

    #[test]
    fn clipping_to_a_box_drops_everything_outside() {
        let area = PlaneBox {
            x0: 1,
            y0: 0,
            x1: 3,
            y1: 2,
        };
        assert_eq!(
            clip_to_box(&mask(&[0, 1, 5, 6, 7, 10]), SIDE, area),
            mask(&[1, 5, 6])
        );
    }

    #[test]
    fn instances_inside_a_face_box_are_kept() {
        let left_eye = mask(&[5]);
        let far_eye = mask(&[7, 11]);
        let planes = vec![left_eye.clone(), far_eye];
        let face = PlaneBox {
            x0: 0,
            y0: 0,
            x1: 2,
            y1: 2,
        };
        assert_eq!(inside_box(&planes, SIDE, face), [&left_eye]);
    }

    #[test]
    fn widening_keeps_the_centre_and_the_frame() {
        let wide = widen(unit(0.4, 0.4, 0.6, 0.5), 2.0);
        assert!((wide.x0 - 0.3).abs() < 1e-6 && (wide.x1 - 0.7).abs() < 1e-6);
        assert!((wide.y0 - 0.35).abs() < 1e-6 && (wide.y1 - 0.55).abs() < 1e-6);
        assert_eq!(widen(unit(0.0, 0.9, 0.2, 1.0), 2.0).y1, 1.0);
        assert_eq!(widen(unit(0.0, 0.9, 0.2, 1.0), 2.0).x0, 0.0);
    }

    #[test]
    fn the_largest_faces_are_kept_up_to_the_cap() {
        let small = unit(0.0, 0.0, 0.1, 0.1);
        let big = unit(0.5, 0.5, 0.9, 0.9);
        let mid = unit(0.2, 0.2, 0.4, 0.4);
        assert_eq!(largest_faces(vec![small, big, mid], 2), [big, mid]);
        assert!(largest_faces(Vec::new(), MAX_FACES).is_empty());
    }

    #[test]
    fn a_mask_box_bounds_the_hot_pixels() {
        assert_eq!(
            mask_box(&mask(&[5, 10]), SIDE),
            Some(unit(0.25, 0.25, 0.75, 0.75))
        );
        assert_eq!(mask_box(&mask(&[]), SIDE), None);
    }

    #[test]
    fn nothing_found_reads_naturally_for_every_part() {
        let lips = ml::catalog::part("lips").unwrap();
        assert_eq!(PartMaskError::nothing(lips).to_string(), "no lips found");
        let face_skin = ml::catalog::part("face_skin").unwrap();
        assert_eq!(
            PartMaskError::nothing(face_skin).to_string(),
            "no face skin found"
        );
        let clothing = ml::catalog::part("clothing").unwrap();
        assert_eq!(
            PartMaskError::nothing(clothing).to_string(),
            "no clothing found"
        );
        let upper = ml::catalog::part("upper_clothing").unwrap();
        assert_eq!(
            PartMaskError::nothing(upper).to_string(),
            "no upper body clothing found"
        );
        let lower = ml::catalog::part("lower_clothing").unwrap();
        assert_eq!(
            PartMaskError::nothing(lower).to_string(),
            "no lower body clothing found"
        );
    }
}
