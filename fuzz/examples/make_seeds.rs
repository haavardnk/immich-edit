use std::fs;
use std::path::Path;

use raw_pipeline::CpuRenderer;
use raw_pipeline::ai_denoise::DenoisePlane;
use raw_pipeline::edit_manifest::EditManifest;
use raw_pipeline::edits::Edits;
use raw_pipeline::source::{SourceCoding, encode};
use raw_pipeline_testkit::frames::{as_raw, synthetic_frame};
use serde_json::Value;

fn perturb(value: &mut Value, counter: &mut u32) {
    match value {
        Value::Number(n) if n.is_f64() => {
            *counter += 1;
            *value = serde_json::json!(f64::from(*counter % 17) * 0.13 + 0.05);
        }
        Value::Bool(b) => *b = true,
        Value::Array(items) => items.iter_mut().for_each(|v| perturb(v, counter)),
        Value::Object(map) => map.values_mut().for_each(|v| perturb(v, counter)),
        _ => {}
    }
}

fn write(dir: &str, name: &str, bytes: &[u8]) {
    let dir = Path::new("seeds").join(dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(name), bytes).unwrap();
}

fn main() {
    let mut doc = serde_json::to_value(Edits::default()).unwrap();
    let mut counter = 0;
    let keys: Vec<String> = doc.as_object().unwrap().keys().cloned().collect();
    for key in keys {
        let mut trial = doc.clone();
        perturb(&mut trial[&key], &mut counter);
        if serde_json::from_value::<Edits>(trial.clone()).is_ok() {
            doc = trial;
        } else {
            println!("kept default: {key}");
        }
    }
    let edits: Edits = serde_json::from_value(doc).unwrap();
    let manifest = EditManifest::from_edits(&edits);
    write(
        "edit_manifest",
        "all_ops.json",
        &serde_json::to_vec_pretty(&manifest).unwrap(),
    );
    println!("ops: {}", manifest.ops.len());

    let frame = as_raw(synthetic_frame(12, 8));
    let options = raw_pipeline::RenderOptions {
        max_edge: 12,
        ..Default::default()
    };
    let source = CpuRenderer::new()
        .render_source(&frame, &Edits::default(), &options, None)
        .unwrap();
    write(
        "source_wire",
        "framed.bin",
        &encode(&source.image, SourceCoding::Framed).unwrap(),
    );
    write(
        "source_wire",
        "zstd.bin",
        &encode(&source.image, SourceCoding::ZstdContent).unwrap(),
    );

    let samples = (0..36u16).map(|i| 0x3800 + i * 16).collect();
    let plane = DenoisePlane::new(7, 4, 3, samples).unwrap();
    write(
        "denoise_wire",
        "plane.bin",
        &raw_pipeline::ai_denoise::encode(&plane).unwrap(),
    );
}
