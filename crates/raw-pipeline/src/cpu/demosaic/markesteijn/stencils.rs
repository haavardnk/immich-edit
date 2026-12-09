use super::super::xtrans::{XTRANS_DIM, XTRANS_LEN, xtrans_channel};

pub(crate) const DIRECTIONS: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
pub(crate) const LINE_REACH: i32 = 4;
const CUBIC: f32 = 1.0 / 6.0;
const CURVATURE: f32 = 1.25;
const ALONG: f32 = 2.0;
const DIAGONAL: f32 = 0.5;
const LINE_SHARE: f32 = 0.5;
pub const SLOTS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tap {
    pub dx: i32,
    pub dy: i32,
    pub weight: f32,
}

pub(crate) struct Stencils {
    pub green: Vec<[Vec<Tap>; 4]>,
    pub chroma: Vec<[[Vec<Tap>; 2]; 4]>,
}

impl Stencils {
    pub(crate) fn new(pattern: &[u8; XTRANS_LEN]) -> Self {
        let site = Site { pattern };
        Self {
            green: Vec::from_fn(XTRANS_LEN, |phase| {
                DIRECTIONS.map(|dir| site.green(phase_xy(phase), dir))
            }),
            chroma: Vec::from_fn(XTRANS_LEN, |phase| {
                DIRECTIONS.map(|dir| [0, 2].map(|ch| site.chroma(phase_xy(phase), dir, ch)))
            }),
        }
    }
}

#[cfg(feature = "native")]
impl Stencils {
    pub(crate) fn gpu_table(&self) -> Vec<[f32; 4]> {
        let mut table = vec![[0.0f32; 4]; XTRANS_LEN * 4 * 3 * SLOTS];
        for phase in 0..XTRANS_LEN {
            for d in 0..4 {
                let families = [
                    &self.green[phase][d],
                    &self.chroma[phase][d][0],
                    &self.chroma[phase][d][1],
                ];
                for (family, taps) in families.into_iter().enumerate() {
                    let mut taps = taps.clone();
                    taps.sort_by_key(|t| (t.dy, t.dx));
                    let base = ((phase * 4 + d) * 3 + family) * SLOTS;
                    for (slot, t) in taps.iter().take(SLOTS).enumerate() {
                        table[base + slot] = [t.dx as f32, t.dy as f32, t.weight, 0.0];
                    }
                }
            }
        }
        table
    }
}

fn phase_xy(phase: usize) -> (i32, i32) {
    ((phase % XTRANS_DIM) as i32, (phase / XTRANS_DIM) as i32)
}

fn tap(dx: i32, dy: i32, weight: f32) -> Tap {
    Tap { dx, dy, weight }
}

struct Site<'a> {
    pattern: &'a [u8; XTRANS_LEN],
}

impl Site<'_> {
    fn channel(&self, (x, y): (i32, i32)) -> usize {
        let period = XTRANS_DIM as i32;
        xtrans_channel(
            self.pattern,
            x.rem_euclid(period) as usize,
            y.rem_euclid(period) as usize,
        )
    }

    fn nearest(&self, (x, y): (i32, i32), (dx, dy): (i32, i32), want: usize) -> Option<i32> {
        (1..=LINE_REACH).find(|&k| self.channel((x + k * dx, y + k * dy)) == want)
    }

    fn green(&self, at: (i32, i32), dir: (i32, i32)) -> Vec<Tap> {
        let own = self.channel(at);
        if own == 1 {
            return vec![tap(0, 0, 1.0)];
        }
        let (dx, dy) = dir;
        let back = (-dx, -dy);
        let (Some(a), Some(b)) = (self.nearest(at, dir, 1), self.nearest(at, back, 1)) else {
            return vec![tap(0, 0, 1.0)];
        };
        let along = |k: i32, weight: f32| tap(k * dx, k * dy, weight);
        let far_green = |k: i32| self.channel((at.0 + k * dx, at.1 + k * dy)) == 1;
        if a == 1 && b == 1 {
            if far_green(2) && far_green(-2) {
                return vec![
                    along(-2, -CUBIC),
                    along(-1, 0.5 + CUBIC),
                    along(1, 0.5 + CUBIC),
                    along(2, -CUBIC),
                ];
            }
            return vec![along(-1, 0.5), along(1, 0.5)];
        }
        let (af, bf) = (a as f32, b as f32);
        let mut taps = vec![along(-b, af / (af + bf)), along(a, bf / (af + bf))];
        if let (Some(q), Some(p)) = (self.nearest(at, dir, own), self.nearest(at, back, own)) {
            let (qf, pf) = (q as f32, p as f32);
            let bend = CURVATURE * af * bf / (pf + qf);
            taps.extend([
                along(-p, -bend / pf),
                along(0, bend * (1.0 / pf + 1.0 / qf)),
                along(q, -bend / qf),
            ]);
        }
        taps
    }

    fn chroma(&self, at: (i32, i32), (dx, dy): (i32, i32), ch: usize) -> Vec<Tap> {
        if self.channel(at) == ch {
            return vec![tap(0, 0, 1.0)];
        }
        let local: Vec<Tap> = (-1..=1)
            .flat_map(|ny| (-1..=1).map(move |nx| (nx, ny)))
            .filter(|&(nx, ny)| self.channel((at.0 + nx, at.1 + ny)) == ch)
            .map(|(nx, ny)| {
                let base = if nx == 0 || ny == 0 { 1.0 } else { DIAGONAL };
                let weight = if nx * dy == ny * dx {
                    base * ALONG
                } else {
                    base
                };
                tap(nx, ny, weight)
            })
            .collect();
        let total: f32 = local.iter().map(|t| t.weight).sum();
        let line = match (
            self.nearest(at, (dx, dy), ch),
            self.nearest(at, (-dx, -dy), ch),
        ) {
            (Some(a), Some(b)) => {
                let (af, bf) = (a as f32, b as f32);
                vec![
                    tap(-b * dx, -b * dy, af / (af + bf)),
                    tap(a * dx, a * dy, bf / (af + bf)),
                ]
            }
            _ => Vec::new(),
        };
        let local_share = if line.is_empty() {
            1.0
        } else {
            1.0 - LINE_SHARE
        };
        let mut taps: Vec<Tap> = local
            .into_iter()
            .map(|t| tap(t.dx, t.dy, t.weight / total * local_share))
            .collect();
        for t in line {
            match taps.iter_mut().find(|m| (m.dx, m.dy) == (t.dx, t.dy)) {
                Some(m) => m.weight += t.weight * LINE_SHARE,
                None => taps.push(tap(t.dx, t.dy, t.weight * LINE_SHARE)),
            }
        }
        taps
    }
}
