pub struct Queries<'a> {
    pub class_logits: &'a [f32],
    pub classes: usize,
    pub mask_logits: &'a [f32],
    pub side: usize,
}

impl Queries<'_> {
    pub fn count(&self) -> usize {
        self.class_logits.len() / self.classes.max(1)
    }

    pub fn class_map(&self, ids: &[usize]) -> Vec<f32> {
        let plane = self.side * self.side;
        let mut out = vec![0.0f32; plane];
        let Some(ids) = self.usable_ids(ids) else {
            return out;
        };
        for (q, row) in self.class_logits.chunks_exact(self.classes).enumerate() {
            let weight = class_probability(row, &ids);
            if weight < 1e-4 {
                continue;
            }
            let mask = &self.mask_logits[q * plane..(q + 1) * plane];
            for (o, &m) in out.iter_mut().zip(mask) {
                *o += weight * sigmoid(m);
            }
        }
        for o in &mut out {
            *o = o.min(1.0);
        }
        out
    }

    pub fn instances(&self, ids: &[usize], gate: f32) -> Vec<Vec<f32>> {
        let Some(ids) = self.usable_ids(ids) else {
            return Vec::new();
        };
        let plane = self.side * self.side;
        self.class_logits
            .chunks_exact(self.classes)
            .zip(self.mask_logits.chunks_exact(plane))
            .filter(|(row, mask)| class_probability(row, &ids) >= gate && covers_any(mask))
            .map(|(_, mask)| mask.iter().map(|&m| sigmoid(m)).collect())
            .collect()
    }

    fn usable_ids(&self, ids: &[usize]) -> Option<Vec<usize>> {
        let plane = self.side * self.side;
        let labels = self.classes.saturating_sub(1);
        let ids: Vec<usize> = ids.iter().copied().filter(|&c| c < labels).collect();
        let complete = plane > 0 && self.mask_logits.len() >= self.count() * plane;
        (complete && !ids.is_empty()).then_some(ids)
    }
}

fn sigmoid(logit: f32) -> f32 {
    1.0 / (1.0 + (-logit).exp())
}

fn covers_any(mask_logits: &[f32]) -> bool {
    mask_logits.iter().any(|&m| m > 0.0)
}

fn class_probability(row: &[f32], ids: &[usize]) -> f32 {
    let max = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let sum: f32 = row.iter().map(|&v| (v - max).exp()).sum();
    let picked: f32 = ids.iter().map(|&c| (row[c] - max).exp()).sum();
    picked / sum.max(1e-12)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURE: f32 = 20.0;

    fn queries(class_logits: &[f32], classes: usize, mask_logits: &[f32], side: usize) -> Vec<f32> {
        let q = Queries {
            class_logits,
            classes,
            mask_logits,
            side,
        };
        q.class_map(&[1])
    }

    #[test]
    fn a_sure_query_paints_its_mask_for_its_class() {
        let class = [0.0, SURE, 0.0, 0.0];
        let mask = [SURE, -SURE, SURE, -SURE];
        let out = queries(&class, 4, &mask, 2);
        assert!(out[0] > 0.99 && out[2] > 0.99);
        assert!(out[1] < 0.01 && out[3] < 0.01);
    }

    #[test]
    fn other_classes_and_no_object_contribute_nothing() {
        let class = [SURE, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, SURE];
        let mask = [SURE; 8];
        let out = queries(&class, 4, &mask, 2);
        assert!(out.iter().all(|v| *v < 0.01), "{out:?}");
    }

    #[test]
    fn a_class_set_sums_its_ids_and_clamps_to_one() {
        let class = [0.0, SURE, 0.0, 0.0, 0.0, 0.0, SURE, 0.0];
        let mask = [SURE; 8];
        let q = Queries {
            class_logits: &class,
            classes: 4,
            mask_logits: &mask,
            side: 2,
        };
        assert!(q.class_map(&[1]).iter().all(|v| (v - 1.0).abs() < 0.01));
        assert!(q.class_map(&[1, 2]).iter().all(|v| *v <= 1.0));
        assert!(q.class_map(&[2]).iter().all(|v| (v - 1.0).abs() < 0.01));
    }

    #[test]
    fn no_object_and_unknown_ids_are_ignored_not_a_panic() {
        let class = [0.0, 0.0, 0.0, SURE];
        let mask = [SURE; 4];
        let q = Queries {
            class_logits: &class,
            classes: 4,
            mask_logits: &mask,
            side: 2,
        };
        assert!(q.class_map(&[3, 99]).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn two_people_come_back_as_two_instances() {
        let class = [SURE, 0.0, 0.0, SURE, 0.0, 0.0];
        let mask = [SURE, -SURE, SURE, -SURE, -SURE, SURE, -SURE, SURE];
        let q = Queries {
            class_logits: &class,
            classes: 3,
            mask_logits: &mask,
            side: 2,
        };
        let people = q.instances(&[0], 0.5);
        assert_eq!(people.len(), 2);
        assert!(people[0][0] > 0.99 && people[0][2] > 0.99);
        assert!(people[0][1] < 0.01 && people[0][3] < 0.01);
        assert!(people[1][1] > 0.99 && people[1][3] > 0.99);
        assert!(people[1][0] < 0.01 && people[1][2] < 0.01);
    }

    #[test]
    fn other_classes_unsure_and_empty_queries_are_not_instances() {
        let other = [0.0, SURE, 0.0, 0.0];
        let unsure = [0.0, 0.0, 0.0, 0.0];
        let no_object = [0.0, 0.0, 0.0, SURE];
        let empty_person = [SURE, 0.0, 0.0, 0.0];
        let class = [other, unsure, no_object, empty_person];
        let mask = [[SURE; 4], [SURE; 4], [SURE; 4], [-SURE; 4]];
        let q = Queries {
            class_logits: class.as_flattened(),
            classes: 4,
            mask_logits: mask.as_flattened(),
            side: 2,
        };
        assert!(q.instances(&[0], 0.5).is_empty());
        assert_eq!(q.instances(&[1], 0.5).len(), 1);
        assert!(q.instances(&[3], 0.5).is_empty());
        assert_eq!(q.instances(&[0], 0.2).len(), 1);
    }

    #[test]
    fn instances_of_short_or_empty_outputs_are_empty_not_a_panic() {
        let class = [SURE, 0.0, 0.0];
        let q = Queries {
            class_logits: &class,
            classes: 3,
            mask_logits: &[SURE; 3],
            side: 2,
        };
        assert!(q.instances(&[0], 0.5).is_empty());
        let q = Queries {
            class_logits: &class,
            classes: 3,
            mask_logits: &[],
            side: 0,
        };
        assert!(q.instances(&[0], 0.5).is_empty());
    }

    #[test]
    fn short_mask_logits_are_empty_not_a_panic() {
        let class = [0.0, SURE, 0.0, 0.0];
        let out = queries(&class, 4, &[SURE; 3], 2);
        assert_eq!(out, vec![0.0; 4]);
    }
}
