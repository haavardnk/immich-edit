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
        let labels = self.classes.saturating_sub(1);
        let ids: Vec<usize> = ids.iter().copied().filter(|&c| c < labels).collect();
        if ids.is_empty() || self.mask_logits.len() < self.count() * plane {
            return out;
        }
        for (q, row) in self.class_logits.chunks_exact(self.classes).enumerate() {
            let weight = class_probability(row, &ids);
            if weight < 1e-4 {
                continue;
            }
            let mask = &self.mask_logits[q * plane..(q + 1) * plane];
            for (o, &m) in out.iter_mut().zip(mask) {
                *o += weight / (1.0 + (-m).exp());
            }
        }
        for o in &mut out {
            *o = o.min(1.0);
        }
        out
    }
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
    fn short_mask_logits_are_empty_not_a_panic() {
        let class = [0.0, SURE, 0.0, 0.0];
        let out = queries(&class, 4, &[SURE; 3], 2);
        assert_eq!(out, vec![0.0; 4]);
    }
}
