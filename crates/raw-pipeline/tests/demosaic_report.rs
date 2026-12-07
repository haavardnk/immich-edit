use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use raw_pipeline::decode;
use raw_pipeline_testkit::demosaic::{BAYER_METHODS, Score, mosaic, score};

const CFA: &str = "RGGB";
const BALANCES: [(&str, [f32; 3]); 2] = [("balanced", [1.0; 3]), ("camera", [2.0, 1.0, 1.5])];

struct Image {
    rgb: Vec<f32>,
    w: usize,
    h: usize,
}

#[derive(Default)]
struct Totals {
    cpsnr: f64,
    delta_e: f64,
    zipper: f64,
    images: usize,
    pixels: usize,
    time: Duration,
}

impl Totals {
    fn add(&mut self, s: Score, pixels: usize, time: Duration) {
        self.cpsnr += s.cpsnr;
        self.delta_e += s.delta_e;
        self.zipper += s.zipper;
        self.images += 1;
        self.pixels += pixels;
        self.time += time;
    }
}

fn sorted_entries(dir: &Path, want_dirs: bool) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("read DEMOSAIC_DATASET")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir() == want_dirs)
        .collect();
    paths.sort();
    paths
}

fn scaled(rgb: &[f32], gains: [f32; 3]) -> Vec<f32> {
    Vec::from_fn(rgb.len(), |i| rgb[i] * gains[i % 3])
}

fn load(path: &Path) -> Option<Image> {
    let frame = decode::decode(&std::fs::read(path).ok()?).ok()?;
    (frame.cpp == 3).then_some(Image {
        w: frame.meta.width,
        h: frame.meta.height,
        rgb: frame.data,
    })
}

#[test]
fn demosaic_report() {
    let Some(root) = std::env::var_os("DEMOSAIC_DATASET") else {
        eprintln!("skip: set DEMOSAIC_DATASET=<dir of image sets> to score the demosaic");
        return;
    };
    println!("| set | method | white | images | CPSNR dB | ΔE2000 | zipper % | ms/MP |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- |");
    for set in sorted_entries(Path::new(&root), true) {
        let images: Vec<Image> = sorted_entries(&set, false)
            .iter()
            .filter_map(|p| load(p))
            .collect();
        let set_name = set.file_name().unwrap_or_default().to_string_lossy();
        for ((name, method), (white, gains)) in BAYER_METHODS
            .into_iter()
            .flat_map(|m| BALANCES.map(|b| (m, b)))
        {
            let mut totals = Totals::default();
            for image in &images {
                let camera = scaled(&image.rgb, gains.map(|g| 1.0 / g));
                let raw = mosaic(&camera, image.w, CFA);
                let start = Instant::now();
                let out = method(&raw, (image.w, image.h), CFA, gains);
                let time = start.elapsed();
                let out = scaled(&out, gains);
                totals.add(
                    score(&image.rgb, &out, image.w, image.h),
                    image.w * image.h,
                    time,
                );
            }
            let n = totals.images.max(1) as f64;
            println!(
                "| {set_name} | {name} | {white} | {} | {:.2} | {:.3} | {:.2} | {:.2} |",
                totals.images,
                totals.cpsnr / n,
                totals.delta_e / n,
                totals.zipper / n * 100.0,
                totals.time.as_secs_f64() * 1e3 / (totals.pixels.max(1) as f64 / 1e6),
            );
        }
    }
}
