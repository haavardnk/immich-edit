use std::path::PathBuf;

use raw_pipeline::color::Transfer;
use raw_pipeline::frame::OutputColorSpace;

type Mat3 = [[f64; 3]; 3];
type Xy = (f64, f64);

const D65: Xy = (0.3127, 0.3290);
const D50: Xy = (0.3457, 0.3585);
const BRADFORD: Mat3 = [
    [0.8951, 0.2664, -0.1614],
    [-0.7502, 1.7135, 0.0367],
    [0.0389, -0.0685, 1.0296],
];
const SRGB_PRIMARIES: [Xy; 3] = [(0.64, 0.33), (0.30, 0.60), (0.15, 0.06)];

struct Definition {
    file: &'static str,
    description: &'static str,
    primaries: [Xy; 3],
    white: Xy,
}

fn definition(space: OutputColorSpace) -> Definition {
    match space {
        OutputColorSpace::SRgb => Definition {
            file: "srgb.icc",
            description: "sRGB IEC61966-2.1",
            primaries: SRGB_PRIMARIES,
            white: D65,
        },
        OutputColorSpace::DisplayP3 => Definition {
            file: "display-p3.icc",
            description: "Display P3",
            primaries: [(0.680, 0.320), (0.265, 0.690), (0.150, 0.060)],
            white: D65,
        },
        OutputColorSpace::AdobeRgb => Definition {
            file: "adobe-rgb.icc",
            description: "Compatible with Adobe RGB (1998)",
            primaries: [(0.64, 0.33), (0.21, 0.71), (0.15, 0.06)],
            white: D65,
        },
        OutputColorSpace::ProPhoto => Definition {
            file: "prophoto.icc",
            description: "ProPhoto RGB",
            primaries: [(0.7347, 0.2653), (0.1596, 0.8404), (0.0366, 0.0001)],
            white: D50,
        },
    }
}

fn mat_mul(a: &Mat3, b: &Mat3) -> Mat3 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}

fn mat_vec(m: &Mat3, v: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|r| (0..3).map(|c| m[r][c] * v[c]).sum())
}

fn mat_inv(m: &Mat3) -> Mat3 {
    let [[a, b, c], [d, e, f], [g, h, i]] = *m;
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    let inv = 1.0 / det;
    [
        [
            (e * i - f * h) * inv,
            (c * h - b * i) * inv,
            (b * f - c * e) * inv,
        ],
        [
            (f * g - d * i) * inv,
            (a * i - c * g) * inv,
            (c * d - a * f) * inv,
        ],
        [
            (d * h - e * g) * inv,
            (b * g - a * h) * inv,
            (a * e - b * d) * inv,
        ],
    ]
}

fn xyz((x, y): Xy) -> [f64; 3] {
    [x / y, 1.0, (1.0 - x - y) / y]
}

fn rgb_to_xyz(primaries: [Xy; 3], white: Xy) -> Mat3 {
    let columns = primaries.map(xyz);
    let m: Mat3 = std::array::from_fn(|r| columns.map(|column| column[r]));
    let scale = mat_vec(&mat_inv(&m), xyz(white));
    std::array::from_fn(|r| std::array::from_fn(|c| m[r][c] * scale[c]))
}

fn bradford(source: Xy, destination: Xy) -> Mat3 {
    let s = mat_vec(&BRADFORD, xyz(source));
    let d = mat_vec(&BRADFORD, xyz(destination));
    let scaled = std::array::from_fn(|r| BRADFORD[r].map(|v| d[r] / s[r] * v));
    mat_mul(&mat_inv(&BRADFORD), &scaled)
}

fn s15f16(v: f64) -> [u8; 4] {
    ((v * 65536.0).round_ties_even() as i32).to_be_bytes()
}

fn be32(v: usize) -> [u8; 4] {
    u32::try_from(v).unwrap().to_be_bytes()
}

fn xyz_tag([x, y, z]: [f64; 3]) -> Vec<u8> {
    [*b"XYZ ", [0; 4], s15f16(x), s15f16(y), s15f16(z)].concat()
}

fn sf32_tag(m: &Mat3) -> Vec<u8> {
    let mut body = [*b"sf32", [0; 4]].concat();
    body.extend(m.iter().flatten().flat_map(|&v| s15f16(v)));
    body
}

