fn tone_lut_get(k: i32) -> f32 {
    let v = p.tone_lut[k / 4];
    let m = k % 4;
    if (m == 0) { return v.x; }
    if (m == 1) { return v.y; }
    if (m == 2) { return v.z; }
    return v.w;
}

fn tone_lut_sample(x: f32) -> f32 {
    let pos = clamp(x, 0.0, 1.0) * 255.0;
    let i0 = i32(floor(pos));
    let i1 = min(i0 + 1, 255);
    let f = pos - f32(i0);
    return mix(tone_lut_get(i0), tone_lut_get(i1), f);
}
