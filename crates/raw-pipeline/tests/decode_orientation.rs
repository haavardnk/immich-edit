use std::io::Cursor;

use kamadak_exif::experimental::Writer;
use kamadak_exif::{Field, In, Tag, Value};
use raw_pipeline::frame::JpegSubsampling;
use raw_pipeline::frame::OutputColorSpace;
use raw_pipeline::metadata::exif::ExifBlock;
use raw_pipeline::{cpu, decode, edits::Edits, encode, frame::RenderOptions};

fn jpeg_with_orientation(width: usize, height: usize, orientation: u16) -> Vec<u8> {
    let field = Field {
        tag: Tag::Orientation,
        ifd_num: In::PRIMARY,
        value: Value::Short(vec![orientation]),
    };
    let mut writer = Writer::new();
    writer.push_field(&field);
    let mut tiff = Cursor::new(Vec::new());
    writer.write(&mut tiff, false).unwrap();
    let exif = ExifBlock {
        tags: [field.clone()].into_iter().collect(),
        tiff: tiff.into_inner(),
    };
    let rgb = vec![128u8; width * height * 3];
    encode::encode_jpeg_rgb(
        encode::ImageRgb8 {
            rgb: &rgb,
            width: width as u32,
            height: height as u32,
        },
        90,
        JpegSubsampling::Chroma420,
        OutputColorSpace::SRgb,
        Some(&exif),
    )
    .unwrap()
}

fn rendered_dims(jpeg: &[u8]) -> (usize, usize) {
    let frame = decode::decode(jpeg).unwrap();
    let opts = RenderOptions {
        max_edge: 256,
        ..Default::default()
    };
    let out = cpu::render(&frame, &Edits::default(), &opts).unwrap();
    (out.width as usize, out.height as usize)
}

#[test]
fn jpeg_orientation_6_renders_portrait() {
    let jpeg = jpeg_with_orientation(40, 20, 6);
    let (w, h) = rendered_dims(&jpeg);
    if h <= w {
        panic!("orientation 6 should transpose to portrait, got {w}x{h}");
    }
}

#[test]
fn jpeg_orientation_1_stays_landscape() {
    let jpeg = jpeg_with_orientation(40, 20, 1);
    let (w, h) = rendered_dims(&jpeg);
    if w <= h {
        panic!("orientation 1 landscape should stay landscape, got {w}x{h}");
    }
}
