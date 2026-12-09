fn in_phase(i: i32, n: i32) -> i32 {
    if (i < 0) {
        return i + 6 * ((5 - i) / 6);
    }
    if (i >= n) {
        return i - 6 * ((i - n) / 6 + 1);
    }
    return i;
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x);
    let y = i32(gid.y);
    if (x >= padded_w() || y >= padded_h()) { return; }
    let sx = in_phase(x - PAD, i32(p.size.x));
    let sy = in_phase(y - PAD, i32(p.size.y));
    let raw = raw_in[u32(sy) * p.size.x + u32(sx)];
    cfa[at(x, y)] = max(raw, 0.0) * p.gains[channel(x, y)];
}
