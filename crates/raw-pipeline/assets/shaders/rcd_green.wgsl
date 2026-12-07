fn lpf(x: i32, y: i32) -> f32 {
    return c(x, y)
        + 0.5 * (c(x, y - 1) + c(x, y + 1) + c(x - 1, y) + c(x + 1, y))
        + 0.25 * (c(x - 1, y - 1) + c(x + 1, y - 1) + c(x - 1, y + 1) + c(x + 1, y + 1));
}

fn ratio(l0: f32, j: f32) -> f32 {
    return 1.0 + (l0 - j) / (EPS + l0 + j);
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x);
    let y = i32(gid.y);
    if (x >= padded_w() || y >= padded_h()) { return; }
    let c0 = c(x, y);
    if (!inside(x, y, 5) || channel(x, y) == 1u) {
        green[at(x, y)] = c0;
        return;
    }
    let n1 = c(x, y - 1);
    let n2 = c(x, y - 2);
    let n3 = c(x, y - 3);
    let n4 = c(x, y - 4);
    let s1 = c(x, y + 1);
    let s2 = c(x, y + 2);
    let s3 = c(x, y + 3);
    let s4 = c(x, y + 4);
    let w1 = c(x - 1, y);
    let w2 = c(x - 2, y);
    let w3 = c(x - 3, y);
    let w4 = c(x - 4, y);
    let e1 = c(x + 1, y);
    let e2 = c(x + 2, y);
    let e3 = c(x + 3, y);
    let e4 = c(x + 4, y);
    let n_grad = EPS + abs(n1 - s1) + abs(c0 - n2) + abs(n1 - n3) + abs(n2 - n4);
    let s_grad = EPS + abs(n1 - s1) + abs(c0 - s2) + abs(s1 - s3) + abs(s2 - s4);
    let w_grad = EPS + abs(w1 - e1) + abs(c0 - w2) + abs(w1 - w3) + abs(w2 - w4);
    let e_grad = EPS + abs(w1 - e1) + abs(c0 - e2) + abs(e1 - e3) + abs(e2 - e4);
    let l0 = lpf(x, y);
    let n_est = n1 * ratio(l0, lpf(x, y - 2));
    let s_est = s1 * ratio(l0, lpf(x, y + 2));
    let w_est = w1 * ratio(l0, lpf(x - 2, y));
    let e_est = e1 * ratio(l0, lpf(x + 2, y));
    let v_est = (s_grad * n_est + n_grad * s_est) / (n_grad + s_grad);
    let h_est = (w_grad * e_est + e_grad * w_est) / (e_grad + w_grad);
    let disc = discriminate(
        vh[at(x, y)],
        vh[at(x - 1, y - 1)],
        vh[at(x + 1, y - 1)],
        vh[at(x - 1, y + 1)],
        vh[at(x + 1, y + 1)],
    );
    green[at(x, y)] = max(disc * h_est + (1.0 - disc) * v_est, 0.0);
}
