use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use raw_pipeline::decode;
use raw_pipeline_testkit::demosaic::{
    BAYER_METHODS, Method, Score, XTRANS, XTRANS_METHODS, balance_around, mosaic, score,
};
use rawler::cfa::{CFA, PlaneColor};
use rawler::imgop::sensor::Demosaic;
use rawler::imgop::sensor::xtrans::markesteijn::XTransMarkesteijnDemosaic;
use rawler::imgop::{Dim2, Point, Rect};
use rawler::pixarray::PixF32;

const MARKESTEIJN: [(&str, Method); 2] = [
    ("rawler markesteijn 1 pass", |data, dim, cfa, gains| {
        markesteijn(1, data, dim, cfa, gains)
    }),
    ("rawler markesteijn 3 pass", |data, dim, cfa, gains| {
        markesteijn(3, data, dim, cfa, gains)
    }),
];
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

fn markesteijn(
    passes: usize,
    data: &[f32],
    (w, h): (usize, usize),
    cfa: &str,
    gains: [f32; 3],
) -> Vec<f32> {
    balance_around(data, w, cfa, gains, |balanced| {
        let pixels = PixF32::new_with(balanced.to_vec(), w, h);
        let roi = Rect::new(Point::new(0, 0), Dim2::new(w, h));
        XTransMarkesteijnDemosaic::new(passes)
            .demosaic(&pixels, &CFA::new(cfa), &PlaneColor::default(), roi)
            .data
            .into_flattened()
    })
}

struct Sensor {
    name: &'static str,
    cfa: &'static str,
    methods: Vec<(&'static str, Method)>,
}

fn sensors() -> [Sensor; 2] {
    [
        Sensor {
            name: "bayer",
            cfa: "RGGB",
            methods: BAYER_METHODS.to_vec(),
        },
        Sensor {
            name: "x-trans",
            cfa: XTRANS,
            methods: XTRANS_METHODS.into_iter().chain(MARKESTEIJN).collect(),
        },
    ]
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
    println!("| set | sensor | method | white | images | CPSNR dB | ΔE2000 | zipper % | ms/MP |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    for set in sorted_entries(Path::new(&root), true) {
        let images: Vec<Image> = sorted_entries(&set, false)
            .iter()
            .filter_map(|p| load(p))
            .collect();
        let set_name = set.file_name().unwrap_or_default().to_string_lossy();
        for (sensor, (name, method), (white, gains)) in sensors().iter().flat_map(|sensor| {
            sensor
                .methods
                .iter()
                .flat_map(move |&m| BALANCES.map(|b| (sensor, m, b)))
        }) {
            let mut totals = Totals::default();
            for image in &images {
                let camera = scaled(&image.rgb, gains.map(|g| 1.0 / g));
                let raw = mosaic(&camera, image.w, sensor.cfa);
                let start = Instant::now();
                let out = method(&raw, (image.w, image.h), sensor.cfa, gains);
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
                "| {set_name} | {} | {name} | {white} | {} | {:.2} | {:.3} | {:.2} | {:.2} |",
                sensor.name,
                totals.images,
                totals.cpsnr / n,
                totals.delta_e / n,
                totals.zipper / n * 100.0,
                totals.time.as_secs_f64() * 1e3 / (totals.pixels.max(1) as f64 / 1e6),
            );
        }
    }
}
