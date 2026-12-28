use crate::common::*;
use axum::http::StatusCode;
use immich_edit_backend::services::imports::{ImportOptions, NewImportFile};
use immich_edit_backend::state::AppState;
use raw_pipeline::frame::RawFrame;
use raw_pipeline_testkit::exif;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const MAKE: u16 = 0x010f;
const ARTIST: u16 = 0x013b;
const COPYRIGHT: u16 = 0x8298;

async fn export(server: &MockServer, body: Value) -> axum::response::Response {
    test_app(server)
        .await
        .oneshot(json_request(
            "POST",
            &format!("/api/assets/{}/export", asset_id()),
            body,
        ))
        .await
        .unwrap()
}

async fn export_frame(body: Value) -> RawFrame {
    let server = MockServer::start().await;
    mock_original(&server, asset_id()).await;
    mock_asset_detail(&server).await;
    let resp = export(&server, body.clone()).await;
    if resp.status() != StatusCode::OK {
        panic!("status {} for {body}", resp.status());
    }
    raw_pipeline::decode::decode(&body_bytes(resp).await).unwrap()
}

async fn export_dims(body: Value) -> (usize, usize) {
    let frame = export_frame(body).await;
    (frame.meta.width, frame.meta.height)
}

fn neighbour_contrast(frame: &RawFrame) -> f64 {
    frame
        .data
        .iter()
        .zip(&frame.data[frame.cpp..])
        .map(|(a, b)| f64::from((b - a).abs()))
        .sum()
}

fn jpeg_with_camera_and_gps() -> Vec<u8> {
    let format = raw_pipeline::frame::OutputFormat::Jpeg {
        quality: 90,
        subsampling: raw_pipeline::frame::JpegSubsampling::Chroma420,
    };
    let source = raw_pipeline::metadata::ExportMetadata {
        exif: Some(exif::camera_with_gps()),
        location: true,
        corrections: raw_pipeline::metadata::Corrections::default(),
    };
    let (embedded, _) = raw_pipeline::encode::embedded(Some(&source), &format, true, (64, 48));
    raw_pipeline::encode::encode_from_rgb8(
        &vec![128u8; 64 * 48 * 3],
        64,
        48,
        &format,
        raw_pipeline::frame::OutputColorSpace::SRgb,
        embedded.as_ref(),
    )
    .unwrap()
}

#[tokio::test]
async fn export_returns_full_res_jpeg() {
    let server = MockServer::start().await;
    mock_original(&server, asset_id()).await;
    mock_asset_detail(&server).await;

    let resp = export(
        &server,
        json!({"edits": {}, "filename_template": "{date}_{name}"}),
    )
    .await;
    if resp.status() != StatusCode::OK {
        panic!("status {}", resp.status());
    }
    let disp = header_str(&resp, "content-disposition").unwrap_or_default();
    if disp
        != "attachment; filename=\"2026-01-01_DSC0001.jpg\"; filename*=UTF-8''2026-01-01_DSC0001.jpg"
    {
        panic!("disposition: {disp}");
    }
    let bytes = body_bytes(resp).await;
    if &bytes[..2] != b"\xff\xd8" {
        panic!("not jpeg");
    }
    if bytes.len() < 100_000 {
        panic!("full res suspiciously small: {} bytes", bytes.len());
    }
}

#[tokio::test]
async fn export_output_sharpening_raises_local_contrast() {
    let plain = export_frame(json!({
        "edits": {},
        "format": "png",
        "resize_mode": "dimensions",
        "resize_width": 600,
        "resize_height": 600
    }))
    .await;
    let sharpened = export_frame(json!({
        "edits": {},
        "format": "png",
        "resize_mode": "dimensions",
        "resize_width": 600,
        "resize_height": 600,
        "output_sharpen_media": "matte",
        "output_sharpen_amount": "high"
    }))
    .await;
    if (plain.meta.width, plain.meta.height) != (sharpened.meta.width, sharpened.meta.height) {
        panic!("output sharpening changed the size");
    }
    let before = neighbour_contrast(&plain);
    let after = neighbour_contrast(&sharpened);
    if after <= before * 1.05 {
        panic!("sharpened contrast {after} vs plain {before}");
    }
}

