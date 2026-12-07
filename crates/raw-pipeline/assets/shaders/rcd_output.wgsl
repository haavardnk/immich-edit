fn red_blue(x: i32, y: i32, want: u32) -> f32 {
    if (channel(x, y) == want) {
        return c(x, y);
    }
    return chroma[at(x, y)];
}

fn at_green(x: i32, y: i32, want: u32, disc: f32, grads: vec4<f32>) -> f32 {
    let pn3 = red_blue(x, y - 3, want);
    let pn1 = red_blue(x, y - 1, want);
    let ps1 = red_blue(x, y + 1, want);
    let ps3 = red_blue(x, y + 3, want);
    let pw3 = red_blue(x - 3, y, want);
    let pw1 = red_blue(x - 1, y, want);
    let pe1 = red_blue(x + 1, y, want);
    let pe3 = red_blue(x + 3, y, want);
    let n_grad = grads.x + abs(pn1 - ps1) + abs(pn1 - pn3);
    let s_grad = grads.y + abs(ps1 - pn1) + abs(ps1 - ps3);
    let w_grad = grads.z + abs(pw1 - pe1) + abs(pw1 - pw3);
    let e_grad = grads.w + abs(pe1 - pw1) + abs(pe1 - pe3);
    let n_est = pn1 - g(x, y - 1);
    let s_est = ps1 - g(x, y + 1);
    let w_est = pw1 - g(x - 1, y);
    let e_est = pe1 - g(x + 1, y);
    let v_est = (n_grad * s_est + s_grad * n_est) / (n_grad + s_grad);
    let h_est = (e_grad * w_est + w_grad * e_est) / (e_grad + w_grad);
    return max(g(x, y) + (1.0 - disc) * v_est + disc * h_est, 0.0);
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= p.size.x || gid.y >= p.size.y) { return; }
    let x = i32(gid.x) + PAD;
    let y = i32(gid.y) + PAD;
    var rgb = vec3<f32>(red_blue(x, y, 0u), g(x, y), red_blue(x, y, 2u));
    if (channel(x, y) == 1u) {
        let g0 = g(x, y);
        let grads = vec4<f32>(
            EPS + abs(g0 - g(x, y - 2)),
            EPS + abs(g0 - g(x, y + 2)),
            EPS + abs(g0 - g(x - 2, y)),
            EPS + abs(g0 - g(x + 2, y)),
        );
        let disc = discriminate(
            vh[at(x, y)],
            vh[at(x - 1, y - 1)],
            vh[at(x + 1, y - 1)],
            vh[at(x - 1, y + 1)],
            vh[at(x + 1, y + 1)],
        );
        rgb = vec3<f32>(at_green(x, y, 0u, disc, grads), g0, at_green(x, y, 2u, disc, grads));
    }
    let unscale = vec3<f32>(1.0) / p.gains;
    textureStore(rgb_out, vec2<i32>(gid.xy), vec4<f32>(clamp(rgb * unscale, vec3<f32>(0.0), vec3<f32>(RAW_LINEAR_CEILING)), 1.0));
}
