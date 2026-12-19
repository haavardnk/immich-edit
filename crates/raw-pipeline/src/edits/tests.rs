use super::lens_blur::LENS_BLUR_FOCUS_MAX;
use super::*;

#[test]
fn default_is_identity() {
    let e = Edits::default();
    assert!(e.is_identity());
}

#[test]
fn clamp_exposure() {
    let mut e = Edits::default();
    e.basic.exposure_ev = 10.0;
    let c = e.clamped();
    assert_eq!(c.basic.exposure_ev, 5.0);
}

#[test]
fn clamp_invalid_rotate() {
    let mut e = Edits::default();
    e.geometry.rotate = 45;
    let c = e.clamped();
    assert_eq!(c.geometry.rotate, 0);
}

#[test]
fn stable_hash_deterministic() {
    let mut e = Edits::default();
    e.basic.exposure_ev = 1.5;
    let h1 = e.stable_hash();
    let h2 = e.stable_hash();
    assert_eq!(h1, h2);
    assert_eq!(h1.len(), 32);
}

#[test]
fn stable_hash_differs_on_change() {
    let mut a = Edits::default();
    a.basic.exposure_ev = 1.0;
    let mut b = Edits::default();
    b.basic.exposure_ev = 2.0;
    assert_ne!(a.stable_hash(), b.stable_hash());
}

#[test]
fn stable_hash_is_pinned() {
    assert_eq!(
        Edits::default().stable_hash(),
        "b838f84ce63f7e1b86de6bb6c578806b"
    );
    assert_eq!(
        populated_edits().stable_hash(),
        "3a470ba5c514d9e558e5fc52386dd219"
    );
}

#[test]
fn serde_roundtrip() {
    let mut e = Edits::default();
    e.basic.exposure_ev = 1.0;
    e.geometry.rotate = 90;
    let json = serde_json::to_string(&e).unwrap();
    let e2: Edits = serde_json::from_str(&json).unwrap();
    assert_eq!(e, e2);
}

#[test]
fn serde_roundtrip_populated() {
    let e = populated_edits();
    let json = serde_json::to_string(&e).unwrap();
    let e2: Edits = serde_json::from_str(&json).unwrap();
    assert_eq!(e, e2);
}

#[test]
fn serde_defaults() {
    let json = "{}";
    let e: Edits = serde_json::from_str(json).unwrap();
    assert!(e.is_identity());
}

#[test]
fn a_legacy_mask_layer_color_is_ignored() {
    let mut json = serde_json::to_value(populated_edits()).unwrap();
    json["masks"][0]["color"] = serde_json::json!("#ff9500");
    let e: Edits = serde_json::from_value(json).unwrap();
    if e != populated_edits() {
        panic!("legacy color changed the layer: {:?}", e.masks);
    }
}

#[test]
fn mask_brush_serde_roundtrip_preserves_raster_id() {
    let mut e = Edits::default();
    e.masks.push(MaskLayer {
        id: "l1".into(),
        name: "brush layer".into(),
        enabled: true,
        amount: 1.0,
        invert: false,
        components: vec![MaskComponent {
            id: "c1".into(),
            enabled: true,
            mode: MaskComponentMode::Add,
            invert: false,
            kind: MaskComponentKind::Brush {
                raster_id: "abc123".into(),
            },
            source: MaskSource::Manual,
            generated: None,
        }],
        edits: MaskedEdits {
            exposure_ev: Some(1.0),
            ..Default::default()
        },
    });
    let json = serde_json::to_string(&e).unwrap();
    let e2: Edits = serde_json::from_str(&json).unwrap();
    assert_eq!(e, e2);
    match &e2.masks[0].components[0].kind {
        MaskComponentKind::Brush { raster_id } => assert_eq!(raster_id, "abc123"),
        _ => panic!("expected brush kind"),
    }
}

