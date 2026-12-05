use std::ops::Range;
use std::path::{Path, PathBuf};

use ml::catalog::{for_kind, semantic_class};
use ml::{Activation, ModelKind, RuntimeMode, Segmenter, SessionConfig};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 480;
const HORIZON: u32 = HEIGHT * 45 / 100;

fn fixture(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    path.exists().then_some(path)
}

fn sky_over_grass() -> Vec<u8> {
    let mut state = 12_345u32;
    let mut rgb = Vec::with_capacity((WIDTH * HEIGHT * 3) as usize);
    for y in 0..HEIGHT {
        for _ in 0..WIDTH {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let n = (state % 41) as i32 - 20;
            if y < HORIZON {
                let t = y as f32 / HORIZON as f32;
                rgb.extend([
                    (110.0 + 60.0 * t) as u8,
                    (160.0 + 50.0 * t) as u8,
                    (230.0 - 10.0 * t) as u8,
                ]);
            } else {
                rgb.extend([
                    (60 + n).clamp(0, 255) as u8,
                    (120 + n).clamp(0, 255) as u8,
                    (40 + n / 2).clamp(0, 255) as u8,
                ]);
            }
        }
    }
    rgb
}

fn band_mean(values: &[f32], rows: Range<u32>) -> f32 {
    let start = (rows.start * WIDTH) as usize;
    let end = (rows.end * WIDTH) as usize;
    values[start..end].iter().sum::<f32>() / (end - start) as f32
}

#[test]
fn scene_models_find_sky_above_grass_through_their_catalog_spec() {
    let rgb = sky_over_grass();
    let sky_rows = 10..HORIZON - 20;
    let grass_rows = HORIZON + 20..HEIGHT - 10;
    for entry in for_kind(ModelKind::Semantic) {
        let Some(path) = fixture(&format!("{}.onnx", entry.id)) else {
            eprintln!("skipping {}: fixture missing", entry.id);
            continue;
        };
        let spec = entry.input.image().unwrap().clone();
        let labels = spec.labels.unwrap();
        let mut segmenter =
            Segmenter::open(&path, spec, RuntimeMode::Cpu, &SessionConfig::default()).unwrap();
        for (class, inside, outside) in [
            ("sky", sky_rows.clone(), grass_rows.clone()),
            ("grass", grass_rows.clone(), sky_rows.clone()),
        ] {
            let ids = semantic_class(class).unwrap().ids(labels);
            let mask = segmenter
                .run_with(&rgb, WIDTH, HEIGHT, Activation::Classes { ids })
                .unwrap();
            assert_eq!((mask.width, mask.height), (WIDTH as usize, HEIGHT as usize));
            assert!(mask.values.iter().all(|v| (0.0..=1.0).contains(v)));
            let hit = band_mean(&mask.values, inside);
            let miss = band_mean(&mask.values, outside);
            assert!(hit > 0.8, "{} {class} inside {hit}", entry.id);
            assert!(miss < 0.2, "{} {class} outside {miss}", entry.id);
        }
    }
}
