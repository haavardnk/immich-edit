use super::bayer::{bilinear, bilinear_pixel, cfa_channel, parse_cfa};
use crate::tone::shared::RAW_LINEAR_CEILING;
use multiversion::multiversion;
use rayon::prelude::*;

pub fn malvar_he_cutler(data: &[f32], w: usize, h: usize, cfa_pattern: &str) -> Vec<f32> {
    if w < 5 || h < 5 {
        return bilinear(data, w, h, cfa_pattern);
    }
    let cfa = parse_cfa(cfa_pattern);
    let mut out = vec![0.0f32; w * h * 3];
    out.par_chunks_exact_mut(w * 3).enumerate().for_each_init(
        || MhcKernels::new(w - 4),
        |kernels, (y, row)| mhc_row(data, w, h, &cfa, y, row, kernels),
    );
    out
}

struct MhcKernels {
    h: Vec<f32>,
    v: Vec<f32>,
    g: Vec<f32>,
    opp: Vec<f32>,
}

impl MhcKernels {
    fn new(n: usize) -> Self {
        Self {
            h: vec![0.0; n],
            v: vec![0.0; n],
            g: vec![0.0; n],
            opp: vec![0.0; n],
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn mhc_row(
    data: &[f32],
    w: usize,
    h: usize,
    cfa: &[u8; 4],
    y: usize,
    row: &mut [f32],
    k: &mut MhcKernels,
) {
    let bilinear_at = |row: &mut [f32], x: usize| {
        let rgb = bilinear_pixel(data, w, h, cfa, x, y);
        row[x * 3..x * 3 + 3].copy_from_slice(&rgb);
    };
    if y < 2 || y >= h - 2 {
        (0..w).for_each(|x| bilinear_at(row, x));
        return;
    }
    let n = w - 4;
    let line = |dy: usize| &data[(y + dy - 2) * w..][..w];
    let up2 = &line(0)[2..n + 2];
    let down2 = &line(4)[2..n + 2];
    let up = line(1);
    let down = line(3);
    let mid = line(2);
    let ul = &up[1..n + 1];
    let uc = &up[2..n + 2];
    let ur = &up[3..n + 3];
    let dl = &down[1..n + 1];
    let dc = &down[2..n + 2];
    let dr = &down[3..n + 3];
    let m0 = &mid[..n];
    let m1 = &mid[1..n + 1];
    let m2 = &mid[2..n + 2];
    let m3 = &mid[3..n + 3];
    let m4 = &mid[4..n + 4];
    let kh = &mut k.h[..n];
    let kv = &mut k.v[..n];
    let kg = &mut k.g[..n];
    let kopp = &mut k.opp[..n];
    for i in 0..n {
        let c = m2[i];
        let n1 = m1[i] + m3[i];
        let n2 = uc[i] + dc[i];
        let d2 = m0[i] + m4[i];
        let d2v = up2[i] + down2[i];
        let diag = ul[i] + ur[i] + dl[i] + dr[i];
        kh[i] = ((n1 * 4.0 + c * 5.0 - d2 - diag + d2v * 0.5) / 8.0).clamp(0.0, RAW_LINEAR_CEILING);
        kv[i] = ((n2 * 4.0 + c * 5.0 - d2v - diag + d2 * 0.5) / 8.0).clamp(0.0, RAW_LINEAR_CEILING);
        let n4 = m1[i] + m3[i] + uc[i] + dc[i];
        let dplus = m0[i] + m4[i] + up2[i] + down2[i];
        kg[i] = ((n4 * 2.0 + c * 4.0 - dplus) / 8.0).clamp(0.0, RAW_LINEAR_CEILING);
        kopp[i] = ((diag * 2.0 + c * 6.0 - (m0[i] + m4[i] + up2[i] + down2[i]) * 1.5) / 8.0)
            .clamp(0.0, RAW_LINEAR_CEILING);
    }
    let class = |parity: usize| {
        (
            cfa_channel(cfa, parity, y),
            cfa_channel(cfa, parity + 1, y),
            cfa_channel(cfa, parity, y + 1),
        )
    };
    let classes = [class(0), class(1)];
    for (i, px) in row[6..(w - 2) * 3]
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (own, row_ch, col_ch) = classes[i & 1];
        if own == 1 {
            px[row_ch] = kh[i];
            px[col_ch] = kv[i];
            px[1] = m2[i];
        } else {
            px[1] = kg[i];
            px[2 - own] = kopp[i];
            px[own] = m2[i];
        }
    }
    [0, 1, w - 2, w - 1]
        .into_iter()
        .for_each(|x| bilinear_at(row, x));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_bayer(value: f32, w: usize, h: usize) -> Vec<f32> {
        vec![value; w * h]
    }

    #[test]
    fn mhc_reconstructs_flat_image() {
        let w = 16;
        let h = 16;
        let data = flat_bayer(0.5, w, h);
        let out = malvar_he_cutler(&data, w, h, "RGGB");
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let off = (y * w + x) * 3;
                if (out[off] - 0.5).abs() > 1e-4
                    || (out[off + 1] - 0.5).abs() > 1e-4
                    || (out[off + 2] - 0.5).abs() > 1e-4
                {
                    panic!("non-flat at {x},{y}: {:?}", &out[off..off + 3]);
                }
            }
        }
    }

