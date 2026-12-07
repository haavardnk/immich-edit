@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x);
    let y = i32(gid.y);
    if (!inside(x, y, 7) || channel(x, y) == 1u) { return; }
    let opn1 = c(x - 1, y - 1);
    let ops1 = c(x + 1, y + 1);
    let opn3 = c(x - 3, y - 3);
    let ops3 = c(x + 3, y + 3);
    let oqn1 = c(x + 1, y - 1);
    let oqs1 = c(x - 1, y + 1);
    let oqn3 = c(x + 3, y - 3);
    let oqs3 = c(x - 3, y + 3);
    let g0 = g(x, y);
    let nw_grad = EPS + abs(opn1 - ops1) + abs(opn1 - opn3) + abs(g0 - g(x - 2, y - 2));
    let ne_grad = EPS + abs(oqn1 - oqs1) + abs(oqn1 - oqn3) + abs(g0 - g(x + 2, y - 2));
    let sw_grad = EPS + abs(oqn1 - oqs1) + abs(oqs1 - oqs3) + abs(g0 - g(x - 2, y + 2));
    let se_grad = EPS + abs(opn1 - ops1) + abs(ops1 - ops3) + abs(g0 - g(x + 2, y + 2));
    let nw_est = opn1 - g(x - 1, y - 1);
    let ne_est = oqn1 - g(x + 1, y - 1);
    let sw_est = oqs1 - g(x - 1, y + 1);
    let se_est = ops1 - g(x + 1, y + 1);
    let p_est = (nw_grad * se_est + se_grad * nw_est) / (nw_grad + se_grad);
    let q_est = (ne_grad * sw_est + sw_grad * ne_est) / (ne_grad + sw_grad);
    let disc = discriminate(
        pq[at(x, y)],
        pq[at(x - 1, y - 1)],
        pq[at(x + 1, y - 1)],
        pq[at(x - 1, y + 1)],
        pq[at(x + 1, y + 1)],
    );
    chroma[at(x, y)] = max(g0 + (1.0 - disc) * p_est + disc * q_est, 0.0);
}