#[test]
fn referenced_raster_ids_dedups() {
    let mut e = Edits::default();
    let make_comp = |id: &str, raster: &str| MaskComponent {
        id: id.into(),
        enabled: true,
        mode: MaskComponentMode::Add,
        invert: false,
        kind: MaskComponentKind::Brush {
            raster_id: raster.into(),
        },
        source: MaskSource::Manual,
        generated: None,
    };
    e.masks.push(MaskLayer {
        id: "l1".into(),
        name: String::new(),
        enabled: true,
        amount: 1.0,
        invert: false,
        components: vec![make_comp("a", "r1"), make_comp("b", "r2")],
        edits: MaskedEdits::default(),
    });
    e.masks.push(MaskLayer {
        id: "l2".into(),
        name: String::new(),
        enabled: true,
        amount: 1.0,
        invert: false,
        components: vec![make_comp("c", "r1")],
        edits: MaskedEdits::default(),
    });
    let ids = e.referenced_raster_ids();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&"r1".to_string()));
    assert!(ids.contains(&"r2".to_string()));
}

#[test]
fn retained_raster_ids_includes_probability_maps() {
    let mut e = Edits::default();
    e.masks.push(MaskLayer {
        id: "l1".into(),
        name: String::new(),
        enabled: true,
        amount: 1.0,
        invert: false,
        components: vec![MaskComponent {
            id: "a".into(),
            enabled: true,
            mode: MaskComponentMode::Add,
            invert: false,
            kind: MaskComponentKind::Brush {
                raster_id: "baked".into(),
            },
            source: MaskSource::Generated,
            generated: Some(GeneratedMeta {
                model_id: "ormbg".into(),
                kind: "subject".into(),
                prob_raster_id: "prob".into(),
                class: None,
                grow: 0.0,
                feather: 0.0,
                painted: false,
                points: Vec::new(),
                range: None,
                person: None,
            }),
        }],
        edits: MaskedEdits::default(),
    });
    assert_eq!(e.referenced_raster_ids(), vec!["baked".to_string()]);
    let retained = e.retained_raster_ids();
    assert_eq!(retained.len(), 2);
    assert!(retained.contains(&"baked".to_string()));
    assert!(retained.contains(&"prob".to_string()));
}

#[test]
fn a_generated_person_round_trips_and_survives_clamping() {
    let json = serde_json::json!({
        "model_id": "eomt_s_coco",
        "kind": "people",
        "prob_raster_id": "prob",
        "person": { "face_id": "face-1", "person_id": "person-1", "label": "Ingrid" }
    });
    let meta: GeneratedMeta = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(
        meta.person,
        Some(GeneratedPerson {
            face_id: "face-1".into(),
            person_id: Some("person-1".into()),
            label: "Ingrid".into(),
        })
    );
    let mut e = Edits::default();
    e.masks.push(MaskLayer {
        id: "l".into(),
        name: String::new(),
        enabled: true,
        amount: 1.0,
        invert: false,
        components: vec![MaskComponent {
            id: "c".into(),
            enabled: true,
            mode: MaskComponentMode::Add,
            invert: false,
            kind: MaskComponentKind::Brush {
                raster_id: "baked".into(),
            },
            source: MaskSource::Generated,
            generated: Some(meta),
        }],
        edits: MaskedEdits::default(),
    });
    let clamped = e.clamped();
    let generated = clamped.masks[0].components[0].generated.as_ref().unwrap();
    assert_eq!(
        serde_json::to_value(generated).unwrap()["person"],
        json["person"]
    );

    let unnamed: GeneratedPerson =
        serde_json::from_value(serde_json::json!({ "face_id": "face-2", "label": "Person 1" }))
            .unwrap();
    assert_eq!(unnamed.person_id, None);
    assert!(
        serde_json::to_value(&unnamed)
            .unwrap()
            .get("person_id")
            .is_none()
    );
}

