@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x);
    let y = i32(gid.y);
    if (!inside(x, y, 10)) { return; }
    let own = drv[at(x, y)];
    let threshold = min(min(own.x, own.y), min(own.z, own.w)) * THRESHOLD;
    var counts = vec4<u32>(0u);
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            counts = counts + select(vec4<u32>(0u), vec4<u32>(1u), drv[at(x + dx, y + dy)] <= vec4<f32>(threshold));
        }
    }
    homo[at(x, y)] = counts.x | (counts.y << 8u) | (counts.z << 16u) | (counts.w << 24u);
}
