@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x);
    let y = i32(gid.y);
    if (!inside(x, y, 4)) { return; }
    var low = 3.4e38;
    var high = -3.4e38;
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            if (channel(x + dx, y + dy) == 1u) {
                let v = cfa[at(x + dx, y + dy)];
                low = min(low, v);
                high = max(high, v);
            }
        }
    }
    let i = phase(x, y);
    var out = vec4<f32>(0.0);
    for (var d = 0u; d < 4u; d = d + 1u) {
        var sum = 0.0;
        for (var slot = 0u; slot < SLOTS; slot = slot + 1u) {
            let t = tap(i, 0u, d, slot);
            sum = sum + t.z * cfa[at(x + i32(t.x), y + i32(t.y))];
        }
        out[d] = min(max(sum, low), high);
    }
    green[at(x, y)] = out;
}
