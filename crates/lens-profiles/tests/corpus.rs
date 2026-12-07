use std::collections::HashSet;

use lens_profiles::{Capture, Catalog, Setting};

const SONY_FF: (&str, &str) = ("SONY", "ILCE-7M4");
const SONY_APSC: (&str, &str) = ("SONY", "ILCE-6400");
const SONY_RX100: (&str, &str) = ("SONY", "DSC-RX100");
const CANON_RF: (&str, &str) = ("Canon", "Canon EOS R5");
const CANON_FF: (&str, &str) = ("Canon", "Canon EOS 5D Mark IV");
const CANON_APSC: (&str, &str) = ("Canon", "Canon EOS 90D");
const NIKON_Z: (&str, &str) = ("NIKON CORPORATION", "NIKON Z 6_2");
const FUJI_X: (&str, &str) = ("FUJIFILM", "X-T4");
const CANON_M: (&str, &str) = ("Canon", "Canon EOS M50");
const OLYMPUS: (&str, &str) = ("OLYMPUS CORPORATION", "E-M1MarkII");
const PANASONIC: (&str, &str) = ("Panasonic", "DC-G9");
const MIN_CROP_RATIO: f32 = 0.96;
const G2_FULL_FRAME: &str = "Tamron 70-180mm F2.8 A065 Z/E";

