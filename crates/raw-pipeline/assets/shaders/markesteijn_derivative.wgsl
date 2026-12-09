fn ypbpr(i: u32, d: u32) -> vec3<f32> {
    let r = sqrt(max(red[i][d], 0.0));
    let g = sqrt(max(green[i][d], 0.0));
    let b = sqrt(max(blue[i][d], 0.0));
    let luma = 0.2627 * r + 0.6780 * g + 0.0593 * b;
    return vec3<f32>(luma, (b - luma) * 0.5643, (r - luma) * 0.6781);
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x);
    let y = i32(gid.y);
    if (!inside(x, y, 9)) { return; }
    var out = vec4<f32>(0.0);
    for (var d = 0u; d < 4u; d = d + 1u) {
        let s = direction(d);
        let curve = 2.0 * ypbpr(at(x, y), d) - ypbpr(at(x + s.x, y + s.y), d)
            - ypbpr(at(x - s.x, y - s.y), d);
        out[d] = dot(curve, curve);
    }
    drv[at(x, y)] = out;
}
