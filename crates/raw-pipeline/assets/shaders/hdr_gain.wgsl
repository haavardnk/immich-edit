struct HdrGainParams {
    dims: vec4<u32>,
    to_pp: array<vec4<f32>, 3>,
    flags: vec4<u32>,
    curve: array<vec4<f32>, 2>,
    tone_lut: array<vec4<f32>, 64>,
};

@group(0) @binding(0) var<uniform> p: HdrGainParams;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var lut_tex: texture_3d<f32>;
@group(0) @binding(3) var gain_tex: texture_storage_2d<r32float, write>;

// HUESAT_TABLE_INJECT

// PROFILE_TONE_LUT_INJECT

fn to_pp(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(p.to_pp[0].xyz, c),
        dot(p.to_pp[1].xyz, c),
        dot(p.to_pp[2].xyz, c),
    );
}

fn log2_gain(m: f32) -> f32 {
    let knee = p.curve[0];
    let shape = p.curve[1];
    if (!(m > knee.x)) {
        return 0.0;
    }
    let d = log2(m) - knee.y;
    let hdr = knee.z + knee.w * (1.0 - exp(-(shape.x * d + shape.y * d * d)));
    let clipped = min(m, 1.0);
    let sdr = select(clipped, tone_lut_sample(clipped), p.flags.y == 1u);
    return max(hdr - log2(sdr), 0.0);
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = textureDimensions(gain_tex);
    if (gid.x >= size.x || gid.y >= size.y) { return; }
    let coord = vec2<i32>(i32(gid.x), i32(gid.y));
    var pp = to_pp(textureLoad(src_tex, coord, 0).rgb);
    if (p.flags.x == 1u) {
        let scale = max(max(pp.r, max(pp.g, pp.b)), 1.0);
        pp = huesat_map(lut_tex, p.dims, pp / scale, true) * scale;
    }
    let m = max(pp.r, max(pp.g, pp.b));
    textureStore(gain_tex, coord, vec4<f32>(log2_gain(m), 0.0, 0.0, 0.0));
}
