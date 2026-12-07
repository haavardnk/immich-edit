use kamadak_exif::{Field, Tag};
use rawler::decoders::RawMetadata;
use rawler::exif::ExifGPS;
use rawler::formats::tiff::{Rational, SRational};

use crate::metadata::tags::{self, Tags};

pub fn from_raw_metadata(meta: &RawMetadata, make: &str, model: &str) -> Tags {
    let exif = &meta.exif;
    let lens_make = exif
        .lens_make
        .clone()
        .or_else(|| meta.lens.as_ref().map(|l| l.lens_make.clone()));
    let lens_model = exif
        .lens_model
        .clone()
        .or_else(|| meta.lens.as_ref().map(|l| l.lens_model.clone()));
    let camera = [
        text(make).map(|v| tags::ascii(Tag::Make, &v)),
        text(model).map(|v| tags::ascii(Tag::Model, &v)),
        string(&exif.artist, Tag::Artist),
        string(&exif.copyright, Tag::Copyright),
        string(&exif.owner_name, Tag::CameraOwnerName),
        string(&exif.serial_number, Tag::BodySerialNumber),
        string(&lens_make, Tag::LensMake),
        string(&lens_model, Tag::LensModel),
        string(&exif.lens_serial_number, Tag::LensSerialNumber),
        exif.lens_spec
            .map(|v| tags::rationals(Tag::LensSpecification, v.map(unsigned))),
        string(&exif.date_time_original, Tag::DateTimeOriginal),
        string(&exif.create_date, Tag::DateTimeDigitized),
        string(&exif.modify_date, Tag::DateTime),
        string(&exif.offset_time, Tag::OffsetTime),
        string(&exif.offset_time_original, Tag::OffsetTimeOriginal),
        string(&exif.offset_time_digitized, Tag::OffsetTimeDigitized),
        string(&exif.sub_sec_time, Tag::SubSecTime),
        string(&exif.sub_sec_time_original, Tag::SubSecTimeOriginal),
        string(&exif.sub_sec_time_digitized, Tag::SubSecTimeDigitized),
    ];
    let exposure = [
        rational(exif.exposure_time, Tag::ExposureTime),
        rational(exif.fnumber, Tag::FNumber),
        rational(exif.aperture_value, Tag::ApertureValue),
        rational(exif.max_aperture_value, Tag::MaxApertureValue),
        rational(exif.focal_length, Tag::FocalLength),
        rational(exif.subject_distance, Tag::SubjectDistance),
        rational(exif.flash_energy, Tag::FlashEnergy),
        signed(exif.shutter_speed_value, Tag::ShutterSpeedValue),
        signed(exif.brightness_value, Tag::BrightnessValue),
        signed(exif.exposure_bias, Tag::ExposureBiasValue),
        exif.iso_speed_ratings
            .map(|v| tags::short(Tag::PhotographicSensitivity, vec![v])),
        exif.iso_speed.map(|v| tags::long(Tag::ISOSpeed, vec![v])),
        exif.recommended_exposure_index
            .map(|v| tags::long(Tag::RecommendedExposureIndex, vec![v])),
        short(exif.sensitivity_type, Tag::SensitivityType),
        short(exif.exposure_program, Tag::ExposureProgram),
        short(exif.exposure_mode, Tag::ExposureMode),
        short(exif.metering_mode, Tag::MeteringMode),
        short(exif.light_source, Tag::LightSource),
        short(exif.flash, Tag::Flash),
        short(exif.white_balance, Tag::WhiteBalance),
        short(exif.scene_capture_type, Tag::SceneCaptureType),
        short(exif.subject_distance_range, Tag::SubjectDistanceRange),
    ];
    let gps = exif.gps.as_ref().map(gps_fields).unwrap_or_default();
    camera
        .into_iter()
        .chain(exposure)
        .chain(gps)
        .flatten()
        .collect()
}

