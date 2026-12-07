fn hpf_v(x: i32, y: i32) -> f32 {
    return square((c(x, y - 3) - c(x, y - 1) - c(x, y + 1) + c(x, y + 3))
        - 3.0 * (c(x, y - 2) + c(x, y + 2)) + 6.0 * c(x, y));
}

fn hpf_h(x: i32, y: i32) -> f32 {
    return square((c(x - 3, y) - c(x - 1, y) - c(x + 1, y) + c(x + 3, y))
        - 3.0 * (c(x - 2, y) + c(x + 2, y)) + 6.0 * c(x, y));
}

fn hpf_p(x: i32, y: i32) -> f32 {
    return square((c(x - 3, y - 3) - c(x - 1, y - 1) - c(x + 1, y + 1) + c(x + 3, y + 3))
        - 3.0 * (c(x - 2, y - 2) + c(x + 2, y + 2)) + 6.0 * c(x, y));
}

fn hpf_q(x: i32, y: i32) -> f32 {
    return square((c(x + 3, y - 3) - c(x + 1, y - 1) - c(x - 1, y + 1) + c(x - 3, y + 3))
        - 3.0 * (c(x + 2, y - 2) + c(x - 2, y + 2)) + 6.0 * c(x, y));
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x);
    let y = i32(gid.y);
    if (!inside(x, y, 4)) { return; }
    let v = max(hpf_v(x, y - 1) + hpf_v(x, y) + hpf_v(x, y + 1), EPS_SQ);
    let h = max(hpf_h(x - 1, y) + hpf_h(x, y) + hpf_h(x + 1, y), EPS_SQ);
    vh[at(x, y)] = v / (v + h);
    if (!inside(x, y, 6)) { return; }
    let dp = max(hpf_p(x - 1, y - 1) + hpf_p(x, y) + hpf_p(x + 1, y + 1), EPS_SQ);
    let dq = max(hpf_q(x + 1, y - 1) + hpf_q(x, y) + hpf_q(x - 1, y + 1), EPS_SQ);
    pq[at(x, y)] = dp / (dp + dq);
}
