use crate::common::*;
use axum::body::Body;
use axum::http::{HeaderValue, Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn with_if_match(mut req: Request<Body>, value: &str) -> Request<Body> {
    req.headers_mut()
        .insert("if-match", HeaderValue::from_str(value).unwrap());
    req
}

fn is_identity(doc: &Value) -> bool {
    doc["manifest"]["ops"]
        .as_object()
        .is_some_and(|m| m.is_empty())
}

#[tokio::test]
async fn get_edits_returns_default_when_missing() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let id = asset_id();
    let resp = app
        .oneshot(get(&format!("/api/assets/{id}/edits")))
        .await
        .unwrap();
    if resp.status() != StatusCode::OK {
        panic!("status {}", resp.status());
    }
    let json = body_json(resp).await;
    if !is_identity(&json) {
        panic!("default document not empty: {json}");
    }
    if json["asset_id"].as_str() != Some(&id.to_string()) {
        panic!("asset id: {json}");
    }
}

#[tokio::test]
async fn put_then_get_then_delete_edits() {
    let server = MockServer::start().await;
    let id = asset_id();
    mock_asset_detail(&server).await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state).await;
    let uri = format!("/api/assets/{id}/edits");

    let saved = put_edits(
        &app,
        id,
        json!({
            "schema_version": 2,
            "ops": {
                "exposure": { "ev": 1.5 },
                "transform": { "rotate": 90 }
            }
        }),
    )
    .await;
    if saved["manifest"]["ops"]["exposure"]["ev"] != 1.5 {
        panic!("saved: {saved}");
    }
    if saved["immich_checksum"] != "abc" {
        panic!("checksum metadata: {saved}");
    }

    let got = body_json(app.clone().oneshot(get(&uri)).await.unwrap()).await;
    if got["manifest"]["ops"]["transform"]["rotate"] != 90 {
        panic!("get: {got}");
    }

    let resp = app
        .clone()
        .oneshot(empty_request("DELETE", &uri))
        .await
        .unwrap();
    if resp.status() != StatusCode::NO_CONTENT {
        panic!("delete status {}", resp.status());
    }

    let after = body_json(app.oneshot(get(&uri)).await.unwrap()).await;
    if !is_identity(&after) {
        panic!("post-delete identity: {after}");
    }
}

#[tokio::test]
async fn put_with_if_match_conflict_returns_current() {
    let server = MockServer::start().await;
    let id = asset_id();
    mock_asset_detail(&server).await;
    let app = test_app(&server).await;
    let uri = format!("/api/assets/{id}/edits");

    let saved = put_edits(&app, id, exposure_manifest(1.5)).await;
    let current_hash = saved["hash"].as_str().unwrap().to_string();

    let resp = app
        .clone()
        .oneshot(with_if_match(
            json_request("PUT", &uri, exposure_manifest(2.0)),
            "stale-hash",
        ))
        .await
        .unwrap();
    if resp.status() != StatusCode::CONFLICT {
        panic!("expected 409, got {}", resp.status());
    }
    let body = body_json(resp).await;
    if body["hash"].as_str() != Some(current_hash.as_str()) {
        panic!("conflict body hash: {body}");
    }

    let resp = app
        .oneshot(with_if_match(
            json_request("PUT", &uri, exposure_manifest(2.0)),
            &current_hash,
        ))
        .await
        .unwrap();
    if resp.status() != StatusCode::OK {
        panic!("matching if-match should succeed: {}", resp.status());
    }
}

#[tokio::test]
async fn delete_with_if_match_conflict_returns_current() {
    let server = MockServer::start().await;
    let id = asset_id();
    mock_asset_detail(&server).await;
    let app = test_app(&server).await;
    let uri = format!("/api/assets/{id}/edits");

    let saved = put_edits(&app, id, exposure_manifest(1.5)).await;
    let current_hash = saved["hash"].as_str().unwrap().to_string();

    let resp = app
        .clone()
        .oneshot(with_if_match(empty_request("DELETE", &uri), "stale-hash"))
        .await
        .unwrap();
    if resp.status() != StatusCode::CONFLICT {
        panic!("expected 409, got {}", resp.status());
    }
    let body = body_json(resp).await;
    if body["hash"].as_str() != Some(current_hash.as_str()) {
        panic!("conflict body hash: {body}");
    }

    let kept = body_json(app.clone().oneshot(get(&uri)).await.unwrap()).await;
    if kept["manifest"]["ops"]["exposure"]["ev"] != 1.5 {
        panic!("conflicting delete must not reset: {kept}");
    }

    let resp = app
        .oneshot(with_if_match(
            empty_request("DELETE", &uri),
            &format!("\"{current_hash}\""),
        ))
        .await
        .unwrap();
    if resp.status() != StatusCode::NO_CONTENT {
        panic!("matching if-match should delete: {}", resp.status());
    }
}

#[tokio::test]
async fn render_revision_changes_with_the_build() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;

    let list = body_json(app.oneshot(get("/api/edits")).await.unwrap()).await;
    let build = format!("-v{}", env!("CARGO_PKG_VERSION"));
    let carries_build = list["render_revision"]
        .as_str()
        .is_some_and(|revision| revision.ends_with(&build));
    if !carries_build {
        panic!("render revision must name the build so upgrades re-render: {list}");
    }
}

