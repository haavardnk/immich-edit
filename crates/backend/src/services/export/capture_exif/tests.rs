use raw_pipeline::metadata::{Corrections, Description, Location, Taken, WallTime};
use serde_json::json;

use super::corrections;
use crate::immich::dto::AssetDetail;

fn asset(fields: serde_json::Value) -> AssetDetail {
    let mut base = json!({ "id": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee" });
    if let (Some(base), Some(extra)) = (base.as_object_mut(), fields.as_object()) {
        base.extend(extra.clone());
    }
    serde_json::from_value(base).unwrap()
}

fn wall(day: u32, hour: u32, minute: u32, second: u32) -> WallTime {
    WallTime {
        year: 2026,
        month: if day == 1 { 3 } else { 10 },
        day,
        hour,
        minute,
        second,
    }
}

#[test]
fn a_zoned_photo_gets_its_wall_time_offset_and_sub_seconds() {
    let found = corrections(&asset(json!({
        "localDateTime": "2026-10-31T14:05:49.345Z",
        "exifInfo": {
            "dateTimeOriginal": "2026-10-31T13:05:49.345+00:00",
            "timeZone": "UTC+1",
            "description": "  Fløyen at dusk  "
        }
    })));
    let taken = Taken {
        wall: wall(31, 14, 5, 49),
        millis: 345,
        offset_minutes: Some(60),
    };
    assert_eq!(found.taken, Some(taken));
    assert_eq!(found.description, Description::Set("Fløyen at dusk".into()));
}

#[test]
fn a_zoneless_photo_has_no_offset_and_clears_an_empty_description() {
    let found = corrections(&asset(json!({
        "localDateTime": "2026-10-31T13:03:12.000Z",
        "exifInfo": { "dateTimeOriginal": "2026-10-31T13:03:12+00:00", "timeZone": null }
    })));
    let taken = found.taken.unwrap();
    assert_eq!((taken.millis, taken.offset_minutes), (0, None));
    assert_eq!(found.description, Description::Clear);
}

#[test]
fn offsets_round_to_the_minute_and_need_a_shown_time() {
    let rounded = corrections(&asset(json!({
        "localDateTime": "2026-03-01T08:30:00.000Z",
        "exifInfo": { "dateTimeOriginal": "2026-03-01T13:59:59.400+00:00", "timeZone": "UTC-5:30" }
    })));
    assert_eq!(rounded.taken.unwrap().offset_minutes, Some(-330));
    let unshown = corrections(&asset(json!({
        "exifInfo": { "dateTimeOriginal": "2026-03-01T14:00:00+00:00", "timeZone": "UTC+1" }
    })));
    let taken = unshown.taken.unwrap();
    assert_eq!(taken.offset_minutes, None);
    assert_eq!(taken.wall, wall(1, 14, 0, 0));
}

#[test]
fn a_photo_immich_holds_no_location_for_drops_the_files_gps() {
    let removed = corrections(&asset(json!({
        "width": 6000,
        "exifInfo": { "latitude": 0.0, "longitude": 0.0, "city": "Bergen" }
    })));
    assert_eq!(removed.location, Location::Remove);
    let never = corrections(&asset(
        json!({ "width": 6000, "exifInfo": { "make": "SONY" } }),
    ));
    assert_eq!(never.location, Location::Remove);
    let unread = corrections(&asset(json!({ "exifInfo": { "fileSizeInByte": 1024 } })));
    assert_eq!(unread.location, Location::Keep);
    let unknown = corrections(&asset(json!({})));
    assert_eq!(unknown.location, Location::Keep);
    let placed = corrections(&asset(
        json!({ "exifInfo": { "latitude": 60.3975, "longitude": 5.324 } }),
    ));
    assert_eq!(
        placed.location,
        Location::Set {
            latitude: 60.3975,
            longitude: 5.324
        }
    );
}

#[test]
fn an_asset_without_exif_changes_nothing() {
    assert_eq!(corrections(&asset(json!({}))), Corrections::default());
}
