@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x);
    let y = i32(gid.y);
    if (!inside(x, y, 8)) { return; }
    let i = phase(x, y);
    let g = green[at(x, y)];
    var r = g;
    var b = g;
    for (var d = 0u; d < 4u; d = d + 1u) {
        for (var slot = 0u; slot < SLOTS; slot = slot + 1u) {
            let tr = tap(i, 1u, d, slot);
            let nr = at(x + i32(tr.x), y + i32(tr.y));
            r[d] = r[d] + tr.z * (cfa[nr] - green[nr][d]);
            let tb = tap(i, 2u, d, slot);
            let nb = at(x + i32(tb.x), y + i32(tb.y));
            b[d] = b[d] + tb.z * (cfa[nb] - green[nb][d]);
        }
    }
    red[at(x, y)] = r;
    blue[at(x, y)] = b;
}