#[tokio::test]
async fn export_rejects_invalid_options() {
    for body in [
        json!({
            "edits": {},
            "output_sharpen_media": "glossy",
            "output_sharpen_ppi": 20
        }),
        json!({ "edits": {}, "resize_mode": "dimensions" }),
        json!({ "edits": {}, "format": "jpeg", "color_space": "prophoto" }),
        json!({ "edits": {}, "format": "png", "bit_depth": "8", "color_space": "prophoto" }),
    ] {
        let server = MockServer::start().await;
        let resp = export(&server, body.clone()).await;
        if resp.status() != StatusCode::BAD_REQUEST {
            panic!("status {} for {body}", resp.status());
        }
    }
}

#[tokio::test]
async fn export_writes_the_wide_spaces() {
    for body in [
        json!({ "edits": {}, "format": "jpeg", "color_space": "adobergb" }),
        json!({ "edits": {}, "format": "png", "bit_depth": "16", "color_space": "prophoto" }),
    ] {
        export_frame(body).await;
    }
}

#[tokio::test]
async fn export_fits_the_requested_dimensions() {
    let boxed = export_dims(json!({
        "edits": {},
        "resize_mode": "dimensions",
        "resize_width": 800,
        "resize_height": 800
    }))
    .await;
    if boxed.0.max(boxed.1) != 800 {
        panic!("800x800 export is {boxed:?}");
    }
    let wide = export_dims(json!({
        "edits": {},
        "resize_mode": "dimensions",
        "resize_width": 400
    }))
    .await;
    if wide.0 != 400 {
        panic!("400 wide export is {wide:?}");
    }
}

#[tokio::test]
async fn export_enlarges_a_small_crop_only_when_asked() {
    let edits = json!({
        "geometry": { "crop": { "x": 0.4, "y": 0.4, "w": 0.1, "h": 0.1 } }
    });
    let kept = export_dims(json!({
        "edits": edits,
        "resize_mode": "dimensions",
        "resize_width": 1500,
        "resize_height": 1500
    }))
    .await;
    if kept.0.max(kept.1) >= 1500 {
        panic!("crop was enlarged without asking: {kept:?}");
    }
    let enlarged = export_dims(json!({
        "edits": edits,
        "resize_mode": "dimensions",
        "resize_width": 1500,
        "resize_height": 1500,
        "resize_enlarge": true
    }))
    .await;
    if enlarged.0.max(enlarged.1) != 1500 {
        panic!("enlarged crop is {enlarged:?}");
    }
}

#[tokio::test]
async fn export_metadata_keeps_or_strips_camera_and_location() {
    for (label, mut body, want_make, want_gps) in [
        ("all", json!({ "metadata": "all" }), true, true),
        (
            "no-location",
            json!({ "metadata": "no-location" }),
            true,
            false,
        ),
        ("none", json!({ "metadata": "none" }), false, false),
        ("legacy off", json!({ "include_exif": false }), false, false),
    ] {
        let server = MockServer::start().await;
        mock_original_with(
            &server,
            asset_id(),
            ResponseTemplate::new(200)
                .insert_header("content-type", "image/jpeg")
                .set_body_bytes(jpeg_with_camera_and_gps()),
        )
        .await;
        mock_asset_detail(&server).await;
        body["edits"] = json!({});
        let resp = export(&server, body).await;
        if resp.status() != StatusCode::OK {
            panic!("{label}: status {}", resp.status());
        }
        let bytes = body_bytes(resp).await;
        let parsed = raw_pipeline::metadata::read(&bytes);
        let has_make = parsed
            .as_ref()
            .is_some_and(|m| exif::text(m, MAKE).as_deref() == Some("SONY"));
        let has_gps = parsed.as_ref().is_some_and(exif::has_gps);
        if has_make != want_make || has_gps != want_gps {
            panic!("{label}: make {has_make}, gps {has_gps}");
        }
    }
}

