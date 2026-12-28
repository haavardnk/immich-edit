use super::Develop;
use super::bad_pixels;
use super::calibration::CameraMatrices;
use super::dng::DngCorrections;
use super::highlights::{reconstruct_mosaic, reconstruct_rgb};
use super::mosaic::{Mosaic, active_area};
use crate::PipelineError;
use crate::cpu::demosaic::{mosaic_to_rgb, parse_xtrans};
use crate::frame::{FrameId, FrameMeta, MAX_BASELINE_EV, RawFrame};
use crate::geom::dng_warp::EmbeddedLens;
use crate::metadata::Tags;
use crate::sensor_sample::camera_wb_coeffs;
use rawler::RawImage;
use rawler::cfa::{CFA, CFALayout};
use rawler::formats::tiff::SRational;
use rawler::imgop::Dim2;
use rawler::imgop::render::{ProcessingStep, RenderOptions, render};
use rawler::imgop::sensor::SensorType;
use rawler::imgop::stagger::Stagger;
use rawler::pixarray::ImageViewMut;
use rawler::rawimage::{RawImageData, RawPhotometricInterpretation};

struct Pixels {
    data: Vec<f32>,
    size: Dim2,
    cpp: usize,
    cfa_pattern: String,
    capture_sigma: Option<f32>,
    embedded_lens: EmbeddedLens,
}

fn mosaic_cfa(raw: &RawImage) -> Option<(&CFA, SensorType)> {
    let RawPhotometricInterpretation::Cfa(config) = &raw.photometric else {
        return None;
    };
    let supported = match config.sensor {
        SensorType::Bayer => config.cfa.is_rgb(),
        SensorType::Xtrans => parse_xtrans(&config.cfa.name).is_some(),
        SensorType::Other => false,
    };
    (raw.cpp == 1 && config.layout == CFALayout::Rectangular && supported)
        .then_some((&config.cfa, config.sensor))
}

fn layout(raw: &RawImage) -> CFALayout {
    match &raw.photometric {
        RawPhotometricInterpretation::Cfa(config) => config.layout,
        _ => CFALayout::Rectangular,
    }
}

fn needs_rgb(sensor: SensorType, develop: Develop) -> bool {
    sensor == SensorType::Bayer && develop == Develop::Quality
}

pub(super) fn frame_bytes(raw: &RawImage, develop: Develop) -> u64 {
    let area = active_area(raw);
    let pixels = |size: Dim2| (size.w as u64).saturating_mul(size.h as u64);
    let samples = match (mosaic_cfa(raw), Stagger::new(layout(raw), area)) {
        (Some((_, sensor)), _) if !needs_rgb(sensor, develop) => pixels(area.d),
        (_, Ok(Some(stagger))) => pixels(stagger.rotated())
            .saturating_add(pixels(stagger.stage3()))
            .saturating_mul(3),
        _ => pixels(area.d).saturating_mul(3),
    };
    samples.saturating_mul(size_of::<f32>() as u64)
}

fn baseline_ev(exposure: Option<SRational>) -> f32 {
    exposure
        .filter(|ev| ev.d != 0)
        .map_or(0.0, |ev| ev.n as f32 / ev.d as f32)
        .clamp(-MAX_BASELINE_EV, MAX_BASELINE_EV)
}

pub(super) fn develop_raw(
    raw: RawImage,
    exif: Option<Tags>,
    dng: &DngCorrections,
    develop: Develop,
) -> crate::PipelineResult<RawFrame> {
    let wb_coeffs = raw.wb_coeffs;
    let matrices = CameraMatrices::of(&raw);
    let orientation = raw
        .orientation
        .map(|orientation| orientation.to_flips())
        .or_else(|| exif.as_ref().and_then(crate::metadata::exif::orientation))
        .unwrap_or_default();
    let model = raw.clean_model.clone();
    let baseline_ev = baseline_ev(raw.baseline_exposure);
    let mosaic = mosaic_cfa(&raw).map(|(cfa, sensor)| (cfa.clone(), sensor));
    let pixels = match mosaic {
        Some((cfa, sensor)) => {
            let mosaic = corrected_mosaic(raw, &cfa, dng)?;
            match needs_rgb(sensor, develop) {
                true => demosaiced(mosaic, wb_coeffs),
                false => mosaic,
            }
        }
        None => rendered(raw, dng)?,
    };
    Ok(RawFrame {
        meta: FrameMeta {
            width: pixels.size.w,
            height: pixels.size.h,
            wb_coeffs,
            xyz_to_cam: matrices.xyz_to_cam,
            color_matrices: matrices.by_cct,
            orientation,
            is_raw: true,
            capture_sigma: pixels.capture_sigma,
            baseline_ev,
            model,
            source_hdr: None,
        },
        cfa_pattern: pixels.cfa_pattern,
        bps: 16,
        data: pixels.data,
        cpp: pixels.cpp,
        exif,
        embedded_lens: pixels.embedded_lens,
        id: FrameId::fresh(),
    })
}

