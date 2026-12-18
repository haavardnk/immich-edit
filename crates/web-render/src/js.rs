use js_sys::{Array, Object, Reflect, Uint8Array, Uint32Array};
use raw_pipeline::gpu::DisplayMeta;
use raw_pipeline::hdr::browser::{BrowserFrame, BrowserImage};
use raw_pipeline::hdr::{SourceHdr, SourceHdrKind};
use raw_pipeline::histogram::Histogram;
use raw_pipeline::scopes::ScopeGrid;
use raw_pipeline::source::SourceHeader;
use raw_pipeline::timing::StageTiming;
use wasm_bindgen::JsValue;

use crate::view::EditInputs;

pub fn source(header: &SourceHeader) -> JsValue {
    let meta = &header.meta;
    object(&[
        ("width", header.dims.0.into()),
        ("height", header.dims.1.into()),
        ("frame_width", (meta.width as u32).into()),
        ("frame_height", (meta.height as u32).into()),
        ("is_raw", meta.is_raw.into()),
        ("model", meta.model.as_str().into()),
        ("source_hdr", source_hdr(meta.source_hdr.as_ref())),
        ("context", header.context.is_some().into()),
    ])
}

fn source_hdr(source: Option<&SourceHdr>) -> JsValue {
    let Some(source) = source else {
        return JsValue::NULL;
    };
    let kind = match source.kind {
        SourceHdrKind::GainMap => "gain_map",
        SourceHdrKind::Pq => "pq",
        SourceHdrKind::Hlg => "hlg",
    };
    object(&[
        ("kind", kind.into()),
        ("headroom_stops", source.headroom_stops.into()),
    ])
}

pub fn limits(limits: &wgpu::Limits) -> JsValue {
    object(&[
        (
            "max_texture_dimension_2d",
            limits.max_texture_dimension_2d.into(),
        ),
        ("max_buffer_size", (limits.max_buffer_size as f64).into()),
    ])
}

pub fn inputs(inputs: &EditInputs) -> JsValue {
    object(&[
        ("sensor_key", inputs.sensor_key.as_str().into()),
        ("window_key", inputs.window_key.as_str().into()),
        ("context_key", inputs.context_key.as_str().into()),
        (
            "rasters",
            inputs
                .rasters
                .iter()
                .map(|id| JsValue::from_str(id))
                .collect::<Array>()
                .into(),
        ),
        (
            "lut",
            inputs
                .lut
                .as_deref()
                .map_or(JsValue::NULL, JsValue::from_str),
        ),
    ])
}

pub fn frame(meta: &DisplayMeta, frame: &BrowserFrame, color_space: &str) -> JsValue {
    let image = match &frame.image {
        BrowserImage::Rgba(rgba) => ("pixels", Uint8Array::from(rgba.as_slice()).into()),
        BrowserImage::Jpeg(jpeg) => ("jpeg", Uint8Array::from(jpeg.as_slice()).into()),
    };
    let mut fields = vec![
        image,
        ("color_space", color_space.into()),
        ("width", meta.dims.0.into()),
        ("height", meta.dims.1.into()),
        ("source_w", meta.source_dims.0.into()),
        ("source_h", meta.source_dims.1.into()),
        (
            "timings",
            timings(meta.timings.iter().chain(&frame.timings)),
        ),
    ];
    if let Some(h) = &frame.hdr_histogram {
        fields.push((
            "hdr_histogram",
            object(&[
                ("bins", Uint32Array::from(h.bins.as_slice()).into()),
                ("headroom_stops", h.headroom_stops.into()),
            ]),
        ));
    }
    if let Some(h) = &meta.histogram {
        fields.push(("histogram", histogram(h)));
    }
    if let Some(h) = &meta.linear_histogram {
        fields.push(("linear_histogram", histogram(h)));
    }
    if let Some(grids) = meta.scopes.as_ref().or(frame.scopes.as_ref()) {
        fields.push((
            "scopes",
            object(&[
                ("waveform", scope("waveform", &grids.waveform)),
                ("parade", scope("parade", &grids.parade)),
                ("vectorscope", scope("vectorscope", &grids.vectorscope)),
            ]),
        ));
    }
    object(&fields)
}

fn histogram(h: &Histogram) -> JsValue {
    let channel = |bins: &[u32]| Uint32Array::from(bins).into();
    object(&[
        ("r", channel(&h.r)),
        ("g", channel(&h.g)),
        ("b", channel(&h.b)),
        ("l", channel(&h.l)),
    ])
}

fn scope(kind: &str, grid: &ScopeGrid) -> JsValue {
    object(&[
        ("kind", kind.into()),
        ("width", grid.width.into()),
        ("height", grid.height.into()),
        ("channels", grid.channels.into()),
        ("maxCount", grid.max_count.into()),
        ("headroomStops", grid.headroom_stops.into()),
        ("data", Uint8Array::from(grid.data.as_slice()).into()),
    ])
}

fn timings<'a>(stages: impl Iterator<Item = &'a StageTiming>) -> JsValue {
    stages
        .map(|t| {
            let mut fields = vec![
                ("stage", t.stage.into()),
                ("wall_ms", (t.wall.as_secs_f64() * 1000.0).into()),
            ];
            if let Some(gpu) = t.gpu {
                fields.push(("gpu_ms", (gpu.as_secs_f64() * 1000.0).into()));
            }
            object(&fields)
        })
        .collect::<Array>()
        .into()
}

fn object(fields: &[(&str, JsValue)]) -> JsValue {
    let out = Object::new();
    for (key, value) in fields {
        Reflect::set(&out, &JsValue::from_str(key), value)
            .expect("setting a field on a fresh object");
    }
    out.into()
}
