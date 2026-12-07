use std::path::{Path, PathBuf};

use ml::catalog::{FACE_PHRASE, PARTS, PERSON_PHRASE};
use ml::runtime::SessionConfig;
use ml::{
    CropBox, Instances, PhraseTable, RuntimeMode, SAM3_INSTANCE_GATE, Sam3Decoder, Sam3Encoder,
    Sam3Maps, UnitBox, union,
};

const ENCODER: &str = "sam3_image_encoder_fp16.onnx";
const DECODER: &str = "sam3_decoder.onnx";
const PHRASES: &str = "sam3_presets.bin";
const PORTRAIT: &str = "sam3_portrait.ppm";

fn fixture(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    path.exists().then_some(path)
}

fn read_ppm(path: &Path) -> (Vec<u8>, u32, u32) {
    let bytes = std::fs::read(path).unwrap();
    let mut fields = Vec::new();
    let mut at = 0;
    while fields.len() < 4 {
        while bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let start = at;
        while !bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        fields.push(std::str::from_utf8(&bytes[start..at]).unwrap().to_owned());
    }
    assert_eq!(fields[0], "P6");
    let width: u32 = fields[1].parse().unwrap();
    let height: u32 = fields[2].parse().unwrap();
    let pixels = bytes[at + 1..].to_vec();
    assert_eq!(pixels.len(), (width * height * 3) as usize);
    (pixels, width, height)
}

fn hot_box(mask: &[f32], width: usize) -> UnitBox {
    let height = mask.len() / width;
    let hot: Vec<(usize, usize)> = (0..mask.len())
        .filter(|i| mask[*i] > 0.5)
        .map(|i| (i % width, i / width))
        .collect();
    let x0 = hot.iter().map(|p| p.0).min().unwrap();
    let x1 = hot.iter().map(|p| p.0).max().unwrap() + 1;
    let y0 = hot.iter().map(|p| p.1).min().unwrap();
    let y1 = hot.iter().map(|p| p.1).max().unwrap() + 1;
    UnitBox {
        x0: x0 as f32 / width as f32,
        y0: y0 as f32 / height as f32,
        x1: x1 as f32 / width as f32,
        y1: y1 as f32 / height as f32,
    }
}

fn source_union(found: &Instances) -> Vec<f32> {
    found.to_source(&union(&found.planes).unwrap()).values
}

fn iou(a: &[f32], b: &[f32]) -> f32 {
    let both = a
        .iter()
        .zip(b)
        .filter(|(x, y)| **x > 0.5 && **y > 0.5)
        .count();
    let either = a
        .iter()
        .zip(b)
        .filter(|(x, y)| **x > 0.5 || **y > 0.5)
        .count();
    both as f32 / either.max(1) as f32
}

#[test]
fn the_phrase_table_has_every_menu_phrase() {
    let Some(path) = fixture(PHRASES) else {
        eprintln!("skipping: {PHRASES} missing");
        return;
    };
    let table = PhraseTable::read(&path).unwrap();
    for phrase in PARTS
        .iter()
        .map(|p| p.phrase)
        .chain([PERSON_PHRASE, FACE_PHRASE])
    {
        assert!(table.get(phrase).is_some(), "{phrase}");
    }
}

struct Sam3 {
    encoder: Sam3Encoder,
    decoder: Sam3Decoder,
    table: PhraseTable,
}

impl Sam3 {
    fn open() -> Option<Self> {
        let (Some(encoder), Some(decoder), Some(table)) =
            (fixture(ENCODER), fixture(DECODER), fixture(PHRASES))
        else {
            eprintln!("skipping: SAM 3 fixtures missing");
            return None;
        };
        let config = SessionConfig::default();
        let opened = Sam3Encoder::open(&encoder, RuntimeMode::Gpu, &config)
            .and_then(|e| Ok((e, Sam3Decoder::open(&decoder, RuntimeMode::Gpu, &config)?)));
        match opened {
            Ok((encoder, decoder)) => Some(Self {
                encoder,
                decoder,
                table: PhraseTable::read(&table).unwrap(),
            }),
            Err(err) => {
                eprintln!("skipping: SAM 3 needs WebGPU here: {err}");
                None
            }
        }
    }

    fn find(&mut self, maps: &Sam3Maps, phrase: &str) -> Instances {
        let phrase = self.table.get(phrase).unwrap();
        self.decoder
            .decode(maps, phrase, SAM3_INSTANCE_GATE)
            .unwrap()
    }
}

#[test]
fn a_portrait_gives_one_face_lips_inside_it_and_no_hands() {
    let Some(portrait) = fixture(PORTRAIT) else {
        eprintln!("skipping: {PORTRAIT} missing");
        return;
    };
    let Some(mut sam3) = Sam3::open() else {
        return;
    };
    let (rgb, width, height) = read_ppm(&portrait);
    let maps = sam3.encoder.encode(&rgb, width, height).unwrap();
    assert_eq!(maps.size(), (width, height));

    let faces = sam3.find(&maps, "face");
    assert_eq!(faces.planes.len(), 1);
    let face = source_union(&faces);
    assert_eq!(face.len(), (width * height) as usize);
    let face_box = hot_box(&face, width as usize);
    assert!(face_box.y0 > 0.1 && face_box.y1 < 0.9, "{face_box:?}");

    let lips = source_union(&sam3.find(&maps, "lips"));
    let lips_box = hot_box(&lips, width as usize);
    assert!(
        lips_box.x0 > face_box.x0 && lips_box.x1 < face_box.x1,
        "{lips_box:?}"
    );
    assert!(
        lips_box.y0 > face_box.y0 && lips_box.y1 < face_box.y1,
        "{lips_box:?}"
    );

    assert!(sam3.find(&maps, "hands").planes.is_empty());

    let crop = CropBox::around(face_box, 1.6, width, height).unwrap();
    let crop_maps = sam3
        .encoder
        .encode(&crop.rgb8(&rgb, width), crop.side, crop.side)
        .unwrap();
    let crop_lips = sam3.find(&crop_maps, "lips");
    let mut pasted = vec![0f32; (width * height) as usize];
    crop.paste_max(&mut pasted, width, &source_union(&crop_lips));
    let overlap = iou(&pasted, &lips);
    assert!(overlap > 0.6, "crop and frame lips overlap {overlap}");
}
