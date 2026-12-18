use super::*;
use crate::color::Transfer;
use crate::frame::Pixels;
use crate::hdr::GainPlane;

fn solid(w: usize, h: usize, rgb: [u8; 3]) -> Vec<u8> {
    rgb.iter().copied().cycle().take(w * h * 3).collect()
}

fn peak_cell(grid: &ScopeGrid, channel: usize) -> (usize, usize) {
    let channels = grid.channels as usize;
    let width = grid.width as usize;
    let index = grid
        .data
        .iter()
        .enumerate()
        .skip(channel)
        .step_by(channels)
        .max_by_key(|(_, v)| **v)
        .map(|(i, _)| i / channels)
        .unwrap_or(0);
    (index % width, index / width)
}

fn peak_row_in_column(grid: &ScopeGrid, column: usize) -> usize {
    let width = grid.width as usize;
    (0..grid.height as usize)
        .max_by_key(|row| grid.data[row * width + column])
        .unwrap_or(0)
}

fn peak_angle(grid: &ScopeGrid) -> f32 {
    let (x, y) = peak_cell(grid, 0);
    let size = VECTORSCOPE_SIZE as f32;
    let cb = (x as f32 + 0.5) / size - 0.5;
    let cr = 0.5 - (y as f32 + 0.5) / size;
    cr.atan2(cb).to_degrees().rem_euclid(360.0)
}

#[test]
fn flat_frame_counts_every_pixel() {
    let grids = ScopeGrids::from_rgb_u8(&solid(64, 32, [128, 128, 128]), 64, 32);
    assert_eq!(grids.vectorscope.max_count, 64 * 32);
    assert_eq!(grids.waveform.max_count, 32);
    assert_eq!(grids.parade.max_count, 32);
}

#[test]
fn grey_frame_collapses_vectorscope_to_centre() {
    let grids = ScopeGrids::from_rgb_u8(&solid(32, 32, [96, 96, 96]), 32, 32);
    let centre = (VECTORSCOPE_SIZE / 2, VECTORSCOPE_SIZE / 2);
    assert_eq!(peak_cell(&grids.vectorscope, 0), centre);
}

#[test]
fn vectorscope_places_primaries_on_their_bar_targets() {
    let cases = [
        ([191u8, 0, 0], 102.93f32),
        ([191, 0, 191], 49.68),
        ([191, 191, 0], 174.76),
        ([0, 191, 0], 229.68),
        ([0, 191, 191], 282.93),
        ([0, 0, 191], 354.76),
    ];
    for (rgb, expected) in cases {
        let grids = ScopeGrids::from_rgb_u8(&solid(16, 16, rgb), 16, 16);
        let measured = peak_angle(&grids.vectorscope);
        let gap = (measured - expected).abs();
        let delta = gap.min(360.0 - gap);
        assert!(
            delta < 1.5,
            "{rgb:?}: expected {expected}, measured {measured}"
        );
    }
}

#[test]
fn parade_separates_channels_by_level() {
    let grids = ScopeGrids::from_rgb_u8(&solid(32, 32, [200, 100, 20]), 32, 32);
    let rows = [0, 1, 2].map(|channel| peak_cell(&grids.parade, channel).1);
    assert_eq!(rows, [LEVELS - 1 - 200, LEVELS - 1 - 100, LEVELS - 1 - 20]);
}

#[test]
fn waveform_follows_a_horizontal_ramp() {
    let width = 256;
    let height = 8;
    let row: Vec<u8> = (0..width)
        .flat_map(|x| [x as u8, x as u8, x as u8])
        .collect();
    let pixels = row.repeat(height);
    let grids = ScopeGrids::from_rgb_u8(&pixels, width, height);
    assert_eq!(peak_row_in_column(&grids.waveform, 0), LEVELS - 1);
    assert_eq!(peak_row_in_column(&grids.waveform, WAVEFORM_COLUMNS - 2), 0);
}

#[test]
fn from_counts_matches_the_cpu_counter() {
    let pixels: Vec<u8> = (0..40 * 30 * 3).map(|i| (i * 37 % 256) as u8).collect();
    let counts = sdr_counts(&pixels, 40, 30);
    let flat = [counts.waveform, counts.parade, counts.vectorscope].concat();
    assert_eq!(flat.len(), SCOPE_CELLS);
    assert_eq!(
        ScopeGrids::from_counts(&flat),
        ScopeGrids::from_rgb_u8(&pixels, 40, 30)
    );
}

#[test]
fn empty_input_yields_zeroed_grids() {
    let grids = ScopeGrids::from_rgb_u8(&[], 0, 0);
    assert_eq!(grids.waveform.max_count, 0);
    assert_eq!(grids.waveform.data.len(), WAVEFORM_COLUMNS * LEVELS);
    assert_eq!(grids.parade.data.len(), PARADE_COLUMNS * LEVELS * 3);
    assert_eq!(
        grids.vectorscope.data.len(),
        VECTORSCOPE_SIZE * VECTORSCOPE_SIZE
    );
    assert!(grids.vectorscope.data.iter().all(|&v| v == 0));
}

