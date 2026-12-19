use raw_pipeline::color::Transfer;
use raw_pipeline::edits::Edits;
use raw_pipeline::frame::{Pixels, RenderOptions, RenderedImage};
use raw_pipeline::scopes::{HDR_ROWS, LEVELS, ScopeGrid, ScopeGrids};
use raw_pipeline::{cpu, decode};
use raw_pipeline_testkit::fixtures::fixture_path;
use raw_pipeline_testkit::gpu::renderer;
use raw_pipeline_testkit::render::rgb8_opts;

const FIXTURE: &str = "DJI_FC7303_16-9.dng";

fn edits(hdr: bool) -> Edits {
    let mut edits = Edits::default();
    edits.basic.exposure_ev = 1.0;
    edits.hdr.enabled = Some(hdr);
    edits.hdr.headroom_stops = Some(2.0);
    edits
}

fn opts() -> RenderOptions {
    RenderOptions {
        hdr: true,
        histogram: true,
        scopes: true,
        ..rgb8_opts(512)
    }
}

fn scopes(label: &str, img: RenderedImage) -> ScopeGrids {
    img.scopes
        .unwrap_or_else(|| panic!("{label}: the render sent no scopes"))
}

fn band_mass(grid: &ScopeGrid) -> f32 {
    let cells = grid.width as usize * HDR_ROWS * grid.channels as usize;
    grid.data[..cells]
        .iter()
        .map(|v| f32::from(*v))
        .sum::<f32>()
}

#[test]
fn cpu_and_gpu_draw_the_same_hdr_scopes() {
    let gpu = renderer();
    let bytes = std::fs::read(fixture_path(FIXTURE)).unwrap();
    let frame = decode::decode(&bytes).unwrap();
    let renders = |hdr: bool| {
        let edits = edits(hdr);
        [
            ("cpu", cpu::render(&frame, &edits, &opts()).unwrap()),
            ("gpu", gpu.render(&frame, &edits, &opts()).unwrap()),
        ]
    };
    for (side, img) in renders(false) {
        let grids = scopes(side, img);
        let heights = [grids.waveform.height, grids.parade.height];
        if heights != [LEVELS as u16; 2] || grids.vectorscope.channels != 1 {
            panic!(
                "{side}: hdr off drew {heights:?} rows and {} layers",
                grids.vectorscope.channels
            );
        }
    }
    let [cpu, gpu] = renders(true).map(|(side, img)| {
        let plane = img
            .hdr_gain
            .clone()
            .unwrap_or_else(|| panic!("{side}: no gain plane"));
        let recounted = ScopeGrids::with_hdr(
            Pixels::Rgb8(&img.bytes),
            (img.width as usize, img.height as usize),
            Transfer::Srgb,
            &plane,
        );
        let grids = scopes(side, img);
        if grids != recounted {
            panic!("{side}: the scopes are not its own pixels and gain");
        }
        grids
    });
    for (side, grids) in [("cpu", &cpu), ("gpu", &gpu)] {
        let heights = [grids.waveform.height, grids.parade.height];
        if heights != [(LEVELS + HDR_ROWS) as u16; 2] || grids.waveform.headroom_stops != 2.0 {
            panic!(
                "{side}: hdr on drew {heights:?} rows at {}",
                grids.waveform.headroom_stops
            );
        }
        if band_mass(&grids.waveform) == 0.0 || band_mass(&grids.parade) == 0.0 {
            panic!("{side}: nothing rose above white");
        }
        let marked = grids
            .vectorscope
            .data
            .iter()
            .skip(1)
            .step_by(2)
            .any(|v| *v > 0);
        if grids.vectorscope.channels != 2 || !marked {
            panic!("{side}: the vectorscope marks no pixel above white");
        }
    }
    for (label, a, b) in [
        ("waveform", &cpu.waveform, &gpu.waveform),
        ("parade", &cpu.parade, &gpu.parade),
    ] {
        let mass = (band_mass(a) - band_mass(b)).abs() / band_mass(a);
        if mass > 0.05 {
            panic!("{label}: the band holds {mass} more on one renderer");
        }
    }
}
