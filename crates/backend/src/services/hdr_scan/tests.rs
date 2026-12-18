use chrono::TimeZone;

use super::*;

fn asset(name: &str, mime: Option<&str>) -> AssetSummary {
    let mut asset: AssetSummary = serde_json::from_value(json!({
        "id": Uuid::new_v4(),
        "originalFileName": name,
        "type": "IMAGE"
    }))
    .unwrap();
    asset.original_mime_type = mime.map(str::to_string);
    asset
}

#[test]
fn only_formats_that_can_carry_hdr_are_probed() {
    let cases = [
        (asset("IMG_1.HEIC", Some("image/heic")), true),
        (asset("PXL_1.jpg", Some("image/jpeg")), true),
        (asset("a.avif", Some("image/avif")), true),
        (asset("a.jxl", Some("image/jxl")), true),
        (asset("a.dng", Some("image/x-adobe-dng")), false),
        (asset("a.png", Some("image/png")), false),
        (asset("A.JPG", None), true),
        (asset("cat.hif", None), true),
        (asset("raw.ARW", None), false),
        (asset("noext", None), false),
    ];
    for (asset, expected) in cases {
        assert_eq!(may_be_hdr(&asset), expected, "{}", asset.original_file_name);
    }
}

#[test]
fn a_later_scan_lists_only_what_was_added_since_its_mark() {
    assert_eq!(
        page_body(None, 1),
        json!({ "type": "IMAGE", "order": "asc", "size": 1000, "page": 1 })
    );
    let since = Utc.with_ymd_and_hms(2026, 12, 17, 8, 0, 0).unwrap();
    assert_eq!(
        page_body(Some(since), 3)["createdAfter"],
        "2026-12-17T08:00:00.000Z"
    );
}
