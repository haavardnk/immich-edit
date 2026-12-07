use super::super::bayer::cfa_channel;
use super::window::Window;
use multiversion::multiversion;

const EPS: f32 = 1e-5;
const EPS_SQ: f32 = 1e-10;

pub(super) fn interpolate(window: &mut Window) {
    directions(window);
    low_pass(window);
    green(window);
    diagonals(window);
    red_blue_at_red_blue(window);
    red_blue_at_green(window);
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn directions(win: &mut Window) {
    let ww = win.ww as isize;
    let n = win.width(3);
    for (_, b) in win.rows(3) {
        let c = &win.cfa;
        let n3 = at(c, b, -3 * ww, n);
        let n2 = at(c, b, -2 * ww, n);
        let n1 = at(c, b, -ww, n);
        let c0 = at(c, b, 0, n);
        let s1 = at(c, b, ww, n);
        let s2 = at(c, b, 2 * ww, n);
        let s3 = at(c, b, 3 * ww, n);
        let w3 = at(c, b, -3, n);
        let w2 = at(c, b, -2, n);
        let w1 = at(c, b, -1, n);
        let e1 = at(c, b, 1, n);
        let e2 = at(c, b, 2, n);
        let e3 = at(c, b, 3, n);
        let hv = &mut win.hpf_a[b..][..n];
        let hh = &mut win.hpf_b[b..][..n];
        for k in 0..n {
            hv[k] = square((n3[k] - n1[k] - s1[k] + s3[k]) - 3.0 * (n2[k] + s2[k]) + 6.0 * c0[k]);
            hh[k] = square((w3[k] - w1[k] - e1[k] + e3[k]) - 3.0 * (w2[k] + e2[k]) + 6.0 * c0[k]);
        }
    }
    let n = win.width(4);
    for (_, b) in win.rows(4) {
        let vn = at(&win.hpf_a, b, -ww, n);
        let v0 = at(&win.hpf_a, b, 0, n);
        let vs = at(&win.hpf_a, b, ww, n);
        let hw = at(&win.hpf_b, b, -1, n);
        let h0 = at(&win.hpf_b, b, 0, n);
        let he = at(&win.hpf_b, b, 1, n);
        let out = &mut win.vh[b..][..n];
        for k in 0..n {
            let v = (vn[k] + v0[k] + vs[k]).max(EPS_SQ);
            let h = (hw[k] + h0[k] + he[k]).max(EPS_SQ);
            out[k] = v / (v + h);
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn low_pass(win: &mut Window) {
    let ww = win.ww as isize;
    let n = win.width(3);
    for (_, b) in win.rows(3) {
        let c = &win.cfa;
        let nw = at(c, b, -ww - 1, n);
        let nn = at(c, b, -ww, n);
        let ne = at(c, b, -ww + 1, n);
        let ww_ = at(c, b, -1, n);
        let c0 = at(c, b, 0, n);
        let ee = at(c, b, 1, n);
        let sw = at(c, b, ww - 1, n);
        let ss = at(c, b, ww, n);
        let se = at(c, b, ww + 1, n);
        let out = &mut win.lpf_pq[b..][..n];
        for k in 0..n {
            out[k] = c0[k]
                + 0.5 * (nn[k] + ss[k] + ww_[k] + ee[k])
                + 0.25 * (nw[k] + ne[k] + sw[k] + se[k]);
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn green(win: &mut Window) {
    let len = win.ww * win.wh;
    win.green[..len].copy_from_slice(&win.cfa[..len]);
    let ww = win.ww as isize;
    let n = win.width(5);
    for (y, b) in win.rows(5) {
        let (c, lpf, vh) = (&win.cfa, &win.lpf_pq, &win.vh);
        let n4 = at(c, b, -4 * ww, n);
        let n3 = at(c, b, -3 * ww, n);
        let n2 = at(c, b, -2 * ww, n);
        let n1 = at(c, b, -ww, n);
        let c0 = at(c, b, 0, n);
        let s1 = at(c, b, ww, n);
        let s2 = at(c, b, 2 * ww, n);
        let s3 = at(c, b, 3 * ww, n);
        let s4 = at(c, b, 4 * ww, n);
        let w4 = at(c, b, -4, n);
        let w3 = at(c, b, -3, n);
        let w2 = at(c, b, -2, n);
        let w1 = at(c, b, -1, n);
        let e1 = at(c, b, 1, n);
        let e2 = at(c, b, 2, n);
        let e3 = at(c, b, 3, n);
        let e4 = at(c, b, 4, n);
        let l0 = at(lpf, b, 0, n);
        let ln = at(lpf, b, -2 * ww, n);
        let ls = at(lpf, b, 2 * ww, n);
        let lw = at(lpf, b, -2, n);
        let le = at(lpf, b, 2, n);
        let v0 = at(vh, b, 0, n);
        let vnw = at(vh, b, -ww - 1, n);
        let vne = at(vh, b, -ww + 1, n);
        let vsw = at(vh, b, ww - 1, n);
        let vse = at(vh, b, ww + 1, n);
        let tmp = &mut win.scratch[..n];
        for k in 0..n {
            let ratio = |j: f32| 1.0 + (l0[k] - j) / (EPS + l0[k] + j);
            let n_grad = EPS
                + (n1[k] - s1[k]).abs()
                + (c0[k] - n2[k]).abs()
                + (n1[k] - n3[k]).abs()
                + (n2[k] - n4[k]).abs();
            let s_grad = EPS
                + (n1[k] - s1[k]).abs()
                + (c0[k] - s2[k]).abs()
                + (s1[k] - s3[k]).abs()
                + (s2[k] - s4[k]).abs();
            let w_grad = EPS
                + (w1[k] - e1[k]).abs()
                + (c0[k] - w2[k]).abs()
                + (w1[k] - w3[k]).abs()
                + (w2[k] - w4[k]).abs();
            let e_grad = EPS
                + (w1[k] - e1[k]).abs()
                + (c0[k] - e2[k]).abs()
                + (e1[k] - e3[k]).abs()
                + (e2[k] - e4[k]).abs();
            let n_est = n1[k] * ratio(ln[k]);
            let s_est = s1[k] * ratio(ls[k]);
            let w_est = w1[k] * ratio(lw[k]);
            let e_est = e1[k] * ratio(le[k]);
            let v_est = (s_grad * n_est + n_grad * s_est) / (n_grad + s_grad);
            let h_est = (w_grad * e_est + e_grad * w_est) / (e_grad + w_grad);
            let disc = discriminate(v0[k], vnw[k], vne[k], vsw[k], vse[k]);
            tmp[k] = (disc * h_est + (1.0 - disc) * v_est).max(0.0);
        }
        let first = win.first_site(y, 5, false);
        let dst = &mut win.green[b..][..n];
        for k in (first..n).step_by(2) {
            dst[k] = win.scratch[k];
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn diagonals(win: &mut Window) {
    let ww = win.ww as isize;
    let (p1, q1) = (ww + 1, ww - 1);
    let n = win.width(5);
    for (_, b) in win.rows(5) {
        let c = &win.cfa;
        let c0 = at(c, b, 0, n);
        let pn3 = at(c, b, -3 * p1, n);
        let pn2 = at(c, b, -2 * p1, n);
        let pn1 = at(c, b, -p1, n);
        let ps1 = at(c, b, p1, n);
        let ps2 = at(c, b, 2 * p1, n);
        let ps3 = at(c, b, 3 * p1, n);
        let qn3 = at(c, b, -3 * q1, n);
        let qn2 = at(c, b, -2 * q1, n);
        let qn1 = at(c, b, -q1, n);
        let qs1 = at(c, b, q1, n);
        let qs2 = at(c, b, 2 * q1, n);
        let qs3 = at(c, b, 3 * q1, n);
        let hp = &mut win.hpf_a[b..][..n];
        let hq = &mut win.hpf_b[b..][..n];
        for k in 0..n {
            hp[k] =
                square((pn3[k] - pn1[k] - ps1[k] + ps3[k]) - 3.0 * (pn2[k] + ps2[k]) + 6.0 * c0[k]);
            hq[k] =
                square((qn3[k] - qn1[k] - qs1[k] + qs3[k]) - 3.0 * (qn2[k] + qs2[k]) + 6.0 * c0[k]);
        }
    }
    let n = win.width(6);
    for (_, b) in win.rows(6) {
        let pn = at(&win.hpf_a, b, -p1, n);
        let p0 = at(&win.hpf_a, b, 0, n);
        let ps = at(&win.hpf_a, b, p1, n);
        let qn = at(&win.hpf_b, b, -q1, n);
        let q0 = at(&win.hpf_b, b, 0, n);
        let qs = at(&win.hpf_b, b, q1, n);
        let out = &mut win.lpf_pq[b..][..n];
        for k in 0..n {
            let p = (pn[k] + p0[k] + ps[k]).max(EPS_SQ);
            let q = (qn[k] + q0[k] + qs[k]).max(EPS_SQ);
            out[k] = p / (p + q);
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn red_blue_at_red_blue(win: &mut Window) {
    let ww = win.ww as isize;
    let (p1, q1) = (ww + 1, ww - 1);
    let n = win.width(7);
    for (y, b) in win.rows(7) {
        let first = win.first_site(y, 7, false);
        let own = cfa_channel(&win.pattern, first + 7, y);
        let (o, g, pq) = (&win.cfa, &win.green, &win.lpf_pq);
        let opn3 = at(o, b, -3 * p1, n);
        let opn1 = at(o, b, -p1, n);
        let ops1 = at(o, b, p1, n);
        let ops3 = at(o, b, 3 * p1, n);
        let oqn3 = at(o, b, -3 * q1, n);
        let oqn1 = at(o, b, -q1, n);
        let oqs1 = at(o, b, q1, n);
        let oqs3 = at(o, b, 3 * q1, n);
        let g0 = at(g, b, 0, n);
        let gpn2 = at(g, b, -2 * p1, n);
        let gpn1 = at(g, b, -p1, n);
        let gps1 = at(g, b, p1, n);
        let gps2 = at(g, b, 2 * p1, n);
        let gqn2 = at(g, b, -2 * q1, n);
        let gqn1 = at(g, b, -q1, n);
        let gqs1 = at(g, b, q1, n);
        let gqs2 = at(g, b, 2 * q1, n);
        let d0 = at(pq, b, 0, n);
        let dnw = at(pq, b, -p1, n);
        let dne = at(pq, b, -q1, n);
        let dsw = at(pq, b, q1, n);
        let dse = at(pq, b, p1, n);
        let tmp = &mut win.scratch[..n];
        for k in 0..n {
            let disc = discriminate(d0[k], dnw[k], dne[k], dsw[k], dse[k]);
            let nw_grad = EPS
                + (opn1[k] - ops1[k]).abs()
                + (opn1[k] - opn3[k]).abs()
                + (g0[k] - gpn2[k]).abs();
            let ne_grad = EPS
                + (oqn1[k] - oqs1[k]).abs()
                + (oqn1[k] - oqn3[k]).abs()
                + (g0[k] - gqn2[k]).abs();
            let sw_grad = EPS
                + (oqn1[k] - oqs1[k]).abs()
                + (oqs1[k] - oqs3[k]).abs()
                + (g0[k] - gqs2[k]).abs();
            let se_grad = EPS
                + (opn1[k] - ops1[k]).abs()
                + (ops1[k] - ops3[k]).abs()
                + (g0[k] - gps2[k]).abs();
            let nw_est = opn1[k] - gpn1[k];
            let ne_est = oqn1[k] - gqn1[k];
            let sw_est = oqs1[k] - gqs1[k];
            let se_est = ops1[k] - gps1[k];
            let p_est = (nw_grad * se_est + se_grad * nw_est) / (nw_grad + se_grad);
            let q_est = (ne_grad * sw_est + sw_grad * ne_est) / (ne_grad + sw_grad);
            tmp[k] = (g0[k] + (1.0 - disc) * p_est + disc * q_est).max(0.0);
        }
        let (own_plane, other) = if own == 0 {
            (&mut win.red[b..][..n], &mut win.blue[b..][..n])
        } else {
            (&mut win.blue[b..][..n], &mut win.red[b..][..n])
        };
        let raw = &win.cfa[b..][..n];
        for k in (first..n).step_by(2) {
            own_plane[k] = raw[k];
            other[k] = win.scratch[k];
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn red_blue_at_green(win: &mut Window) {
    let ww = win.ww as isize;
    let n = win.width(10);
    for (y, b) in win.rows(10) {
        let (g, vh, r, bl) = (&win.green, &win.vh, &win.red, &win.blue);
        let g0 = at(g, b, 0, n);
        let gn2 = at(g, b, -2 * ww, n);
        let gn1 = at(g, b, -ww, n);
        let gs1 = at(g, b, ww, n);
        let gs2 = at(g, b, 2 * ww, n);
        let gw2 = at(g, b, -2, n);
        let gw1 = at(g, b, -1, n);
        let ge1 = at(g, b, 1, n);
        let ge2 = at(g, b, 2, n);
        let rn3 = at(r, b, -3 * ww, n);
        let rn1 = at(r, b, -ww, n);
        let rs1 = at(r, b, ww, n);
        let rs3 = at(r, b, 3 * ww, n);
        let rw3 = at(r, b, -3, n);
        let rw1 = at(r, b, -1, n);
        let re1 = at(r, b, 1, n);
        let re3 = at(r, b, 3, n);
        let bn3 = at(bl, b, -3 * ww, n);
        let bn1 = at(bl, b, -ww, n);
        let bs1 = at(bl, b, ww, n);
        let bs3 = at(bl, b, 3 * ww, n);
        let bw3 = at(bl, b, -3, n);
        let bw1 = at(bl, b, -1, n);
        let be1 = at(bl, b, 1, n);
        let be3 = at(bl, b, 3, n);
        let v0 = at(vh, b, 0, n);
        let vnw = at(vh, b, -ww - 1, n);
        let vne = at(vh, b, -ww + 1, n);
        let vsw = at(vh, b, ww - 1, n);
        let vse = at(vh, b, ww + 1, n);
        let (red_out, blue_out) = win.scratch.split_at_mut(win.ww);
        let (red_out, blue_out) = (&mut red_out[..n], &mut blue_out[..n]);
        for k in 0..n {
            let disc = discriminate(v0[k], vnw[k], vne[k], vsw[k], vse[k]);
            let n0 = EPS + (g0[k] - gn2[k]).abs();
            let s0 = EPS + (g0[k] - gs2[k]).abs();
            let w0 = EPS + (g0[k] - gw2[k]).abs();
            let e0 = EPS + (g0[k] - ge2[k]).abs();
            let estimate =
                |pn3: f32, pn1: f32, ps1: f32, ps3: f32, pw3: f32, pw1: f32, pe1: f32, pe3: f32| {
                    let n_grad = n0 + (pn1 - ps1).abs() + (pn1 - pn3).abs();
                    let s_grad = s0 + (ps1 - pn1).abs() + (ps1 - ps3).abs();
                    let w_grad = w0 + (pw1 - pe1).abs() + (pw1 - pw3).abs();
                    let e_grad = e0 + (pe1 - pw1).abs() + (pe1 - pe3).abs();
                    let n_est = pn1 - gn1[k];
                    let s_est = ps1 - gs1[k];
                    let w_est = pw1 - gw1[k];
                    let e_est = pe1 - ge1[k];
                    let v_est = (n_grad * s_est + s_grad * n_est) / (n_grad + s_grad);
                    let h_est = (e_grad * w_est + w_grad * e_est) / (e_grad + w_grad);
                    (g0[k] + (1.0 - disc) * v_est + disc * h_est).max(0.0)
                };
            red_out[k] = estimate(
                rn3[k], rn1[k], rs1[k], rs3[k], rw3[k], rw1[k], re1[k], re3[k],
            );
            blue_out[k] = estimate(
                bn3[k], bn1[k], bs1[k], bs3[k], bw3[k], bw1[k], be1[k], be3[k],
            );
        }
        let first = win.first_site(y, 10, true);
        let red = &mut win.red[b..][..n];
        let blue = &mut win.blue[b..][..n];
        let (red_out, blue_out) = win.scratch.split_at(win.ww);
        for k in (first..n).step_by(2) {
            red[k] = red_out[k];
            blue[k] = blue_out[k];
        }
    }
}

#[inline(always)]
fn square(v: f32) -> f32 {
    v * v
}

#[inline(always)]
fn discriminate(central: f32, nw: f32, ne: f32, sw: f32, se: f32) -> f32 {
    let around = 0.25 * (nw + ne + sw + se);
    if (0.5 - central).abs() < (0.5 - around).abs() {
        around
    } else {
        central
    }
}

#[inline(always)]
fn at(plane: &[f32], base: usize, offset: isize, n: usize) -> &[f32] {
    &plane[base.wrapping_add_signed(offset)..][..n]
}