#[test]
fn clamped_preserves_brush_raster_id() {
    let mut e = Edits::default();
    e.masks.push(MaskLayer {
        id: "l".into(),
        name: String::new(),
        enabled: true,
        amount: 2.0,
        invert: false,
        components: vec![MaskComponent {
            id: "c".into(),
            enabled: true,
            mode: MaskComponentMode::Add,
            invert: false,
            kind: MaskComponentKind::Brush {
                raster_id: "keep-me".into(),
            },
            source: MaskSource::Manual,
            generated: None,
        }],
        edits: MaskedEdits::default(),
    });
    let c = e.clamped();
    assert_eq!(c.masks[0].amount, 1.0);
    match &c.masks[0].components[0].kind {
        MaskComponentKind::Brush { raster_id } => assert_eq!(raster_id, "keep-me"),
        _ => panic!("expected brush kind"),
    }
}

#[test]
fn nr_hash_tracks_every_field() {
    fn hash(d: &DetailEdits) -> u64 {
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        d.hash_nr(&mut h);
        h.finish()
    }
    let mutators: [fn(&mut DetailEdits); 6] = [
        |d| d.luma_nr_amount = 1.0,
        |d| d.luma_nr_detail = 1.0,
        |d| d.luma_nr_contrast = 1.0,
        |d| d.color_nr_amount = 1.0,
        |d| d.color_nr_detail = 1.0,
        |d| d.color_nr_smoothness = 1.0,
    ];
    let base = hash(&DetailEdits::default());
    for (i, mutate) in mutators.iter().enumerate() {
        let mut d = DetailEdits::default();
        mutate(&mut d);
        assert_ne!(hash(&d), base, "field {i}");
    }
}

#[test]
fn turning_ai_denoise_off_resets_its_settings() {
    let off = DetailEdits {
        ai_denoise_strength: 20.0,
        ai_denoise_detail: 30.0,
        ..DetailEdits::default()
    };
    assert_eq!(off.clamped(), DetailEdits::default().clamped());
    let on = DetailEdits {
        ai_denoise: true,
        ai_denoise_detail: 140.0,
        ..off
    };
    assert_eq!(on.clamped().ai_denoise_detail, 100.0);
}

#[test]
fn the_sensor_stage_keeps_ai_denoise() {
    let mut edits = Edits::default();
    edits.detail.ai_denoise = true;
    edits.detail.ai_denoise_strength = 55.0;
    edits.detail.ai_denoise_detail = 20.0;
    let sensor = edits.sensor_stage().detail;
    assert!(sensor.ai_denoise);
    assert_eq!(sensor.ai_denoise_strength, 55.0);
    assert_eq!(sensor.ai_denoise_detail, 20.0);
}

#[test]
fn lens_hash_tracks_every_field() {
    fn hash(l: &LensEdits) -> u64 {
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        l.hash_key(&mut h);
        h.finish()
    }
    let mutators: [fn(&mut LensEdits); 13] = [
        |l| l.profile_enabled = Some(true),
        |l| l.ca_enabled = true,
        |l| l.constrain_crop = true,
        |l| l.distortion_amount = 50.0,
        |l| l.vignette_amount = 50.0,
        |l| l.k1 = 0.5,
        |l| l.k2 = 0.5,
        |l| l.k3 = 0.5,
        |l| l.vk1 = 0.5,
        |l| l.vk2 = 0.5,
        |l| l.vk3 = 0.5,
        |l| l.ca_red_scale_x10000 = 25.0,
        |l| l.ca_blue_scale_x10000 = 25.0,
    ];
    let base = hash(&LensEdits::default());
    for (i, mutate) in mutators.iter().enumerate() {
        let mut l = LensEdits::default();
        mutate(&mut l);
        assert_ne!(hash(&l), base, "field {i}");
    }
}

