use ml::model::Head;
use ml::{PlaneBox, UnitBox, catalog};

pub const INSTANCE_GATE: f32 = 0.5;
const FACE_MATCH: f32 = 0.5;
const FACE_FALLBACK: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PersonMaskError {
    #[error("no person found at this face")]
    NoPersonAtFace,
    #[error("no people found")]
    NoPeople,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PersonTarget {
    Everyone,
    Face(UnitBox),
}

pub fn person_ids(catalog_id: &str) -> Option<&'static [usize]> {
    let spec = catalog::find(catalog_id)?.input.image()?;
    if spec.head != Head::Panoptic {
        return None;
    }
    catalog::semantic_ids("person", spec.labels?)
}

pub fn everyone(instances: &[Vec<f32>]) -> Result<Vec<f32>, PersonMaskError> {
    union(instances).ok_or(PersonMaskError::NoPeople)
}

pub fn at_face(
    instances: &[Vec<f32>],
    width: usize,
    area: PlaneBox,
) -> Result<Vec<f32>, PersonMaskError> {
    let scored: Vec<(&Vec<f32>, f32)> = instances
        .iter()
        .map(|mask| (mask, mean_inside(mask, width, area)))
        .collect();
    let matched: Vec<&Vec<f32>> = scored
        .iter()
        .filter(|(_, score)| *score >= FACE_MATCH)
        .map(|(mask, _)| *mask)
        .collect();
    if let Some(mask) = union(matched) {
        return Ok(mask);
    }
    scored
        .iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, score)| *score >= FACE_FALLBACK)
        .map(|(mask, _)| (*mask).clone())
        .ok_or(PersonMaskError::NoPersonAtFace)
}

fn union<'a>(masks: impl IntoIterator<Item = &'a Vec<f32>>) -> Option<Vec<f32>> {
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

fn mean_inside(mask: &[f32], width: usize, area: PlaneBox) -> f32 {
    let count = (area.x1 - area.x0) * (area.y1 - area.y0);
    if count == 0 {
        return 0.0;
    }
    let sum: f32 = (area.y0..area.y1)
        .filter_map(|y| mask.get(y * width + area.x0..y * width + area.x1))
        .map(|row| row.iter().sum::<f32>())
        .sum();
    sum / count as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 4;

    fn mask(on: &[usize]) -> Vec<f32> {
        Vec::from_fn(WIDTH * WIDTH, |i| if on.contains(&i) { 1.0 } else { 0.0 })
    }

    fn face(x0: usize, y0: usize, x1: usize, y1: usize) -> PlaneBox {
        PlaneBox { x0, y0, x1, y1 }
    }

    #[test]
    fn the_person_under_the_face_is_picked() {
        let left = mask(&[0, 4, 8, 12]);
        let right = mask(&[3, 7, 11, 15]);
        let out = at_face(&[left.clone(), right.clone()], WIDTH, face(3, 0, 4, 1)).unwrap();
        assert_eq!(out, right);
        let out = at_face(&[left.clone(), right], WIDTH, face(0, 0, 1, 2)).unwrap();
        assert_eq!(out, left);
    }

    #[test]
    fn a_split_person_comes_back_whole() {
        let head = mask(&[1, 5]);
        let body = mask(&[5, 9, 13]);
        let other = mask(&[3, 7]);
        let out = at_face(&[head, body, other], WIDTH, face(1, 1, 2, 2)).unwrap();
        assert_eq!(out, mask(&[1, 5, 9, 13]));
    }

    #[test]
    fn a_partly_covered_face_falls_back_to_the_best_instance() {
        let weak = mask(&[0]);
        let better = mask(&[1, 2]);
        let out = at_face(&[weak, better.clone()], WIDTH, face(0, 0, 4, 2)).unwrap();
        assert_eq!(out, mask(&[1, 2]));
        let none = at_face(&[mask(&[0])], WIDTH, face(0, 0, 4, 2));
        assert_eq!(none, Err(PersonMaskError::NoPersonAtFace));
        assert_eq!(
            at_face(&[], WIDTH, face(0, 0, 1, 1)),
            Err(PersonMaskError::NoPersonAtFace)
        );
    }

    #[test]
    fn everyone_is_the_union_of_every_instance() {
        let out = everyone(&[mask(&[0, 1]), mask(&[14, 15])]).unwrap();
        assert_eq!(out, mask(&[0, 1, 14, 15]));
        assert_eq!(everyone(&[]), Err(PersonMaskError::NoPeople));
    }

    #[test]
    fn only_panoptic_scene_models_find_people() {
        assert_eq!(person_ids("eomt_s_coco"), Some(&[0][..]));
        assert_eq!(person_ids("segformer_b2_ade"), None);
        assert_eq!(person_ids("birefnet_lite"), None);
        assert_eq!(person_ids("nope"), None);
    }
}
