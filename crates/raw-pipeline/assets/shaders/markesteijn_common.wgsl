struct XtransParams {
    size: vec2<u32>,
    pattern: array<vec4<u32>, 9>,
    gains: vec3<f32>,
};

const RAW_LINEAR_CEILING: f32 = 4.0;
const THRESHOLD: f32 = 16.0;

@group(0) @binding(0) var<uniform> p: XtransParams;
@group(0) @binding(1) var<storage, read> raw_in: array<f32>;
@group(0) @binding(2) var<storage, read> taps: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> cfa: array<f32>;
@group(0) @binding(4) var<storage, read_write> green: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read_write> red: array<vec4<f32>>;
@group(0) @binding(6) var<storage, read_write> blue: array<vec4<f32>>;
@group(0) @binding(7) var<storage, read_write> drv: array<vec4<f32>>;
@group(0) @binding(8) var<storage, read_write> homo: array<u32>;
@group(0) @binding(9) var rgb_out: texture_storage_2d<rgba16float, write>;

fn padded_w() -> i32 {
    return i32(p.size.x) + 2 * PAD;
}

fn padded_h() -> i32 {
    return i32(p.size.y) + 2 * PAD;
}

fn at(x: i32, y: i32) -> u32 {
    return u32(y * padded_w() + x);
}

fn phase(x: i32, y: i32) -> u32 {
    return u32((y % 6) * 6 + (x % 6));
}

fn channel(x: i32, y: i32) -> u32 {
    let i = phase(x, y);
    return p.pattern[i / 4u][i % 4u];
}

fn inside(x: i32, y: i32, margin: i32) -> bool {
    return x >= margin && y >= margin && x < padded_w() - margin && y < padded_h() - margin;
}

fn tap(i: u32, family: u32, d: u32, slot: u32) -> vec4<f32> {
    return taps[((i * 4u + d) * 3u + family) * SLOTS + slot];
}

fn direction(d: u32) -> vec2<i32> {
    switch d {
        case 0u: { return vec2<i32>(1, 0); }
        case 1u: { return vec2<i32>(0, 1); }
        case 2u: { return vec2<i32>(1, 1); }
        default: { return vec2<i32>(1, -1); }
    }
}
