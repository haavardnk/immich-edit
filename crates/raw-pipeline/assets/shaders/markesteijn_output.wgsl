fn unpack(word: u32) -> vec4<f32> {
    return vec4<f32>(
        f32(word & 255u),
        f32((word >> 8u) & 255u),
        f32((word >> 16u) & 255u),
        f32(word >> 24u),
    );
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= p.size.x || gid.y >= p.size.y) { return; }
    let x = i32(gid.x) + PAD;
    let y = i32(gid.y) + PAD;
    var sums = vec4<f32>(0.0);
    for (var dy = -2; dy <= 2; dy = dy + 1) {
        for (var dx = -2; dx <= 2; dx = dx + 1) {
            sums = sums + unpack(homo[at(x + dx, y + dy)]);
        }
    }
    let best = max(max(sums.x, sums.y), max(sums.z, sums.w));
    let keep = best - floor(best * 0.125);
    let take = select(vec4<f32>(0.0), vec4<f32>(1.0), sums >= vec4<f32>(keep));
    let i = at(x, y);
    let count = dot(take, vec4<f32>(1.0));
    let rgb = vec3<f32>(dot(take, red[i]), dot(take, green[i]), dot(take, blue[i])) / count;
    let unscale = vec3<f32>(1.0) / p.gains;
    textureStore(rgb_out, vec2<i32>(i32(gid.x), i32(gid.y)), vec4<f32>(clamp(rgb * unscale, vec3<f32>(0.0), vec3<f32>(RAW_LINEAR_CEILING)), 1.0));
}
