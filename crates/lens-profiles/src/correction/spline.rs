use crate::model::Calibration;

pub(super) fn blend<M>(calibrations: &[Calibration<M>], focal: f32) -> Vec<(f64, &Calibration<M>)> {
    let mut ordered: Vec<&Calibration<M>> = calibrations.iter().collect();
    ordered.sort_by(|a, b| a.focal.total_cmp(&b.focal));
    ordered.dedup_by(|a, b| a.focal == b.focal);
    let focals: Vec<f32> = ordered
        .iter()
        .map(|calibration| calibration.focal)
        .collect();
    weights(&focals, focal)
        .into_iter()
        .map(|(index, weight)| (weight, ordered[index]))
        .collect()
}

fn weights(focals: &[f32], focal: f32) -> Vec<(usize, f64)> {
    let above = focals.partition_point(|candidate| *candidate < focal);
    if focals.get(above) == Some(&focal) {
        return vec![(above, 1.0)];
    }
    let Some(below) = above.checked_sub(1) else {
        return if focals.is_empty() {
            Vec::new()
        } else {
            vec![(0, 1.0)]
        };
    };
    if above == focals.len() {
        return vec![(below, 1.0)];
    }
    let t = f64::from((focal - focals[below]) / (focals[above] - focals[below]));
    let t2 = t * t;
    let t3 = t2 * t;
    let start_value = 2.0 * t3 - 3.0 * t2 + 1.0;
    let start_slope = t3 - 2.0 * t2 + t;
    let end_value = 3.0 * t2 - 2.0 * t3;
    let end_slope = t3 - t2;
    let mut weights = vec![0.0; focals.len()];
    let mut add = |index: usize, weight: f64| weights[index] += weight;
    add(below, start_value);
    add(above, end_value);
    match below.checked_sub(1) {
        Some(before) => {
            add(before, -start_slope / 2.0);
            add(above, start_slope / 2.0);
        }
        None => {
            add(below, -start_slope);
            add(above, start_slope);
        }
    }
    match (above + 1 < focals.len()).then_some(above + 1) {
        Some(after) => {
            add(below, -end_slope / 2.0);
            add(after, end_slope / 2.0);
        }
        None => {
            add(below, -end_slope);
            add(above, end_slope);
        }
    }
    weights
        .into_iter()
        .enumerate()
        .filter(|(_, weight)| *weight != 0.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluate(focals: &[f32], values: &[f64], focal: f32) -> f64 {
        weights(focals, focal)
            .into_iter()
            .map(|(index, weight)| weight * values[index])
            .sum()
    }

    #[test]
    fn exact_and_outside_focals_take_the_nearest_calibration() {
        let focals = [24.0, 35.0, 70.0];
        let values = [1.0, 2.0, 5.0];
        assert_eq!(evaluate(&focals, &values, 35.0), 2.0);
        assert_eq!(evaluate(&focals, &values, 10.0), 1.0);
        assert_eq!(evaluate(&focals, &values, 200.0), 5.0);
        assert!(weights(&[], 50.0).is_empty());
    }

    #[test]
    fn weights_sum_to_one_and_reproduce_lines() {
        let focals = [10.0, 20.0, 30.0, 40.0];
        let line = [1.0, 2.0, 3.0, 4.0];
        for focal in [11.0, 15.0, 25.0, 38.0] {
            let total: f64 = weights(&focals, focal).iter().map(|(_, w)| w).sum();
            assert!((total - 1.0).abs() < 1e-12, "{focal}: {total}");
            let value = evaluate(&focals, &line, focal);
            assert!(
                (value - f64::from(focal) / 10.0).abs() < 1e-6,
                "{focal}: {value}"
            );
        }
    }

    #[test]
    fn interior_spans_use_catmull_rom_tangents() {
        let focals = [0.0, 1.0, 2.0, 3.0];
        let values = [0.0, 1.0, 4.0, 9.0];
        assert!((evaluate(&focals, &values, 1.5) - 2.25).abs() < 1e-12);
        let edge = 0.5 + 2.0 + 0.125 * 3.0 - 0.125 * 4.0;
        assert!((evaluate(&focals[1..], &values[1..], 1.5) - edge).abs() < 1e-12);
    }
}
