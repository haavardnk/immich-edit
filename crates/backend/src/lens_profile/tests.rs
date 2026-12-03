use super::*;

fn sony(model: &str, lens: &str, focal: f32) -> Capture {
    Capture {
        make: Some("SONY".into()),
        model: Some(model.into()),
        lens: Some(lens.into()),
        focal: Some(focal),
        aperture: Some(4.0),
        ..Capture::default()
    }
}

#[test]
fn reproject_without_exif_zeroes_coeffs_keeps_flags() {
    let lens = LensEdits {
        profile_enabled: Some(true),
        profile_lens: Some("Picked".into()),
        ca_enabled: true,
        constrain_crop: true,
        distortion_amount: 80.0,
        vignette_amount: 60.0,
        k1: 0.1,
        k2: 0.2,
        k3: 0.3,
        vk1: 0.4,
        vk2: 0.5,
        vk3: 0.6,
        ca_red_scale_x10000: 7.0,
        ca_blue_scale_x10000: 8.0,
    };
    let out = reproject_lens(lens, None);
    assert_eq!(out.profile_enabled, Some(true));
    assert_eq!(out.profile_lens, None);
    assert!(out.ca_enabled);
    assert!(out.constrain_crop);
    assert_eq!(out.distortion_amount, 80.0);
    assert_eq!(out.vignette_amount, 60.0);
    assert_eq!(out.k1, 0.0);
    assert_eq!(out.k2, 0.0);
    assert_eq!(out.k3, 0.0);
    assert_eq!(out.vk1, 0.0);
    assert_eq!(out.vk2, 0.0);
    assert_eq!(out.vk3, 0.0);
    assert_eq!(out.ca_red_scale_x10000, 0.0);
    assert_eq!(out.ca_blue_scale_x10000, 0.0);
}

#[test]
fn reproject_keeps_a_pick_that_fits_the_target() {
    let picked = "Tamron 70-180mm f/2.8 Di III VXD A056";
    let lens = LensEdits {
        profile_enabled: Some(true),
        profile_lens: Some(picked.into()),
        ..LensEdits::default()
    };
    let target = sony("ILCE-7M4", "Unknown (0)", 100.0);
    let out = reproject_lens(lens, Some(&target));
    assert_eq!(out.profile_lens.as_deref(), Some(picked));
    assert_ne!(out.k1, 0.0);
    let found = lookup(&target, Some(picked));
    assert!(found.picked);
    assert_eq!(found.lens.as_deref(), Some(picked));
}

#[test]
fn reproject_drops_a_pick_the_target_cannot_use() {
    let aps_c_only = "Tamron 70-180mm F/2.8 Di III VC VXD G2";
    assert!(lookup(&sony("ILCE-6400", "", 100.0), Some(aps_c_only)).picked);
    let lens = LensEdits {
        profile_enabled: Some(true),
        profile_lens: Some(aps_c_only.into()),
        ..LensEdits::default()
    };
    let target = sony("ILCE-7M4", "Tamron 70-180mm F2.8 Di III VXD", 100.0);
    let out = reproject_lens(lens, Some(&target));
    assert_eq!(out.profile_lens, None);
    let automatic = lookup(&target, None).edits.expect("automatic profile");
    assert_eq!(out.k1, automatic.k1);
}

#[test]
fn choices_name_the_lenses_lookup_accepts() {
    let body = sony("ILCE-7M4", "", 50.0);
    let offered = choices(&body);
    assert!(offered.iter().any(|choice| choice.adapted));
    let first = offered.first().expect("a lens choice");
    assert!(!first.adapted);
    assert!(lookup(&body, Some(&first.name)).picked);
}

#[test]
fn apply_auto_only_fills_unset_profiles() {
    let profile = ProfileLensEdits {
        k1: -0.1,
        k2: 0.02,
        k3: 0.0,
        vk1: -0.3,
        vk2: 0.0,
        vk3: 0.0,
        ca_red_scale_x10000: 40.0,
        ca_blue_scale_x10000: -40.0,
    };
    let auto = apply_auto(LensEdits::default(), Some(&profile));
    assert_eq!(auto.profile_enabled, Some(true));
    assert!(auto.constrain_crop);
    assert_eq!(auto.k1, -0.1);
    assert_eq!(auto.vk1, -0.3);
    assert!(!auto.ca_enabled);
    assert_eq!(auto.ca_red_scale_x10000, 0.0);

    for explicit in [Some(true), Some(false)] {
        let lens = LensEdits {
            profile_enabled: explicit,
            ..Default::default()
        };
        let out = apply_auto(lens, Some(&profile));
        assert_eq!(out.profile_enabled, explicit);
        assert_eq!(out.k1, 0.0);
    }

    let unmatched = apply_auto(LensEdits::default(), None);
    assert_eq!(unmatched.profile_enabled, None);
}