const CORPUS: &[((&str, &str), &str, Option<&str>)] = &[
    (
        SONY_FF,
        "Tamron 70-180mm F2.8 Di III VXD",
        Some("E 70-180mm F2.8 A056"),
    ),
    (
        SONY_FF,
        "Tamron 70-180mm F2.8 Di III VXD G2 or Viltrox lens",
        Some("Tamron 70-180mm F2.8 A065 Z/E"),
    ),
    (
        SONY_APSC,
        "Tamron 70-180mm F2.8 Di III VXD G2 or Viltrox lens",
        Some("E 70-180mm F2.8 A065"),
    ),
    (
        SONY_APSC,
        "Tamron 70-180mm F2.8 Di III VXD",
        Some("E 70-180mm F2.8 A056"),
    ),
    (
        SONY_FF,
        "Tamron 28-75mm F2.8 Di III VXD G2",
        Some("Tamron E 28-75mm F/2.8 Di III VXD G2 A063Z"),
    ),
    (
        SONY_FF,
        "Tamron 28-75mm F2.8 Di III RXD",
        Some("E 28-75mm F2.8-2.8"),
    ),
    (
        SONY_FF,
        "Tamron 35-150mm F2-F2.8 Di III VXD",
        Some("Tamron E 35-150mm f/2-2.8 2.0-2.8 Di III VXD A058Z"),
    ),
    (
        SONY_FF,
        "Sigma 85mm F1.4 DG DN | A",
        Some("85mm F1.4 DG DN | Art 020"),
    ),
    (
        SONY_FF,
        "Sigma 28-70mm F2.8 DG DN | C",
        Some("28-70mm F2.8 DG DN | Contemporary 021"),
    ),
    (
        SONY_FF,
        "Sigma 24-70mm F2.8 DG DN II | A",
        Some("24-70mm F2.8 DG DN II | Art 024"),
    ),
    (
        SONY_FF,
        "Sigma 24mm F1.4 DG HSM | A + MC-11",
        Some("Sigma 24mm f/1.4 DG HSM | [A] Art 015"),
    ),
    (
        SONY_FF,
        "Sigma 150-600mm F5-6.3 DG OS HSM | S + MC-11",
        None,
    ),
    (
        CANON_FF,
        "Sigma 85mm f/1.4 DG HSM | A",
        Some("Sigma 85mm F1.4 DG HSM | A Art 016"),
    ),
    (CANON_FF, "Sigma 50mm f/2.8 EX", None),
    (SONY_FF, "Zeiss Batis 25mm F2", Some("E 25mm f/2")),
    (SONY_FF, "Zeiss Batis 18mm F2.8", Some("Zeiss Batis 2.8/18")),
    (SONY_FF, "Zeiss Loxia 21mm F2.8", Some("E 21mm F2.8")),
    (SONY_APSC, "Zeiss Touit 12mm F2.8", Some("Touit 2.8/12")),
    (
        SONY_FF,
        "Samyang AF 35mm F1.8",
        Some("Samyang AF 35mm f/1.8"),
    ),
    (SONY_FF, "Samyang AF 35mm F1.4", None),
    (
        SONY_FF,
        "Viltrox 16mm F1.8 FE",
        Some("Viltrox 16mm F1.8 FE"),
    ),
    (
        SONY_APSC,
        "Viltrox 23mm F1.4 E",
        Some("Viltrox 23mm F1.4 E"),
    ),
    (
        SONY_FF,
        "Voigtlander NOKTON 28mm F1.5 Aspherical",
        Some("Voigtlander Nokton 28mm F1.5 Aspherical"),
    ),
    (
        SONY_FF,
        "Sony FE 85mm F1.8 or Viltrox PFU RBMH 85mm F1.8",
        None,
    ),
    (
        SONY_FF,
        "Sony FE 100-400mm F4.5 GM OSS",
        Some("FE 100-400mm f/4.5-5.6 GM OSS"),
    ),
    (
        SONY_FF,
        "Sony FE 70-200mm F2.8 GM OSS + 2X Teleconverter",
        None,
    ),
    (SONY_FF, "Sony E 35mm F1.8 OSS", None),
    (SONY_APSC, "Sony E 35mm F1.8 OSS", Some("E 35mm f/1.8 OSS")),
    (
        CANON_RF,
        "Canon RF 24-70mm F2.8L IS USM",
        Some("Canon RF 24-70mm F2.8L IS USM"),
    ),
    (
        CANON_RF,
        "Canon RF 10-20mm F4 L IS STM",
        Some("Canon RF 10-20mm f/4L IS STM"),
    ),
    (
        CANON_RF,
        "RF24-70mm F2.8 L IS USM",
        Some("Canon RF 24-70mm F2.8L IS USM"),
    ),
    (CANON_M, "EF-M18-150mm f/3.5-6.3 IS STM", None),
    (
        CANON_M,
        "EF-M18-55mm f/3.5-5.6 IS STM",
        Some("Canon EF-M 18-55mm f/3.5-5.6 IS STM"),
    ),
    (CANON_RF, "Canon RF 70-200mm F2.8 L IS USM Z", None),
    (CANON_RF, "Canon RF 70-200mm F2.8 L IS USM Z + RF2x", None),
    (FUJI_X, "Viltrox AF 23mm F1.4 XF", Some("23mmF1.4XM")),
    (CANON_FF, "Canon EF 300mm f/4L", None),
    (CANON_FF, "Canon EF 300mm f/2.8L USM", None),
    (
        CANON_FF,
        "Canon EF 70-200mm f/4L USM",
        Some("Canon EF 70-200mm f/4L USM"),
    ),
    (
        CANON_APSC,
        "Canon EF 70-300mm f/4-5.6 IS USM",
        Some("Canon EF 70-300mm f/4-5.6 IS USM"),
    ),
    (
        CANON_FF,
        "Tamron SP 90mm f/2.8 Di VC USD 1:1 Macro (F017)",
        None,
    ),
    (
        CANON_FF,
        "Tamron SP 24-70mm f/2.8 Di VC USD G2 (A032)",
        Some("Tamron SP 24-70mm F/2.8 Di VC USD G2 (A032)"),
    ),
    (
        NIKON_Z,
        "Nikkor Z 24-70mm f/4 S",
        Some("Nikkor Z 24-70mm f/4 S"),
    ),
    (FUJI_X, "XF35mmF1.4 R", Some("XF35mmF1.4 R")),
    (
        OLYMPUS,
        "OLYMPUS M.12-40mm F2.8",
        Some("Olympus M.Zuiko Digital ED 12-40mm f/2.8 Pro"),
    ),
    (
        OLYMPUS,
        "Olympus M.Zuiko Digital ED 40-150mm F4.0 Pro",
        None,
    ),
    (
        OLYMPUS,
        "Leica DG Summilux 25mm F1.4 Asph.",
        Some("Leica DG Summilux 25mm f/1.4 Asph."),
    ),
    (
        PANASONIC,
        "LEICA DG SUMMILUX 25/F1.4",
        Some("Leica DG Summilux 25mm f/1.4 Asph."),
    ),
    (
        PANASONIC,
        "LUMIX G VARIO 12-60/F3.5-5.6",
        Some("Lumix G Vario 12-60mm f/3.5-5.6 Asph. Power OIS"),
    ),
];

fn first_focal(lens: &str) -> Option<f32> {
    let first = lens.split(" or ").next()?;
    let end = first.find("mm")?;
    let digits: String = first[..end]
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    digits.chars().rev().collect::<String>().parse().ok()
}

fn shot(
    (make, model): (&str, &str),
    lens: &str,
    focal: Option<f32>,
    aperture: Option<f32>,
) -> Capture {
    Capture {
        make: Some(make.into()),
        model: Some(model.into()),
        lens: Some(lens.into()),
        focal,
        aperture,
        ..Capture::default()
    }
}

fn body(body: (&str, &str)) -> Capture {
    Capture {
        make: Some(body.0.into()),
        model: Some(body.1.into()),
        ..Capture::default()
    }
}