#[tokio::test]
async fn export_download_reports_metadata_warnings() {
    for (label, original, metadata, want) in [
        (
            "no exif",
            plain_jpeg(),
            "all",
            Some(json!([
                "Camera details not copied: no readable EXIF in the original"
            ])),
        ),
        ("no exif, none", plain_jpeg(), "none", None),
        ("exif", jpeg_with_camera_and_gps(), "all", None),
    ] {
        let server = MockServer::start().await;
        mock_original_with(
            &server,
            asset_id(),
            ResponseTemplate::new(200)
                .insert_header("content-type", "image/jpeg")
                .set_body_bytes(original),
        )
        .await;
        mock_asset_detail(&server).await;
        let resp = export(&server, json!({ "edits": {}, "metadata": metadata })).await;
        if resp.status() != StatusCode::OK {
            panic!("{label}: status {}", resp.status());
        }
        let got = resp
            .headers()
            .get("x-export-warnings")
            .map(|v| serde_json::from_slice::<Value>(v.as_bytes()).unwrap());
        if got != want {
            panic!("{label}: warnings {got:?}");
        }
    }
}

#[tokio::test]
async fn export_download_carries_the_capture_time_corrected_in_immich() {
    let server = MockServer::start().await;
    mock_original_with(
        &server,
        asset_id(),
        ResponseTemplate::new(200)
            .insert_header("content-type", "image/jpeg")
            .set_body_bytes(jpeg_with_camera_and_gps()),
    )
    .await;
    Mock::given(method("GET"))
        .and(path(format!("/api/assets/{}", asset_id())))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": asset_id(),
            "originalFileName": "DSC0001.JPG",
            "type": "IMAGE",
            "ownerId": test_user_id(),
            "localDateTime": "2026-10-31T14:05:49.345Z",
            "exifInfo": {
                "dateTimeOriginal": "2026-10-31T13:05:49.345+00:00",
                "timeZone": "UTC+1",
                "description": "Fløyen"
            }
        })))
        .expect(1)
        .mount(&server)
        .await;
    let resp = export(&server, json!({ "edits": {}, "metadata": "all" })).await;
    if resp.status() != StatusCode::OK {
        panic!("status {}", resp.status());
    }
    let tags = raw_pipeline::metadata::read(&body_bytes(resp).await).unwrap();
    let found = |id: u16| exif::text(&tags, id);
    assert_eq!(found(0x9003).as_deref(), Some("2026:10:31 14:05:49"));
    assert_eq!(found(0x9011).as_deref(), Some("+01:00"));
    assert_eq!(found(0x9291).as_deref(), Some("345"));
    assert_eq!(found(0x010e).as_deref(), Some("Fløyen"));
    assert_eq!(found(MAKE).as_deref(), Some("SONY"));
}

async fn imported_and_off_the_list(state: &AppState, owner: Uuid, creator: &str, added: bool) {
    let file = NewImportFile {
        shot: 0,
        path: "1.JPG".into(),
        size: 3,
        modified_at: None,
        captured_at: None,
        restore: false,
    };
    let options = ImportOptions {
        creator: Some(creator.into()),
        copyright: Some("© 2026 Hanne".into()),
        ..ImportOptions::default()
    };
    let store = state.imports.store();
    let id = store.create(owner, "Card", &[file], &options).await;
    let id = id.unwrap();
    sqlx::query(
        "UPDATE import_files SET state = 'sent', asset_id = ?, added = ? WHERE import_id = ?",
    )
    .bind(asset_id().to_string())
    .bind(added)
    .bind(id.to_string())
    .execute(&state.edits.pool())
    .await
    .unwrap();
    assert!(store.delete_unsent(owner, id).await.unwrap());
}