fn corrected_mosaic(
    raw: RawImage,
    cfa: &CFA,
    dng: &DngCorrections,
) -> crate::PipelineResult<Pixels> {
    let wb_coeffs = raw.wb_coeffs;
    let area = active_area(&raw);
    let cfa_pattern = cfa.shift(area.p.x, area.p.y).name;
    let flagged = dng.flagged_pixels(&raw);
    let mut data = linear_active_area(raw)?;
    let Dim2 { w, h } = area.d;

    bad_pixels::repair(&mut Mosaic::new(&mut data, w, h, &cfa_pattern), &flagged);
    let capture_sigma = crate::capture_sigma::estimate(&data, w, h, &cfa_pattern);
    reconstruct_mosaic(&mut data, w, h, &cfa_pattern, wb_coeffs);
    dng.apply_gains(&mut Mosaic::new(&mut data, w, h, &cfa_pattern));

    Ok(Pixels {
        data,
        size: area.d,
        cpp: 1,
        cfa_pattern,
        capture_sigma,
        embedded_lens: dng.embedded_lens(true),
    })
}

fn linear_active_area(mut raw: RawImage) -> crate::PipelineResult<Vec<f32>> {
    let area = active_area(&raw);
    raw.apply_scaling().map_err(rawler_failed)?;
    let RawImageData::Float(mut data) = raw.data else {
        return Err(PipelineError::Decode("rawler: unscaled raw data".into()));
    };
    let len = ImageViewMut::new(&mut data, raw.width, raw.height, raw.cpp)
        .crop_in_place(area)
        .map_err(rawler_failed)?
        .as_slice()
        .len();
    data.truncate(len);
    data.shrink_to_fit();
    Ok(data)
}

fn demosaiced(mosaic: Pixels, wb_coeffs: [f32; 4]) -> Pixels {
    let Dim2 { w, h } = mosaic.size;
    Pixels {
        data: mosaic_to_rgb(
            &mosaic.data,
            w,
            h,
            &mosaic.cfa_pattern,
            camera_wb_coeffs(wb_coeffs),
        ),
        cpp: 3,
        cfa_pattern: String::new(),
        capture_sigma: None,
        ..mosaic
    }
}

fn rendered(raw: RawImage, dng: &DngCorrections) -> crate::PipelineResult<Pixels> {
    let wb_coeffs = raw.wb_coeffs;
    let model = raw.clean_model.clone();
    let staggered = layout(&raw) != CFALayout::Rectangular;
    let steps = [
        ProcessingStep::Rescale,
        ProcessingStep::Demosaic,
        ProcessingStep::CropActiveArea,
        ProcessingStep::FujiRotate,
    ];
    let options = RenderOptions {
        steps: steps
            .into_iter()
            .chain(staggered.then_some(ProcessingStep::CropDefault))
            .collect(),
        ..RenderOptions::default()
    };
    let image = render(raw, &options)
        .map_err(|e| PipelineError::Unsupported(format!("rawler: {model}: {e}")))?;
    let size = image.dim();
    let is_rgb = image.channels == 3;
    let gains_applied = is_rgb && !staggered;
    if !gains_applied && dng.has_gains() {
        tracing::debug!(%model, "skipping DNG gains on this pixel layout");
    }
    let mut data = match image.channels {
        1 => image.data.into_iter().flat_map(|v| [v; 3]).collect(),
        4 => image
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, _]| [r, g, b])
            .collect(),
        _ => image.data,
    };
    if is_rgb {
        reconstruct_rgb(&mut data, size.w, size.h, wb_coeffs);
    }
    if gains_applied {
        dng.apply_gains_rgb(&mut data, size.w, size.h);
    }
    Ok(Pixels {
        data,
        size,
        cpp: 3,
        cfa_pattern: String::new(),
        capture_sigma: None,
        embedded_lens: dng.embedded_lens(gains_applied),
    })
}

fn rawler_failed(err: rawler::RawlerError) -> PipelineError {
    PipelineError::Decode(format!("rawler: {err}"))
}

#[cfg(test)]
mod tests;