fn mluc_tag(text: &str) -> Vec<u8> {
    let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let mut body = [*b"mluc", [0; 4], be32(1), be32(12), *b"enUS"].concat();
    body.extend(be32(utf16.len()));
    body.extend(be32(28));
    body.extend(utf16);
    body
}

fn para_tag(transfer: Transfer) -> Vec<u8> {
    let (function, params) = match transfer {
        Transfer::Srgb => (
            3u16,
            vec![2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045],
        ),
        Transfer::Gamma(gamma) => (0, vec![f64::from(gamma)]),
    };
    let mut body = [*b"para", [0; 4]].concat();
    body.extend(function.to_be_bytes());
    body.extend([0; 2]);
    body.extend(params.into_iter().flat_map(s15f16));
    body
}

fn assemble(tags: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let data_start = 128 + 4 + tags.len() * 12;
    let mut table = be32(tags.len()).to_vec();
    let mut data: Vec<u8> = Vec::new();
    let mut written: Vec<(&[u8], usize)> = Vec::new();
    for (signature, body) in tags {
        let offset = match written.iter().find(|(seen, _)| *seen == body.as_slice()) {
            Some(&(_, offset)) => offset,
            None => {
                let offset = data_start + data.len();
                data.extend(body);
                data.resize(data.len().next_multiple_of(4), 0);
                written.push((body, offset));
                offset
            }
        };
        table.extend(signature);
        table.extend(be32(offset));
        table.extend(be32(body.len()));
    }
    let mut header = [0; 128];
    header[0..4].copy_from_slice(&be32(data_start + data.len()));
    header[8..12].copy_from_slice(&0x0430_0000u32.to_be_bytes());
    header[12..16].copy_from_slice(b"mntr");
    header[16..20].copy_from_slice(b"RGB ");
    header[20..24].copy_from_slice(b"XYZ ");
    header[36..40].copy_from_slice(b"acsp");
    header[68..80].copy_from_slice(&[s15f16(0.9642), s15f16(1.0), s15f16(0.8249)].concat());
    [header.as_slice(), &table, &data].concat()
}

fn profile(space: OutputColorSpace) -> Vec<u8> {
    let definition = definition(space);
    let chad = bradford(definition.white, D50);
    let to_xyz = mat_mul(&chad, &rgb_to_xyz(definition.primaries, definition.white));
    let column = |c: usize| xyz_tag(to_xyz.map(|row| row[c]));
    let trc = para_tag(space.spec().transfer);
    assemble(&[
        (*b"desc", mluc_tag(definition.description)),
        (*b"cprt", mluc_tag("Public Domain")),
        (*b"wtpt", xyz_tag(xyz(D50))),
        (*b"chad", sf32_tag(&chad)),
        (*b"rXYZ", column(0)),
        (*b"gXYZ", column(1)),
        (*b"bXYZ", column(2)),
        (*b"rTRC", trc.clone()),
        (*b"gTRC", trc.clone()),
        (*b"bTRC", trc),
    ])
}

#[test]
fn committed_profiles_match_the_generator() {
    for space in OutputColorSpace::ALL {
        let file = definition(space).file;
        let built = profile(space);
        if std::env::var_os("BAKE_ICC").is_some() {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("assets/icc")
                .join(file);
            std::fs::write(path, &built).unwrap();
            continue;
        }
        assert!(
            space.icc_profile() == built.as_slice(),
            "{file} differs from the generator; rebake with BAKE_ICC=1"
        );
    }
}

#[test]
fn profile_primaries_match_the_pipeline_matrices() {
    let srgb_to_xyz = rgb_to_xyz(SRGB_PRIMARIES, D65);
    for space in OutputColorSpace::ALL {
        let definition = definition(space);
        let to_space = mat_inv(&rgb_to_xyz(definition.primaries, definition.white));
        let expected = mat_mul(
            &to_space,
            &mat_mul(&bradford(D65, definition.white), &srgb_to_xyz),
        );
        let actual = space.spec().from_srgb_linear;
        let worst = (0..9)
            .map(|i| (expected[i / 3][i % 3] - f64::from(actual[i / 3][i % 3])).abs())
            .fold(0.0, f64::max);
        assert!(worst < 1e-4, "{space:?} off by {worst}");
    }
}