#[tokio::test]
async fn export_carries_the_creator_given_when_the_photo_was_imported() {
    let other = Uuid::from_u128(77);
    for (label, owner, added, metadata, want) in [
        ("imported", test_user_id(), true, "all", Some("Hanne")),
        (
            "no location",
            test_user_id(),
            true,
            "no-location",
            Some("Hanne"),
        ),
        ("no metadata", test_user_id(), true, "none", None),
        ("already in Immich", test_user_id(), false, "all", None),
        ("another user", other, true, "all", None),
    ] {
        let server = MockServer::start().await;
        mock_original(&server, asset_id()).await;
        mock_asset_detail(&server).await;
        let state = test_state(&server).await;
        imported_and_off_the_list(&state, owner, " Hanne ", added).await;
        let app = seed_and_wrap(&server, state).await;
        let at = format!("/api/assets/{}/export", asset_id());
        let body = json!({ "edits": {}, "metadata": metadata });
        let resp = app.oneshot(json_request("POST", &at, body)).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "{label}");
        let tags = raw_pipeline::metadata::read(&body_bytes(resp).await);
        let found = |id| tags.as_ref().and_then(|tags| exif::text(tags, id));
        assert_eq!(found(ARTIST).as_deref(), want, "{label}");
        let copyright = want.map(|_| "© 2026 Hanne");
        assert_eq!(found(COPYRIGHT).as_deref(), copyright, "{label}");
    }
}

#[tokio::test]
async fn export_writes_a_gain_map_for_hdr_photos_in_jpeg_unless_turned_off() {
    let server = MockServer::start().await;
    mock_original(&server, asset_id()).await;
    mock_asset_detail(&server).await;
    let hdr = json!({"basic": {"exposure_ev": 2.0}, "hdr": {"enabled": true}});
    let cropped = json!({
        "basic": {"exposure_ev": 2.0},
        "hdr": {"enabled": true},
        "geometry": { "crop": { "x": 0.4, "y": 0.4, "w": 0.1, "h": 0.1 } }
    });
    let cases = [
        (json!({"edits": hdr}), true),
        (json!({"edits": hdr, "hdr": true}), true),
        (json!({"edits": hdr, "hdr": false}), false),
        (json!({"edits": hdr, "format": "png"}), false),
        (json!({"edits": {"basic": {"exposure_ev": 2.0}}}), false),
        (
            json!({
                "edits": cropped,
                "resize_mode": "dimensions",
                "resize_width": 1500,
                "resize_height": 1500,
                "resize_enlarge": true,
                "output_sharpen_media": "screen"
            }),
            true,
        ),
    ];
    for (body, expected) in cases {
        let resp = export(&server, body.clone()).await;
        if resp.status() != StatusCode::OK {
            panic!("{body}: status {}", resp.status());
        }
        let bytes = body_bytes(resp).await;
        let has_map = bytes.windows(4).any(|w| w == b"MPF\0");
        if has_map != expected {
            panic!("{body}: gain map {has_map}, expected {expected}");
        }
    }
}

fn pq_nclx(bytes: &[u8]) -> bool {
    bytes
        .windows(8)
        .any(|w| &w[..4] == b"nclx" && w[4..8] == [0, 9, 0, 16])
}

#[tokio::test]
async fn export_writes_rec2020_pq_for_hdr_photos_in_avif_and_heic() {
    let (logs, _guard) = capture_logs(tracing::Level::ERROR);
    let server = MockServer::start().await;
    mock_original(&server, asset_id()).await;
    mock_asset_detail(&server).await;
    let hdr = json!({"basic": {"exposure_ev": 2.0}, "hdr": {"enabled": true}});
    let sdr = json!({"basic": {"exposure_ev": 2.0}});
    let cases = [
        (json!({"edits": hdr, "format": "avif"}), true),
        (json!({"edits": hdr, "format": "heic"}), true),
        (json!({"edits": hdr, "format": "avif", "hdr": false}), false),
        (json!({"edits": sdr, "format": "avif"}), false),
    ];
    for (body, expected) in cases {
        let resp = export(&server, body.clone()).await;
        if resp.status() != StatusCode::OK {
            panic!("{body}: status {}\n{}", resp.status(), logs.text());
        }
        let pq = pq_nclx(&body_bytes(resp).await);
        if pq != expected {
            panic!("{body}: pq {pq}, expected {expected}");
        }
    }
}