#[test]
fn stroke_hash_tracks_every_field() {
    fn stroke() -> RetouchStroke {
        RetouchStroke {
            id: "a".into(),
            mode: RetouchMode::Heal,
            points: vec![Vec2f { x: 0.1, y: 0.2 }],
            radius: 0.05,
            hardness: 0.5,
            opacity: 1.0,
            source: Vec2f { x: 0.3, y: 0.4 },
            enabled: true,
        }
    }
    fn hash(strokes: &[RetouchStroke]) -> u64 {
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        hash_strokes(strokes, &mut h);
        h.finish()
    }
    let mutators: [fn(&mut RetouchStroke); 8] = [
        |s| s.id = "b".into(),
        |s| s.mode = RetouchMode::Clone,
        |s| s.points.push(Vec2f { x: 0.5, y: 0.6 }),
        |s| s.radius = 0.06,
        |s| s.hardness = 0.6,
        |s| s.opacity = 0.9,
        |s| s.source = Vec2f { x: 0.7, y: 0.8 },
        |s| s.enabled = false,
    ];
    let base = hash(&[stroke()]);
    for (i, mutate) in mutators.iter().enumerate() {
        let mut s = stroke();
        mutate(&mut s);
        assert_ne!(hash(&[s]), base, "field {i}");
    }
    assert_ne!(hash(&[stroke(), stroke()]), base);
}