#[tokio::test]
async fn list_edits_stays_lean_unless_assets_are_requested() {
    let server = MockServer::start().await;
    let id = asset_id();
    mock_asset_detail(&server).await;
    let app = test_app(&server).await;

    put_edits(&app, id, exposure_manifest(1.5)).await;

    let lean = body_json(app.clone().oneshot(get("/api/edits")).await.unwrap()).await;
    let Some(render_revision) = lean["render_revision"].as_str().filter(|r| !r.is_empty()) else {
        panic!("list lost its render revision: {lean}");
    };
    if lean["items"][0]["revision"] != render_revision {
        panic!("an entry without AI denoise must carry the render revision: {lean}");
    }
    let lean = &lean["items"];
    let entry = lean[0].as_object().expect("entry object");
    let mut keys: Vec<&str> = entry.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["hash", "id", "revision", "updated_at"] {
        panic!("default list shape changed: {lean}");
    }

    let rich = body_json(
        app.oneshot(get("/api/edits?with_assets=true"))
            .await
            .unwrap(),
    )
    .await;
    let rich = &rich["items"];
    if rich[0]["asset"]["originalFileName"] != "DSC0001.ARW" {
        panic!("enriched list: {rich}");
    }
    if rich[0]["hash"] != lean[0]["hash"] || rich[0]["revision"] != lean[0]["revision"] {
        panic!("enriched entry lost its hash or revision: {rich}");
    }
}

#[tokio::test]
async fn edited_assets_leave_out_trashed_photos() {
    let server = MockServer::start().await;
    let kept = Uuid::from_u128(0xb1);
    let trashed = Uuid::from_u128(0xb2);
    for id in [kept, trashed] {
        Mock::given(method("GET"))
            .and(path(format!("/api/assets/{id}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": id, "originalFileName": "A.ARW", "type": "IMAGE", "isTrashed": id == trashed
            })))
            .mount(&server)
            .await;
    }
    let app = test_app(&server).await;
    put_edits(&app, kept, exposure_manifest(1.0)).await;
    put_edits(&app, trashed, exposure_manifest(1.0)).await;

    let list = body_json(
        app.oneshot(get("/api/edits?with_assets=true"))
            .await
            .unwrap(),
    )
    .await;
    let ids: Vec<&Value> = list["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|item| &item["id"])
        .collect();
    assert_eq!(ids, [&json!(kept)]);
}

#[tokio::test]
async fn auto_edits_rejects_malformed_body() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/assets/{}/edits/auto", Uuid::new_v4()))
                .header("content-type", "application/json")
                .body(Body::from("{ not json"))
                .unwrap(),
        )
        .await
        .unwrap();
    if resp.status() != StatusCode::BAD_REQUEST {
        panic!("status {}", resp.status());
    }
}

#[tokio::test]
async fn auto_edits_meter_faces_without_depending_on_them() {
    for faces_status in [200, 500] {
        let server = MockServer::start().await;
        let id = asset_id();
        mock_original(&server, id).await;
        Mock::given(method("GET"))
            .and(path("/api/faces"))
            .respond_with(ResponseTemplate::new(faces_status).set_body_json(json!([{
                "id": "11111111-0000-0000-0000-000000000001",
                "imageWidth": 1000,
                "imageHeight": 500,
                "boundingBoxX1": 400,
                "boundingBoxY1": 150,
                "boundingBoxX2": 600,
                "boundingBoxY2": 350
            }])))
            .mount(&server)
            .await;
        let app = seed_and_wrap(&server, test_state(&server).await).await;
        let resp = app
            .oneshot(json_request(
                "POST",
                &format!("/api/assets/{id}/edits/auto"),
                json!({}),
            ))
            .await
            .unwrap();
        if resp.status() != StatusCode::OK {
            panic!("faces {faces_status}: auto status {}", resp.status());
        }
        let edits = body_json(resp).await;
        if !edits["basic"]["exposure_ev"].is_f64() {
            panic!("faces {faces_status}: auto returned {edits}");
        }
        let asked = server
            .received_requests()
            .await
            .unwrap_or_default()
            .iter()
            .any(|r| r.url.path() == "/api/faces");
        if !asked {
            panic!("faces {faces_status}: auto never asked Immich for faces");
        }
    }
}

#[tokio::test]
async fn white_balance_sample_rejects_out_of_range_point() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(json_request(
            "POST",
            &format!("/api/assets/{}/edits/white-balance", Uuid::new_v4()),
            json!({ "u": 1.5, "v": 0.5 }),
        ))
        .await
        .unwrap();
    if resp.status() != StatusCode::BAD_REQUEST {
        panic!("status {}", resp.status());
    }
}

#[tokio::test]
async fn white_balance_as_shot_reads_the_camera_white() {
    let server = MockServer::start().await;
    let id = asset_id();
    mock_original(&server, id).await;
    let app = seed_and_wrap(&server, test_state(&server).await).await;
    let resp = app
        .oneshot(json_request(
            "POST",
            &format!("/api/assets/{id}/edits/white-balance/as-shot"),
            json!({}),
        ))
        .await
        .unwrap();
    if resp.status() != StatusCode::OK {
        panic!("status {}", resp.status());
    }
    let white = body_json(resp).await;
    let kelvin = white["kelvin"].as_f64().unwrap_or_default();
    let tint = white["tint"].as_f64().unwrap_or(f64::NAN);
    if white["raw"] != true
        || !(2500.0..10000.0).contains(&kelvin)
        || !(-150.0..=150.0).contains(&tint)
    {
        panic!("implausible as-shot white: {white}");
    }
}

#[tokio::test]
async fn white_balance_auto_rejects_malformed_body() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!(
                    "/api/assets/{}/edits/white-balance/auto",
                    Uuid::new_v4()
                ))
                .header("content-type", "application/json")
                .body(Body::from("{ not json"))
                .unwrap(),
        )
        .await
        .unwrap();
    if resp.status() != StatusCode::BAD_REQUEST {
        panic!("status {}", resp.status());
    }
}