fn gps_fields(gps: &ExifGPS) -> Vec<Option<Field>> {
    vec![
        gps.gps_version_id
            .map(|v| tags::byte(Tag::GPSVersionID, v.to_vec())),
        string(&gps.gps_latitude_ref, Tag::GPSLatitudeRef),
        rationals(gps.gps_latitude, Tag::GPSLatitude),
        string(&gps.gps_longitude_ref, Tag::GPSLongitudeRef),
        rationals(gps.gps_longitude, Tag::GPSLongitude),
        gps.gps_altitude_ref
            .map(|v| tags::byte(Tag::GPSAltitudeRef, vec![v])),
        rational(gps.gps_altitude, Tag::GPSAltitude),
        rationals(gps.gps_timestamp, Tag::GPSTimeStamp),
        string(&gps.gps_satellites, Tag::GPSSatellites),
        string(&gps.gps_status, Tag::GPSStatus),
        string(&gps.gps_measure_mode, Tag::GPSMeasureMode),
        rational(gps.gps_dop, Tag::GPSDOP),
        string(&gps.gps_speed_ref, Tag::GPSSpeedRef),
        rational(gps.gps_speed, Tag::GPSSpeed),
        string(&gps.gps_track_ref, Tag::GPSTrackRef),
        rational(gps.gps_track, Tag::GPSTrack),
        string(&gps.gps_img_direction_ref, Tag::GPSImgDirectionRef),
        rational(gps.gps_img_direction, Tag::GPSImgDirection),
        string(&gps.gps_map_datum, Tag::GPSMapDatum),
        string(&gps.gps_dest_latitude_ref, Tag::GPSDestLatitudeRef),
        rationals(gps.gps_dest_latitude, Tag::GPSDestLatitude),
        string(&gps.gps_dest_longitude_ref, Tag::GPSDestLongitudeRef),
        rationals(gps.gps_dest_longitude, Tag::GPSDestLongitude),
        string(&gps.gps_dest_bearing_ref, Tag::GPSDestBearingRef),
        rational(gps.gps_dest_bearing, Tag::GPSDestBearing),
        string(&gps.gps_dest_distance_ref, Tag::GPSDestDistanceRef),
        rational(gps.gps_dest_distance, Tag::GPSDestDistance),
        gps.gps_processing_method
            .clone()
            .map(|v| tags::undefined(Tag::GPSProcessingMethod, v)),
        gps.gps_area_information
            .clone()
            .map(|v| tags::undefined(Tag::GPSAreaInformation, v)),
        string(&gps.gps_date_stamp, Tag::GPSDateStamp),
        short(gps.gps_differential, Tag::GPSDifferential),
        rational(gps.gps_h_positioning_error, Tag::GPSHPositioningError),
    ]
}

fn text(value: &str) -> Option<String> {
    let trimmed = value.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn string(value: &Option<String>, tag: Tag) -> Option<Field> {
    value
        .as_deref()
        .and_then(text)
        .map(|v| tags::ascii(tag, &v))
}

fn short(value: Option<u16>, tag: Tag) -> Option<Field> {
    value.map(|v| tags::short(tag, vec![v]))
}

fn unsigned(value: Rational) -> (u32, u32) {
    (value.n, value.d)
}

fn rational(value: Option<Rational>, tag: Tag) -> Option<Field> {
    value.map(|v| tags::rationals(tag, [unsigned(v)]))
}

fn rationals(value: Option<[Rational; 3]>, tag: Tag) -> Option<Field> {
    value.map(|v| tags::rationals(tag, v.map(unsigned)))
}

fn signed(value: Option<SRational>, tag: Tag) -> Option<Field> {
    value.map(|v| tags::signed(tag, v.n, v.d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rawler::exif::Exif;

    #[test]
    fn maps_capture_camera_lens_and_gps() {
        let meta = RawMetadata {
            exif: Exif {
                date_time_original: Some("2017:01:14 17:43:41".into()),
                offset_time_original: Some("+01:00".into()),
                lens_model: Some("XF35mmF1.4 R".into()),
                exposure_bias: Some(SRational { n: -2, d: 3 }),
                iso_speed_ratings: Some(400),
                gps: Some(ExifGPS {
                    gps_latitude_ref: Some("N".into()),
                    gps_latitude: Some([Rational { n: 59, d: 1 }; 3]),
                    ..ExifGPS::default()
                }),
                ..Exif::default()
            },
            model: "X-T2".into(),
            make: "Fujifilm".into(),
            lens: None,
            unique_image_id: None,
            rating: None,
        };

        let out = from_raw_metadata(&meta, "FUJIFILM", "X-T2\0 ");

        let read = |tag: Tag| out.get(tag).and_then(tags::text);
        let ids: Vec<u16> = out.fields().map(|f| f.tag.number()).collect();
        let missing: Vec<u16> = [0x9003, 0x9011, 0xa434, 0x9204, 0x8827, 0x0001, 0x0002]
            .into_iter()
            .filter(|id| !ids.contains(id))
            .collect();
        assert_eq!(read(Tag::Make).as_deref(), Some("FUJIFILM"));
        assert_eq!(read(Tag::Model).as_deref(), Some("X-T2"));
        assert!(missing.is_empty(), "missing {missing:04x?}");
    }
}