    #[test]
    fn mhc_matches_size() {
        let w = 8;
        let h = 8;
        let data = flat_bayer(0.3, w, h);
        let out = malvar_he_cutler(&data, w, h, "RGGB");
        if out.len() != w * h * 3 {
            panic!("size mismatch");
        }
    }

    #[test]
    fn mhc_preserves_highlight_headroom() {
        let w = 16;
        let h = 16;
        let data = flat_bayer(2.5, w, h);
        let out = malvar_he_cutler(&data, w, h, "RGGB");
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let off = (y * w + x) * 3;
                for c in 0..3 {
                    if (out[off + c] - 2.5).abs() > 1e-3 {
                        panic!("clamped headroom at {x},{y} c{c}: {}", out[off + c]);
                    }
                }
            }
        }
    }

    fn mhc_pixel_reference(data: &[f32], w: usize, cfa: &[u8; 4], x: usize, y: usize) -> [f32; 3] {
        let p = |dx: i32, dy: i32| data[(y as i32 + dy) as usize * w + (x as i32 + dx) as usize];
        let own = cfa_channel(cfa, x, y);
        let c = p(0, 0);
        let clamp = |v: f32| v.clamp(0.0, RAW_LINEAR_CEILING);
        let diag = p(-1, -1) + p(1, -1) + p(-1, 1) + p(1, 1);
        let mut rgb = [0.0; 3];
        if own == 1 {
            let n1 = p(-1, 0) + p(1, 0);
            let n2 = p(0, -1) + p(0, 1);
            let d2 = p(-2, 0) + p(2, 0);
            let d2v = p(0, -2) + p(0, 2);
            rgb[cfa_channel(cfa, x + 1, y)] =
                clamp((n1 * 4.0 + c * 5.0 - d2 - diag + d2v * 0.5) / 8.0);
            rgb[cfa_channel(cfa, x, y + 1)] =
                clamp((n2 * 4.0 + c * 5.0 - d2v - diag + d2 * 0.5) / 8.0);
            rgb[1] = c;
        } else {
            let n4 = p(-1, 0) + p(1, 0) + p(0, -1) + p(0, 1);
            let dplus = p(-2, 0) + p(2, 0) + p(0, -2) + p(0, 2);
            rgb[1] = clamp((n4 * 2.0 + c * 4.0 - dplus) / 8.0);
            rgb[2 - own] = clamp((diag * 2.0 + c * 6.0 - dplus * 1.5) / 8.0);
            rgb[own] = c;
        }
        rgb
    }

    #[test]
    fn mhc_rows_match_the_per_pixel_formula_bit_for_bit() {
        let w = 133;
        let h = 29;
        let data: Vec<f32> = Vec::from_fn(w * h, |i| {
            ((i as u32).wrapping_mul(2_654_435_761) >> 12) as f32 / 1_048_576.0
        });
        for pattern in ["RGGB", "BGGR", "GRBG", "GBRG"] {
            let cfa = parse_cfa(pattern);
            let out = malvar_he_cutler(&data, w, h, pattern);
            let interior = (2..h - 2).flat_map(|y| (2..w - 2).map(move |x| (x, y)));
            let border = (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .filter(|&(x, y)| x < 2 || y < 2 || x >= w - 2 || y >= h - 2);
            for (x, y) in interior {
                let got = &out[(y * w + x) * 3..][..3];
                if got != mhc_pixel_reference(&data, w, &cfa, x, y) {
                    panic!("{pattern}: interior pixel {x},{y} differs");
                }
            }
            for (x, y) in border {
                let got = &out[(y * w + x) * 3..][..3];
                if got != bilinear_pixel(&data, w, h, &cfa, x, y) {
                    panic!("{pattern}: border pixel {x},{y} differs");
                }
            }
        }
    }
}
