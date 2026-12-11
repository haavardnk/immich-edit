use std::sync::LazyLock;

use super::gamut::{GAMUT_SEARCH_STEPS, OKLAB_L_WEIGHTS, lms_basis};
use super::shared::{
    SRGB_OETF_GAMMA, SRGB_OETF_GAMMA_OFFSET, SRGB_OETF_GAMMA_SCALE, SRGB_OETF_LINEAR_CUTOFF,
    SRGB_OETF_LINEAR_SLOPE,
};
use crate::color::Transfer;
use crate::frame::OutputColorSpace;
use crate::ops::wgsl::f32_lit;

fn vec3_lit(v: [f32; 3]) -> String {
    format!(
        "vec3<f32>({}, {}, {})",
        f32_lit(v[0]),
        f32_lit(v[1]),
        f32_lit(v[2])
    )
}

fn per_space(name: &str, body: impl Fn(OutputColorSpace) -> String) -> String {
    let [rest @ .., last] = OutputColorSpace::ALL;
    let branches: String = rest
        .iter()
        .map(|space| {
            format!(
                "    if (space == {}u) {{ return {}; }}\n",
                space.index(),
                body(*space)
            )
        })
        .collect();
    format!(
        "fn {name}(c: vec3<f32>, space: u32) -> vec3<f32> {{\n{branches}    return {};\n}}\n",
        body(last)
    )
}

fn mat_apply(m: &[[f32; 3]; 3], v: &str) -> String {
    format!(
        "vec3<f32>(dot({}, {v}), dot({}, {v}), dot({}, {v}))",
        vec3_lit(m[0]),
        vec3_lit(m[1]),
        vec3_lit(m[2])
    )
}

