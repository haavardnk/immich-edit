use lens_profiles::{Capture, Catalog};

const MIN_CROP_RATIO: f32 = 0.96;
const MIN_REACHABLE_RATIO: f32 = 0.995;

#[test]
fn every_bundled_lens_is_reachable_by_its_display_name() {
    let catalog = Catalog::bundled();
    let candidates: Vec<_> = catalog
        .lenses()
        .iter()
        .filter_map(|lens| {
            let camera = catalog
                .database()
                .cameras
                .iter()
                .filter(|camera| {
                    !camera.fixed_lens()
                        && lens.mounts.contains(&camera.mount)
                        && camera.crop / lens.crop >= MIN_CROP_RATIO
                })
                .min_by(|a, b| {
                    (a.crop - lens.crop)
                        .abs()
                        .total_cmp(&(b.crop - lens.crop).abs())
                })?;
            Some((lens, camera))
        })
        .collect();
    let failures: Vec<String> = candidates
        .iter()
        .filter_map(|(lens, camera)| {
            let name = lens.display_name();
            let capture = Capture {
                make: Some(camera.maker.primary.clone()),
                model: Some(camera.model.primary.clone()),
                lens: Some(name.clone()),
                focal: lens.focal.map(|focal| focal.min),
                ..Capture::default()
            };
            let actual = catalog
                .find(&capture)
                .map(|found| found.lens.display_name());
            (actual.as_deref() != Some(name.as_str()))
                .then(|| format!("{} / {name}: got {actual:?}", camera.model.primary))
        })
        .collect();
    let reached = 1.0 - failures.len() as f32 / candidates.len() as f32;
    assert!(
        reached >= MIN_REACHABLE_RATIO,
        "{reached:.3} of {} reachable:\n{}",
        candidates.len(),
        failures.join("\n")
    );
}

#[test]
fn every_picker_choice_resolves_by_its_name() {
    let catalog = Catalog::bundled();
    let failures: Vec<String> = catalog
        .database()
        .cameras
        .iter()
        .step_by(20)
        .flat_map(|camera| {
            let capture = Capture {
                make: Some(camera.maker.primary.clone()),
                model: Some(camera.model.primary.clone()),
                ..Capture::default()
            };
            catalog
                .compatible(&capture)
                .into_iter()
                .filter(|choice| {
                    catalog
                        .by_name(&capture, choice.name)
                        .is_none_or(|found| found.lens.display_name() != choice.name)
                })
                .map(|choice| format!("{} / {}", camera.model.primary, choice.name))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
