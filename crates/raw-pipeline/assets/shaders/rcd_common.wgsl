struct RcdParams {
    size: vec2<u32>,
    cfa: vec4<u32>,
    gains: vec3<f32>,
};

const EPS: f32 = 1e-5;
const EPS_SQ: f32 = 1e-10;
const RAW_LINEAR_CEILING: f32 = 4.0;

@group(0) @binding(0) var<uniform> p: RcdParams;
@group(0) @binding(1) var<storage, read> raw_in: array<f32>;
@group(0) @binding(2) var<storage, read_write> cfa: array<f32>;
@group(0) @binding(3) var<storage, read_write> vh: array<f32>;
@group(0) @binding(4) var<storage, read_write> pq: array<f32>;
@group(0) @binding(5) var<storage, read_write> green: array<f32>;
@group(0) @binding(6) var<storage, read_write> chroma: array<f32>;
@group(0) @binding(7) var rgb_out: texture_storage_2d<rgba16float, write>;

fn padded_w() -> i32 {
    return i32(p.size.x) + 2 * PAD;
}

fn padded_h() -> i32 {
    return i32(p.size.y) + 2 * PAD;
}

fn at(x: i32, y: i32) -> u32 {
    return u32(y * padded_w() + x);
}

fn channel(x: i32, y: i32) -> u32 {
    return p.cfa[u32((y & 1) * 2 + (x & 1))];
}

fn inside(x: i32, y: i32, margin: i32) -> bool {
    return x >= margin && y >= margin && x < padded_w() - margin && y < padded_h() - margin;
}

fn c(x: i32, y: i32) -> f32 {
    return cfa[at(x, y)];
}

fn g(x: i32, y: i32) -> f32 {
    return green[at(x, y)];
}

fn square(v: f32) -> f32 {
    return v * v;
}

fn discriminate(central: f32, nw: f32, ne: f32, sw: f32, se: f32) -> f32 {
    let around = 0.25 * (nw + ne + sw + se);
    if (abs(0.5 - central) < abs(0.5 - around)) {
        return around;
    }
    return central;
}