static TONE_WGSL_STR: LazyLock<String> = LazyLock::new(|| {
    format!(
        r#"
fn tone_srgb_oetf(v: f32) -> f32 {{
    var lin = v;
    if (lin <= {srgb_cutoff}) {{
        return {srgb_slope} * lin;
    }}
    return {srgb_scale} * pow(lin, {srgb_gamma}) - {srgb_offset};
}}

fn tone_in_unit_cube(c: vec3<f32>) -> bool {{
    return all(c >= vec3<f32>(0.0)) && all(c <= vec3<f32>(1.0));
}}

{to_lms}
{from_lms}
fn tone_gamut_at(lms: vec3<f32>, l0: f32, t: f32, space: u32) -> vec3<f32> {{
    let x = vec3<f32>(l0) + t * (lms - vec3<f32>(l0));
    return tone_from_lms(x * x * x, space);
}}

fn tone_map_to_gamut(c: vec3<f32>, space: u32) -> vec3<f32> {{
    if (tone_in_unit_cube(c)) {{ return c; }}
    let lin_lms = tone_to_lms(c, space);
    let lms = sign(lin_lms) * pow(abs(lin_lms), vec3<f32>(1.0 / 3.0));
    let l0 = clamp(dot({oklab_l}, lms), 0.0, 1.0);
    var lo = 0.0;
    var hi = 1.0;
    for (var i = 0u; i < {gamut_steps}u; i = i + 1u) {{
        let mid = 0.5 * (lo + hi);
        if (tone_in_unit_cube(tone_gamut_at(lms, l0, mid, space))) {{
            lo = mid;
        }} else {{
            hi = mid;
        }}
    }}
    return tone_gamut_at(lms, l0, lo, space);
}}

fn tone_dither_hash(x: u32, y: u32, c: u32) -> f32 {{
    var h: u32 = (x * 0x8da6b343u) ^ (y * 0xd8163841u) ^ (c * 0xcb1ab31fu);
    h ^= h >> 16u;
    h = h * 0x7feb352du;
    h ^= h >> 15u;
    h = h * 0x846ca68bu;
    h ^= h >> 16u;
    return f32(h) / f32(0xffffffffu);
}}

fn tone_dither_u8(c: vec3<f32>, x: u32, y: u32) -> vec3<f32> {{
    let dr = (tone_dither_hash(x, y, 0u) - tone_dither_hash(x, y, 1u)) / 255.0;
    let dg = (tone_dither_hash(x, y, 2u) - tone_dither_hash(x, y, 3u)) / 255.0;
    let db = (tone_dither_hash(x, y, 4u) - tone_dither_hash(x, y, 5u)) / 255.0;
    return clamp(c + vec3<f32>(dr, dg, db), vec3<f32>(0.0), vec3<f32>(1.0));
}}

{to_output_space}
{from_output_space}
fn tone_srgb_eotf(v: f32) -> f32 {{
    let c = clamp(v, 0.0, 1.0);
    if (c <= 0.04045) {{
        return c / 12.92;
    }}
    return pow((c + 0.055) / 1.055, 2.4);
}}

fn tone_srgb_eotf3(c: vec3<f32>) -> vec3<f32> {{
    return vec3<f32>(tone_srgb_eotf(c.x), tone_srgb_eotf(c.y), tone_srgb_eotf(c.z));
}}

fn tone_srgb_oetf3(c: vec3<f32>) -> vec3<f32> {{
    return vec3<f32>(tone_srgb_oetf(c.x), tone_srgb_oetf(c.y), tone_srgb_oetf(c.z));
}}

{encode_display}
{decode_display}
fn tone_rgb_cs(c: vec3<f32>, space: u32) -> vec3<f32> {{
    let mapped = tone_map_to_gamut(tone_to_output_space(c, space), space);
    return vec3<f32>(
        tone_srgb_oetf(clamp(mapped.x, 0.0, 1.0)),
        tone_srgb_oetf(clamp(mapped.y, 0.0, 1.0)),
        tone_srgb_oetf(clamp(mapped.z, 0.0, 1.0)),
    );
}}

fn tone_store_display(c: vec3<f32>, space: u32, store: u32) -> vec3<f32> {{
    if (space == store) {{
        return tone_encode_display(c, space);
    }}
    let linear = tone_from_output_space(tone_srgb_eotf3(c), space);
    return tone_encode_display(tone_rgb_cs(linear, store), store);
}}

fn tone_apply_rgb(c: vec3<f32>) -> vec3<f32> {{
    return tone_rgb_cs(c, 0u);
}}

fn tone_below_gamut(c: vec3<f32>) -> bool {{
    return min(c.x, min(c.y, c.z)) < -1e-4;
}}

fn tone_is_out_of_gamut(c: vec3<f32>, space: u32) -> bool {{
    return tone_below_gamut(tone_to_output_space(c, space));
}}

fn warn_clip_alpha(c: vec3<f32>) -> f32 {{
    if (any(c >= vec3<f32>({clip_high}))) {{ return {alpha_highlight}; }}
    if (any(c <= vec3<f32>({clip_low}))) {{ return {alpha_shadow}; }}
    return 1.0;
}}
"#,
        alpha_highlight = crate::warn::ALPHA_HIGHLIGHT as f32 / 255.0,
        alpha_shadow = crate::warn::ALPHA_SHADOW as f32 / 255.0,
        clip_high = crate::warn::HIGHLIGHT_CLIP,
        clip_low = crate::warn::SHADOW_CLIP,
        srgb_cutoff = SRGB_OETF_LINEAR_CUTOFF,
        srgb_slope = SRGB_OETF_LINEAR_SLOPE,
        srgb_scale = SRGB_OETF_GAMMA_SCALE,
        srgb_gamma = SRGB_OETF_GAMMA,
        srgb_offset = SRGB_OETF_GAMMA_OFFSET,
        to_lms = per_space("tone_to_lms", |space| mat_apply(
            &lms_basis(space).to_lms,
            "c"
        )),
        from_lms = per_space("tone_from_lms", |space| mat_apply(
            &lms_basis(space).from_lms,
            "c"
        )),
        to_output_space = per_space("tone_to_output_space", |space| match space {
            OutputColorSpace::SRgb => "c".into(),
            _ => mat_apply(&space.spec().from_srgb_linear, "c"),
        }),
        from_output_space = per_space("tone_from_output_space", |space| match space {
            OutputColorSpace::SRgb => "c".into(),
            _ => mat_apply(&space.spec().to_srgb_linear, "c"),
        }),
        encode_display = per_space("tone_encode_display", |space| match space.spec().transfer {
            Transfer::Srgb => "c".into(),
            Transfer::Gamma(gamma) => format!(
                "pow(tone_srgb_eotf3(c), vec3<f32>({}))",
                f32_lit(1.0 / gamma)
            ),
        }),
        decode_display = per_space("tone_decode_display", |space| match space.spec().transfer {
            Transfer::Srgb => "c".into(),
            Transfer::Gamma(gamma) => format!(
                "tone_srgb_oetf3(pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>({})))",
                f32_lit(gamma)
            ),
        }),
        oklab_l = vec3_lit(OKLAB_L_WEIGHTS),
        gamut_steps = GAMUT_SEARCH_STEPS,
    )
});

pub fn tone_wgsl() -> &'static str {
    &TONE_WGSL_STR
}
