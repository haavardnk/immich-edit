use std::path::{Path, PathBuf};

use ml::catalog::for_kind;
use ml::{ModelKind, RuntimeMode, Segmenter, SessionConfig};

fn fixture(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    path.exists().then_some(path)
}

fn disc(width: u32, height: u32) -> Vec<u8> {
    let cx = width as f32 / 2.0;
    let cy = height as f32 / 2.0;
    let r = width.min(height) as f32 / 4.0;
    let mut rgb = vec![30u8; (width * height * 3) as usize];
    for y in 0..height {
        for x in 0..width {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            if dx * dx + dy * dy > r * r {
                continue;
            }
            let i = ((y * width + x) * 3) as usize;
            rgb[i] = 230;
            rgb[i + 1] = 60;
            rgb[i + 2] = 40;
        }
    }
    rgb
}

#[test]
fn subject_models_mask_a_disc_through_their_catalog_spec() {
    let width = 640u32;
    let height = 480u32;
    let rgb = disc(width, height);
    for entry in for_kind(ModelKind::Subject) {
        let Some(path) = fixture(&format!("{}.onnx", entry.id)) else {
            eprintln!("skipping {}: fixture missing", entry.id);
            continue;
        };
        let spec = entry.input.image().unwrap().clone();
        let mut segmenter =
            Segmenter::open(&path, spec, RuntimeMode::Cpu, &SessionConfig::default()).unwrap();
        let mask = segmenter.run(&rgb, width, height).unwrap();

        assert_eq!((mask.width, mask.height), (width as usize, height as usize));
        assert!(
            mask.values.iter().all(|v| (0.0..=1.0).contains(v)),
            "{} is not a probability map",
            entry.id
        );
        let centre = mask.values[(height as usize / 2) * width as usize + width as usize / 2];
        let corner = mask.values[0];
        assert!(centre > 0.9, "{} centre {centre}", entry.id);
        assert!(corner < 0.1, "{} corner {corner}", entry.id);
    }
}