fn populated_edits() -> Edits {
    Edits {
        basic: BasicEdits {
            exposure_ev: 1.25,
            brightness: 10.0,
            contrast: -20.0,
            saturation: 30.0,
            vibrance: -40.0,
            white_balance: WhiteBalance::Relative {
                temp: 50.0,
                tint: -60.0,
            },
            texture: 70.0,
            clarity: -80.0,
            dehaze: 90.0,
            curves: CurvesEdits {
                composite: CurvePoints {
                    points: vec![
                        CurvePoint { x: 0.0, y: 0.1 },
                        CurvePoint { x: 0.5, y: 0.4 },
                        CurvePoint { x: 1.0, y: 0.9 },
                    ],
                },
                r: CurvePoints::default(),
                g: CurvePoints::default(),
                b: CurvePoints::default(),
                luma: CurvePoints::default(),
            },
        },
        tone: ToneEdits {
            highlights: -15.0,
            shadows: 25.0,
            blacks: -35.0,
            whites: 45.0,
        },
        color: ColorEdits {
            hsl: HslEdits {
                bands: [HslBand {
                    hue: 5.0,
                    sat: -10.0,
                    lum: 15.0,
                }; HSL_BANDS],
            },
            color_grade: ColorGradeEdits {
                shadows: ColorGradeRegion {
                    hue: 200.0,
                    sat: 20.0,
                    lum: 10.0,
                },
                midtones: ColorGradeRegion {
                    hue: 100.0,
                    sat: 30.0,
                    lum: -10.0,
                },
                highlights: ColorGradeRegion {
                    hue: 40.0,
                    sat: 40.0,
                    lum: 5.0,
                },
                global: ColorGradeRegion {
                    hue: 300.0,
                    sat: 10.0,
                    lum: -5.0,
                },
                balance: 25.0,
                blend: 75.0,
            },
            lut_3d: Lut3dEdits {
                lut_id: Some("lut-1".into()),
                amount: 60.0,
            },
            dcp: DcpEdits {
                mode: DcpMode::Profile,
                profile_id: Some("dcp-1".into()),
                illuminant: crate::dcp::DcpIlluminant::default(),
                use_tone_curve: false,
                use_base_table: true,
                use_look_table: false,
                use_baseline_exposure: false,
            },
            bw: Default::default(),
        },
        detail: DetailEdits {
            sharpen_amount: Some(80.0),
            sharpen_radius: 1.5,
            sharpen_detail: 40.0,
            sharpen_masking: 20.0,
            luma_nr_amount: 30.0,
            luma_nr_detail: 60.0,
            luma_nr_contrast: 10.0,
            color_nr_amount: 25.0,
            color_nr_detail: 55.0,
            color_nr_smoothness: 45.0,
            capture_sharpen: false,
            capture_corner_boost: 30.0,
            ai_denoise: true,
            ai_denoise_strength: 55.0,
            ai_denoise_detail: 20.0,
        },
        effects: EffectsEdits {
            vignette_amount: -30.0,
            vignette_midpoint: 60.0,
            vignette_feather: 40.0,
            vignette_roundness: 20.0,
            grain_amount: 15.0,
            grain_size: 35.0,
            grain_roughness: 55.0,
        },
        lens: LensEdits {
            profile_enabled: Some(true),
            profile_lens: None,
            ca_enabled: true,
            constrain_crop: true,
            distortion_amount: 80.0,
            vignette_amount: 120.0,
            k1: 0.01,
            k2: -0.002,
            k3: 0.0003,
            vk1: 0.1,
            vk2: -0.02,
            vk3: 0.003,
            ca_red_scale_x10000: 12.0,
            ca_blue_scale_x10000: -8.0,
        },
        geometry: GeometryEdits {
            rotate: 90,
            rotate_angle: 3.5,
            flip_h: true,
            flip_v: true,
            crop: Some(CropRect {
                x: 0.1,
                y: 0.2,
                w: 0.5,
                h: 0.6,
            }),
            aspect: AspectLock::Ratio { num: 16, den: 9 },
            perspective: Some(crate::geom::perspective::PerspectiveEdits {
                vertical: 18.0,
                horizontal: -6.0,
                aspect: 12.0,
                corners: None,
            }),
        },
        masks: vec![MaskLayer {
            id: "layer-1".into(),
            name: "sky".into(),
            enabled: true,
            amount: 0.75,
            invert: true,
            components: vec![
                MaskComponent {
                    id: "comp-1".into(),
                    enabled: true,
                    mode: MaskComponentMode::Subtract,
                    invert: true,
                    kind: MaskComponentKind::Linear {
                        p0: Vec2f { x: 0.1, y: 0.2 },
                        p1: Vec2f { x: 0.8, y: 0.9 },
                        feather: 0.3,
                    },
                    source: MaskSource::Manual,
                    generated: None,
                },
                MaskComponent {
                    id: "comp-2".into(),
                    enabled: true,
                    mode: MaskComponentMode::Intersect,
                    invert: false,
                    kind: MaskComponentKind::Polygon {
                        points: vec![
                            Vec2f { x: 0.0, y: 0.0 },
                            Vec2f { x: 1.0, y: 0.0 },
                            Vec2f { x: 0.5, y: 1.0 },
                        ],
                        feather: 0.2,
                    },
                    source: MaskSource::Generated,
                    generated: Some(GeneratedMeta {
                        model_id: "ormbg".into(),
                        kind: "subject".into(),
                        prob_raster_id: "prob-1".into(),
                        class: Some("sky".into()),
                        grow: 0.4,
                        feather: 0.6,
                        painted: true,
                        points: vec![ClickPointMeta {
                            x: 0.3,
                            y: 0.4,
                            positive: false,
                        }],
                        range: Some(RangeMeta {
                            min: 0.2,
                            max: 0.8,
                            softness: 0.5,
                        }),
                        person: None,
                    }),
                },
            ],
            edits: MaskedEdits {
                exposure_ev: Some(0.5),
                brightness: Some(10.0),
                contrast: Some(-10.0),
                saturation: Some(20.0),
                vibrance: Some(-20.0),
                wb_temp: Some(30.0),
                wb_tint: Some(-30.0),
                highlights: Some(40.0),
                shadows: Some(-40.0),
                whites: Some(50.0),
                blacks: Some(-50.0),
                texture: Some(60.0),
                clarity: Some(-60.0),
                sharpen: Some(70.0),
            },
        }],
        retouch: vec![RetouchStroke {
            id: "stroke-1".into(),
            mode: RetouchMode::Clone,
            points: vec![Vec2f { x: 0.2, y: 0.3 }, Vec2f { x: 0.25, y: 0.35 }],
            radius: 0.05,
            hardness: 0.4,
            opacity: 0.9,
            source: Vec2f { x: 0.6, y: 0.7 },
            enabled: true,
        }],
        lens_blur: LensBlurEdits::default(),
        hdr: HdrEdits::default(),
        unknown_ops: std::collections::BTreeMap::from([(
            "future_op".to_string(),
            serde_json::json!({ "amount": 42 }),
        )]),
    }
}

