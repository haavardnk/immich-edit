use heifer::{EncodeOptions, HeifFile};
use heifer_isobmff::writer::{HeifWriter, ImageSpec};

use super::{SdrBase, decode_gain};

fn add(writer: &mut HeifWriter, size: u32, crop: Option<(u32, u32)>) -> heifer::ItemId {
    let grey = vec![128; (size * size * 4) as usize];
    let bytes = heifer::encode_rgba8(size, size, &grey, &EncodeOptions::new()).unwrap();
    let file = HeifFile::parse(&bytes).unwrap();
    let config = file.hevc_config(file.primary_id).unwrap().unwrap().clone();
    let data = file.item_data(file.primary_id).unwrap();
    let mut rest = &data[..];
    let mut slices = Vec::new();
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let (slice, after) = after.split_at(u32::from_be_bytes(*length) as usize);
        slices.push(slice.to_vec());
        rest = after;
    }
    let mut spec = ImageSpec::new(size, size, config, &slices);
    spec.crop = crop;
    writer.add_image(&spec)
}

#[test]
fn a_gain_map_larger_than_the_photo_is_not_decoded_for_its_crop() {
    let mut writer = HeifWriter::new();
    let photo = add(&mut writer, 64, None);
    let cropped = add(&mut writer, 64, Some((32, 32)));
    let huge = add(&mut writer, 256, Some((32, 32)));
    writer.set_primary(photo);
    let bytes = writer.finish();
    let file = HeifFile::parse(&bytes).unwrap();
    let base = SdrBase {
        width: 64,
        height: 64,
        rgb8: &[],
    };
    let gain = decode_gain(&file, cropped, &base, None).unwrap();
    assert_eq!((gain.width, gain.height), (32, 32));
    assert!(decode_gain(&file, huge, &base, None).is_none());
}