fn found_model(capture: &Capture) -> Option<String> {
    Catalog::bundled()
        .find(capture)
        .map(|found| found.lens.model.primary.clone())
}

#[test]
fn corpus_matches_expected_profiles() {
    let catalog = Catalog::bundled();
    let failures: Vec<String> = CORPUS
        .iter()
        .filter_map(|&(body, lens, expected)| {
            let found = catalog.find(&shot(body, lens, first_focal(lens), None));
            let actual = found
                .as_ref()
                .map(|found| found.lens.model.primary.as_str());
            let crop_ok = found.as_ref().is_none_or(|found| {
                found
                    .crop
                    .is_some_and(|crop| crop / found.lens.crop >= MIN_CROP_RATIO)
            });
            (actual != expected || !crop_ok)
                .then(|| format!("{} / {lens}: expected {expected:?}, got {actual:?}", body.1))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn alternatives_must_agree_after_the_shot_narrows_them() {
    let sigma_or_tamron = "Sigma 18-35mm f/1.8 DC HSM | A or Tamron 18-200mm f/3.5-6.3 Di II VC";
    let sigma = Some("Sigma 18-35mm f/1.8 DC HSM [A]");
    let tamron = Some("Tamron 18-200mm f/3.5-6.3 Di II VC");
    for (focal, aperture, expected) in [
        (24.0, None, None),
        (24.0, Some(2.0), sigma),
        (150.0, None, tamron),
    ] {
        assert_eq!(
            found_model(&shot(CANON_APSC, sigma_or_tamron, Some(focal), aperture)).as_deref(),
            expected,
            "{focal}mm {aperture:?}"
        );
    }
}

#[test]
fn crop_mode_selects_aps_c_calibrations_on_full_frame_bodies() {
    let e35 = "Sony E 35mm F1.8 OSS";
    let g2 = "Tamron 70-180mm F2.8 Di III VXD G2";
    let f017 = "Tamron SP 90mm f/2.8 Di VC USD 1:1 Macro (F017)";
    for (body, lens, focal, focal_35, expected, crop) in [
        (SONY_FF, e35, 35.0, None, None, None),
        (
            SONY_FF,
            e35,
            35.0,
            Some(52.0),
            Some("E 35mm f/1.8 OSS"),
            Some(52.0 / 35.0),
        ),
        (SONY_FF, g2, 70.0, None, Some(G2_FULL_FRAME), Some(1.0)),
        (
            SONY_FF,
            g2,
            70.0,
            Some(70.0),
            Some(G2_FULL_FRAME),
            Some(1.0),
        ),
        (
            SONY_FF,
            g2,
            70.0,
            Some(105.0),
            Some("E 70-180mm F2.8 A065"),
            Some(1.5),
        ),
        (CANON_FF, f017, 90.0, Some(90.0), None, None),
    ] {
        let capture = Capture {
            focal_35,
            ..shot(body, lens, Some(focal), None)
        };
        let found = Catalog::bundled().find(&capture);
        let actual = found
            .as_ref()
            .map(|found| found.lens.model.primary.as_str());
        assert_eq!(actual, expected, "{lens} at {focal_35:?}");
        if let Some(found) = found {
            assert_eq!(found.crop, crop, "{lens} at {focal_35:?}");
        }
    }
}

#[test]
fn crop_mode_never_changes_an_aps_c_body() {
    let lens = "Canon EF 70-300mm f/4-5.6 IS USM";
    let capture = Capture {
        focal_35: Some(70.0 * 2.4),
        ..shot(CANON_APSC, lens, Some(70.0), None)
    };
    let found = Catalog::bundled().find(&capture).expect("EF 70-300mm");
    let body_crop = Catalog::bundled()
        .find(&shot(CANON_APSC, lens, Some(70.0), None))
        .and_then(|found| found.crop);
    assert_eq!(found.crop, body_crop);
    assert!(body_crop.is_some_and(|crop| (crop - 1.6).abs() < 0.05));
}

#[test]
fn raw_lens_name_backs_up_an_unknown_or_ambiguous_immich_name() {
    for immich in [
        None,
        Some("Unknown (0)"),
        Some("Tamron 70-180mm F2.8 Di III VXD or Viltrox lens"),
        Some("Lens 42"),
    ] {
        let capture = Capture {
            lens: immich.map(str::to_string),
            raw_lens: Some("E 70-180mm F2.8 A056".into()),
            focal: Some(70.0),
            ..body(SONY_FF)
        };
        assert_eq!(
            found_model(&capture).as_deref(),
            Some("E 70-180mm F2.8 A056"),
            "{immich:?}"
        );
    }
}

#[test]
fn subject_distance_reaches_vignetting() {
    let lens = Catalog::bundled()
        .lenses()
        .iter()
        .find(|lens| {
            let mut distances: Vec<f32> = lens.vignetting.iter().map(|v| v.distance).collect();
            distances.sort_by(f32::total_cmp);
            distances.dedup();
            distances.len() > 1
        })
        .expect("a lens with vignetting at several distances");
    let calibration = &lens.vignetting[0];
    let nearest = lens
        .vignetting
        .iter()
        .map(|v| v.distance)
        .fold(f32::MAX, f32::min);
    let at = |distance: Option<f32>| {
        lens.corrections(&Setting {
            focal: calibration.focal,
            aperture: Some(calibration.aperture),
            distance,
            crop: None,
        })
        .vignetting
    };
    assert_ne!(at(Some(nearest)), at(None), "{}", lens.model.primary);
}

#[test]
fn lenses_carry_their_guessed_focal_ranges() {
    let lens = Catalog::bundled()
        .lenses()
        .iter()
        .find(|lens| lens.model.primary == "E 70-180mm F2.8 A056")
        .expect("bundled Tamron 70-180mm");
    let focal = lens.focal.expect("focal range");
    assert_eq!((focal.min, focal.max), (70.0, 180.0));
}

#[test]
fn lookup_survives_non_ascii_and_missing_cameras() {
    for lens in [
        "Voigtländer NOKTON 40mm F1.2 Aspherical",
        "МС Гелиос-44М-4 58мм 1:2",
        "Fujifilm XF 100-400mm f/4.5-5.6 + 1.4× conv.",
        "ＦＥ　２４ｍｍ",
    ] {
        found_model(&shot(SONY_FF, lens, Some(50.0), Some(2.0)));
    }
    let without_camera = Capture {
        lens: Some("Sigma 85mm F1.4 DG DN | A".into()),
        focal: Some(85.0),
        ..Capture::default()
    };
    assert_eq!(
        found_model(&without_camera).as_deref(),
        Some("85mm F1.4 DG DN | Art 020")
    );
}

#[test]
fn unknown_lens_on_fixed_lens_camera_uses_built_in_profile() {
    for lens in [None, Some(""), Some("Unknown (0)"), Some("----")] {
        let found = Catalog::bundled()
            .find(&Capture {
                lens: lens.map(str::to_string),
                ..body(SONY_RX100)
            })
            .expect("built-in lens profile");
        assert!(found.lens.built_in());
    }
    assert!(found_model(&shot(SONY_FF, "Unknown (0)", None, None)).is_none());
}

#[test]
fn picker_offers_native_then_adapted_lenses_that_cover_the_sensor() {
    let choices = Catalog::bundled().compatible(&body(SONY_FF));
    let a056 = choices
        .iter()
        .find(|choice| choice.lens.model.primary == "E 70-180mm F2.8 A056")
        .expect("Tamron A056 offered");
    assert!(!a056.adapted);
    assert!(
        choices
            .iter()
            .any(|choice| choice.adapted && choice.lens.mounts.iter().any(|m| m == "Canon EF"))
    );
    assert!(
        choices
            .iter()
            .all(|choice| choice.lens.model.primary != "E 70-180mm F2.8 A065")
    );
    assert!(choices.iter().all(|choice| !choice.lens.built_in()));
    let first_adapted = choices
        .iter()
        .position(|choice| choice.adapted)
        .unwrap_or(choices.len());
    assert!(choices[first_adapted..].iter().all(|choice| choice.adapted));
    let mut names = HashSet::new();
    assert!(choices.iter().all(|choice| names.insert(choice.name)));
}

#[test]
fn picker_offers_only_built_in_lenses_on_a_fixed_lens_body() {
    let choices = Catalog::bundled().compatible(&body(SONY_RX100));
    assert!(!choices.is_empty());
    assert!(choices.iter().all(|choice| choice.lens.built_in()));
}

#[test]
fn picked_name_resolves_only_when_it_fits_the_body() {
    let catalog = Catalog::bundled();
    let choices = catalog.compatible(&body(SONY_FF));
    let a056 = choices
        .iter()
        .find(|choice| choice.lens.model.primary == "E 70-180mm F2.8 A056")
        .expect("Tamron A056 offered");
    let picked = catalog
        .by_name(&body(SONY_FF), a056.name)
        .expect("picked by name");
    assert_eq!(picked.lens.model.primary, "E 70-180mm F2.8 A056");
    assert_eq!(picked.crop, Some(1.0));
    let a065 = catalog
        .compatible(&body(SONY_APSC))
        .into_iter()
        .find(|choice| choice.lens.model.primary == "E 70-180mm F2.8 A065")
        .expect("Tamron A065 offered on APS-C");
    assert!(catalog.by_name(&body(SONY_FF), a065.name).is_none());
    assert!(catalog.by_name(&body(SONY_APSC), a065.name).is_some());
}