fn gains(values: &[f32], headroom_stops: f32) -> GainPlane {
    GainPlane {
        width: values.len() as u32,
        height: 1,
        log2: values.iter().map(|v| half::f16::from_f32(*v)).collect(),
        headroom_stops,
    }
}

fn hdr(rgb: &[u8], plane: &GainPlane) -> ScopeGrids {
    let width = rgb.len() / 3;
    ScopeGrids::with_hdr(Pixels::Rgb8(rgb), (width, 1), Transfer::Srgb, plane)
}

fn rows_with_counts(grid: &ScopeGrid, channel: usize) -> Vec<usize> {
    let width = grid.width as usize;
    let channels = grid.channels as usize;
    (0..grid.height as usize)
        .filter(|row| (0..width).any(|x| grid.data[(row * width + x) * channels + channel] > 0))
        .collect()
}

#[test]
fn hdr_scopes_without_gain_keep_the_sdr_trace_under_an_empty_band() {
    let rgb: Vec<u8> = (0..64u32)
        .flat_map(|i| [i as u8 * 4, 128, 255 - i as u8])
        .collect();
    let sdr = ScopeGrids::from_rgb_u8(&rgb, 64, 1);
    let grids = hdr(&rgb, &gains(&[0.0; 64], 2.0));
    for (label, got, want) in [
        ("waveform", &grids.waveform, &sdr.waveform),
        ("parade", &grids.parade, &sdr.parade),
    ] {
        let cells = (got.width as usize) * HDR_ROWS * got.channels as usize;
        assert_eq!(usize::from(got.height), LEVELS + HDR_ROWS, "{label}");
        assert!(got.data[..cells].iter().all(|v| *v == 0), "{label} band");
        assert_eq!(got.data[cells..], want.data[..], "{label} trace");
        assert_eq!(got.headroom_stops, 2.0, "{label}");
    }
    let trace: Vec<u8> = grids.vectorscope.data.iter().step_by(2).copied().collect();
    assert_eq!(grids.vectorscope.channels, 2);
    assert_eq!(trace, sdr.vectorscope.data);
    assert!(
        grids
            .vectorscope
            .data
            .iter()
            .skip(1)
            .step_by(2)
            .all(|v| *v == 0)
    );
}

#[test]
fn light_above_white_plots_at_its_stop_and_marks_the_vectorscope() {
    let grids = hdr(&[255, 255, 255, 40, 40, 40], &gains(&[1.0, 0.0], 2.0));
    let stop_row = HDR_ROWS - 1 - HDR_ROWS / 2;
    let black_row = HDR_ROWS + LEVELS - 1 - 40;
    assert_eq!(
        rows_with_counts(&grids.waveform, 0),
        vec![stop_row, black_row]
    );
    for channel in 0..3 {
        assert_eq!(
            rows_with_counts(&grids.parade, channel),
            vec![stop_row, black_row]
        );
    }
    let marked: Vec<usize> = (0..VECTORSCOPE_CELLS)
        .filter(|i| grids.vectorscope.data[i * 2 + 1] > 0)
        .collect();
    let centre = (VECTORSCOPE_SIZE / 2) * VECTORSCOPE_SIZE + VECTORSCOPE_SIZE / 2;
    assert_eq!(marked, vec![centre]);
}

#[test]
fn a_gain_below_white_lifts_the_trace_and_a_bright_channel_alone_enters_the_band() {
    let grids = hdr(&[128, 128, 128, 250, 60, 60], &gains(&[0.5, 0.5], 3.0));
    let lifted = Transfer::Srgb.from_linear(Transfer::Srgb.to_linear(128.0 / 255.0) * 2f32.sqrt());
    let lifted_row = HDR_ROWS + LEVELS - 1 - (lifted * 255.0).round() as usize;
    let luma = rows_with_counts(&grids.waveform, 0);
    assert!(
        luma.contains(&lifted_row),
        "{luma:?} misses the lifted grey at {lifted_row}"
    );
    let red = rows_with_counts(&grids.parade, 0);
    let green = rows_with_counts(&grids.parade, 1);
    assert!(red.iter().any(|row| *row < HDR_ROWS), "red {red:?}");
    assert!(green.iter().all(|row| *row >= HDR_ROWS), "green {green:?}");
}

#[test]
fn every_pixel_layout_counts_the_same_hdr_scopes() {
    let rgb = [255u8, 240, 200, 30, 60, 90];
    let rgba = [255u8, 240, 200, 0, 30, 60, 90, 7];
    let rgb16: Vec<u16> = rgb.iter().map(|v| u16::from(*v) * 257).collect();
    let plane = gains(&[1.2, 0.3], 2.0);
    let layouts = [
        Pixels::Rgb8(&rgb),
        Pixels::Rgba8(&rgba),
        Pixels::Rgb16(&rgb16),
    ];
    let got: Vec<ScopeGrids> = layouts
        .iter()
        .map(|p| ScopeGrids::with_hdr(*p, (2, 1), Transfer::Srgb, &plane))
        .collect();
    assert!(got.iter().all(|g| *g == got[0]));
}
