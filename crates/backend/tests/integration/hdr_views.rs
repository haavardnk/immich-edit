use crate::common::*;
use axum::http::StatusCode;
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::MockServer;

fn hdr_manifest() -> Value {
    json!({
        "schema_version": 2,
        "ops": {
            "exposure": { "ev": 2.0 },
            "hdr": { "enabled": true, "headroom_stops": 3.0 }
        }
    })
}

struct Shown {
    etag: String,
    gain_map: bool,
    hdr: Option<Value>,
}

async fn shown(app: &axum::Router, uri: &str) -> Shown {
    let resp = app.clone().oneshot(get(uri)).await.unwrap();
    if resp.status() != StatusCode::OK {
        panic!("{uri}: status {}", resp.status());
    }
    let etag = header_str(&resp, "etag").expect("etag");
    let hdr = header_str(&resp, "x-hdr").map(|v| serde_json::from_str(&v).unwrap());
    let bytes = body_bytes(resp).await;
    Shown {
        etag,
        gain_map: bytes.windows(4).any(|w| w == b"MPF\0"),
        hdr,
    }
}

async fn edited_app(server: &MockServer) -> (axum::Router, String) {
    let id = asset_id();
    mock_original(server, id).await;
    mock_asset_detail(server).await;
    let app = test_app(server).await;
    let saved = put_edits(&app, id, hdr_manifest()).await;
    (app, saved["hash"].as_str().unwrap().to_string())
}

#[tokio::test]
async fn the_persisted_preview_carries_hdr_only_when_asked() {
    let server = MockServer::start().await;
    let (app, _) = edited_app(&server).await;
    let id = asset_id();
    let sdr = shown(&app, &format!("/api/assets/{id}/preview?max=256")).await;
    let hdr = shown(&app, &format!("/api/assets/{id}/preview?max=256&hdr=true")).await;
    if sdr.gain_map || !hdr.gain_map {
        panic!("gain maps: sdr {}, hdr {}", sdr.gain_map, hdr.gain_map);
    }
    if sdr.etag == hdr.etag {
        panic!("hdr must change the etag: {}", sdr.etag);
    }
    let expected = json!({"source": null, "enabled": true, "headroom_stops": 3.0, "frame": true});
    if hdr.hdr.as_ref() != Some(&expected) {
        panic!("hdr frame header: {:?}", hdr.hdr);
    }
    let sdr_header = sdr
        .hdr
        .expect("an hdr photo shown in sdr still names its hdr");
    if sdr_header["frame"] != false || sdr_header["enabled"] != true {
        panic!("sdr frame header: {sdr_header}");
    }
    let clipped = shown(
        &app,
        &format!("/api/assets/{id}/preview?max=256&hdr=true&clip=true"),
    )
    .await;
    if clipped.gain_map {
        panic!("the clip warning must show sdr");
    }
}

#[tokio::test]
async fn an_sdr_photo_asked_for_hdr_stays_sdr_without_a_header() {
    let server = MockServer::start().await;
    let id = asset_id();
    mock_original(&server, id).await;
    let app = test_app(&server).await;
    let frame = shown(&app, &format!("/api/assets/{id}/preview?max=256&hdr=true")).await;
    if frame.gain_map || frame.hdr.is_some() {
        panic!(
            "sdr photo: gain map {}, header {:?}",
            frame.gain_map, frame.hdr
        );
    }
}

#[tokio::test]
async fn edited_thumbs_cache_hdr_and_sdr_apart() {
    let server = MockServer::start().await;
    let (app, hash) = edited_app(&server).await;
    let id = asset_id();
    let uri = |hdr: bool| format!("/api/assets/{id}/edited-thumb?h={hash}&size=128&hdr={hdr}");
    let sdr = shown(&app, &uri(false)).await;
    let hdr = shown(&app, &uri(true)).await;
    let sdr_again = shown(&app, &uri(false)).await;
    if sdr.gain_map || !hdr.gain_map || sdr_again.gain_map {
        panic!(
            "gain maps: sdr {}, hdr {}, sdr again {}",
            sdr.gain_map, hdr.gain_map, sdr_again.gain_map
        );
    }
    if sdr.etag == hdr.etag || sdr.etag != sdr_again.etag {
        panic!("etags: {} {} {}", sdr.etag, hdr.etag, sdr_again.etag);
    }
}

async fn facts(app: &axum::Router, query: &str) -> Value {
    let id = asset_id();
    let resp = app
        .clone()
        .oneshot(get(&format!("/api/assets/{id}/preview/hdr?{query}")))
        .await
        .unwrap();
    if resp.status() != StatusCode::OK {
        panic!("{query}: status {}", resp.status());
    }
    body_json(resp).await
}

#[tokio::test]
async fn the_frame_facts_match_what_the_persisted_preview_draws() {
    let server = MockServer::start().await;
    let (app, _) = edited_app(&server).await;
    let id = asset_id();
    for query in ["hdr=true", "hdr=false", "hdr=true&clip=true"] {
        let drawn = shown(&app, &format!("/api/assets/{id}/preview?max=256&{query}")).await;
        let told = facts(&app, query).await;
        if Some(&told) != drawn.hdr.as_ref() || told["frame"] != drawn.gain_map {
            panic!(
                "{query}: facts {told}, preview {:?} gain map {}",
                drawn.hdr, drawn.gain_map
            );
        }
    }
}

#[tokio::test]
async fn an_sdr_photo_has_no_frame_facts() {
    let server = MockServer::start().await;
    mock_original(&server, asset_id()).await;
    let app = test_app(&server).await;
    let told = facts(&app, "hdr=true").await;
    if told != Value::Null {
        panic!("sdr photo facts: {told}");
    }
}