const MAX_CLAMPED_MAGNITUDE: f64 = 500.0;

fn every_component_kind() -> Vec<MaskComponent> {
    let kinds = [
        MaskComponentKind::Radial {
            center: Vec2f { x: 0.5, y: 0.5 },
            radius_xy: Vec2f { x: 0.3, y: 0.4 },
            feather: 0.2,
            angle: 12.0,
        },
        MaskComponentKind::Brush {
            raster_id: "raster-1".into(),
        },
        MaskComponentKind::LumaRange {
            min: 0.2,
            max: 0.7,
            softness: 0.1,
        },
        MaskComponentKind::ColorRange {
            sample_rgb: [0.2, 0.4, 0.6],
            tolerance: 0.3,
            softness: 0.1,
        },
    ];
    kinds
        .into_iter()
        .enumerate()
        .map(|(i, kind)| MaskComponent {
            id: format!("saturated-{i}"),
            enabled: true,
            mode: MaskComponentMode::Add,
            invert: false,
            kind,
            source: MaskSource::Manual,
            generated: None,
        })
        .collect()
}

fn saturate(value: &mut serde_json::Value, big: f64) {
    match value {
        serde_json::Value::Number(n) if n.is_f64() => *value = serde_json::json!(big),
        serde_json::Value::Array(items) => items.iter_mut().for_each(|i| saturate(i, big)),
        serde_json::Value::Object(map) => map.values_mut().for_each(|v| saturate(v, big)),
        _ => {}
    }
}

fn max_magnitude(value: &serde_json::Value) -> f64 {
    match value {
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0).abs(),
        serde_json::Value::Array(items) => items.iter().map(max_magnitude).fold(0.0, f64::max),
        serde_json::Value::Object(map) => map.values().map(max_magnitude).fold(0.0, f64::max),
        _ => 0.0,
    }
}

#[test]
fn clamping_bounds_every_numeric_field() {
    let mut base = populated_edits();
    base.unknown_ops.clear();
    base.lens_blur = LensBlurEdits {
        amount: 40.0,
        focus_min: 0.1,
        focus_max: 0.5,
        shape: BokehShape::Octagon,
        boost: 30.0,
        depth_raster_id: "depth".into(),
    };
    base.masks[0].components.extend(every_component_kind());
    if let Some(p) = base.geometry.perspective.as_mut() {
        p.corners = Some([[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]]);
    }

    for big in [1e9, -1e9] {
        let mut json = serde_json::to_value(&base).expect("serialize");
        saturate(&mut json, big);
        let saturated: Edits = serde_json::from_value(json).expect("deserialize");
        let clamped = serde_json::to_value(saturated.clamped()).expect("serialize clamped");
        let worst = max_magnitude(&clamped);
        assert!(
            worst <= MAX_CLAMPED_MAGNITUDE,
            "unclamped field after saturating with {big}: {worst} in {clamped}"
        );
    }
}

#[test]
fn every_masked_edit_field_is_inventoried() {
    let all = populated_edits().masks[0].edits.clone();
    let doc = serde_json::to_value(&all).expect("serialize");
    let mut serialized: Vec<String> = doc.as_object().expect("object").keys().cloned().collect();
    let mut inventory: Vec<String> = MaskedEdits::FIELDS.iter().map(|f| f.to_string()).collect();
    inventory.sort();
    serialized.sort();
    assert_eq!(
        serialized, inventory,
        "MaskedEdits gained or lost a field; list it in FIELDS, and if it feeds an op below \
         SPATIAL_BOUNDARY the sensor stage caches on both renderers must learn about it"
    );
}

fn radial_kind(angle: f32) -> MaskComponentKind {
    MaskComponentKind::Radial {
        center: Vec2f { x: 0.5, y: 0.5 },
        radius_xy: Vec2f { x: 0.2, y: 0.1 },
        feather: 0.2,
        angle,
    }
}

#[test]
fn a_zero_radial_angle_stays_out_of_the_manifest() {
    let zero = serde_json::to_value(radial_kind(0.0)).expect("serialize");
    assert!(zero.get("angle").is_none(), "{zero}");
    let tilted = serde_json::to_value(radial_kind(30.0)).expect("serialize");
    assert_eq!(tilted["angle"], serde_json::json!(30.0));
    let legacy: MaskComponentKind = serde_json::from_value(serde_json::json!({
        "kind": "radial",
        "center": { "x": 0.5, "y": 0.5 },
        "radius_xy": { "x": 0.2, "y": 0.1 },
        "feather": 0.2
    }))
    .expect("deserialize");
    assert_eq!(legacy, radial_kind(0.0));
}

#[test]
fn radial_angles_are_normalised_to_half_turns() {
    for (angle, want) in [
        (270.0, -90.0),
        (-190.0, 170.0),
        (180.0, -180.0),
        (f32::NAN, 0.0),
    ] {
        let mut e = populated_edits();
        e.masks[0].components = every_component_kind();
        e.masks[0].components[0].kind = radial_kind(angle);
        let clamped = e.clamped();
        assert_eq!(
            clamped.masks[0].components[0].kind,
            radial_kind(want),
            "{angle}"
        );
    }
}

#[test]
fn a_depth_map_is_referenced_only_while_the_blur_renders() {
    let mut e = Edits::default();
    e.lens_blur.depth_raster_id = "depth".into();
    assert!(e.referenced_raster_ids().is_empty());
    assert_eq!(e.retained_raster_ids(), vec!["depth".to_string()]);
    e.lens_blur.amount = 30.0;
    assert_eq!(e.referenced_raster_ids(), vec!["depth".to_string()]);
    assert!(
        !serde_json::to_string(&Edits::default())
            .unwrap()
            .contains("lens_blur")
    );
}

#[test]
fn an_inactive_lens_blur_clamps_to_its_defaults_but_keeps_the_depth_map() {
    let e = LensBlurEdits {
        amount: 0.0,
        focus_min: 0.6,
        focus_max: 0.2,
        shape: BokehShape::Hexagon,
        boost: 50.0,
        depth_raster_id: "depth".into(),
    };
    let clamped = e.clamped();
    assert_eq!(clamped.depth_raster_id, "depth");
    assert_eq!(clamped.focus_max, LENS_BLUR_FOCUS_MAX);
    assert_eq!(clamped.shape, BokehShape::Circle);
    let active = LensBlurEdits { amount: 10.0, ..e }.clamped();
    assert_eq!((active.focus_min, active.focus_max), (0.2, 0.6));
}

#[test]
fn hdr_limit_clamps_to_its_slider_range() {
    let cases = [
        (Some(0.0), Some(1.0)),
        (Some(9.0), Some(4.0)),
        (Some(f64::NAN), None),
        (Some(2.5), Some(2.5)),
        (None, None),
    ];
    for (stored, clamped) in cases {
        let mut e = Edits::default();
        e.hdr.headroom_stops = stored;
        let got = e.clamped().hdr.headroom_stops;
        if got != clamped {
            panic!("limit {stored:?} clamped to {got:?}, expected {clamped:?}");
        }
    }
}
