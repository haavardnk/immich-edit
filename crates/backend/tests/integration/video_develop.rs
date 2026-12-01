use crate::common::*;
use axum::http::StatusCode;
use axum::response::Response;
use immich_edit_backend::app;
use immich_edit_backend::asset_key::AssetKey;
use immich_edit_backend::services::apply_preset::{APPLY_PRESET_KIND, run_apply_preset_item};
use immich_edit_backend::services::paste_edits::{PASTE_EDITS_KIND, run_paste_edits_item};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::MockServer;

const REFUSAL: &str = "Videos cannot be edited";

async fn send(app: &axum::Router, method: &str, uri: String, body: Value) -> Response {
    app.clone()
        .oneshot(json_request(method, &uri, body))
        .await
        .unwrap()
}

async fn assert_refused(resp: Response, what: &str) {
    assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY, "{what}");
    let body = body_json(resp).await;
    assert!(body.to_string().contains(REFUSAL), "{what}: {body}");
}

#[tokio::test]
async fn develop_writes_on_a_video_are_refused_and_store_nothing() {
    let server = MockServer::start().await;
    mock_video_detail(&server).await;
    let app = test_app(&server).await;
    let id = asset_id();

    let put = send(
        &app,
        "PUT",
        format!("/api/assets/{id}/edits"),
        exposure_manifest(0.5),
    )
    .await;
    assert_refused(put, "put edits").await;
    let copy = send(&app, "POST", format!("/api/assets/{id}/copies"), json!({})).await;
    assert_refused(copy, "create copy").await;
    let snapshot = send(
        &app,
        "POST",
        format!("/api/assets/{id}/snapshots"),
        json!({ "name": "Warm", "manifest": exposure_manifest(0.5) }),
    )
    .await;
    assert_refused(snapshot, "create snapshot").await;

    assert!(history(&app, id).await.is_empty());
    for listing in ["copies", "snapshots"] {
        let resp = app
            .clone()
            .oneshot(get(&format!("/api/assets/{id}/{listing}")))
            .await
            .unwrap();
        assert_eq!(body_json(resp).await, json!([]), "{listing}");
    }
}

#[tokio::test]
async fn history_restore_is_refused_once_the_asset_is_a_video() {
    let server = MockServer::start().await;
    mock_asset_detail(&server).await;
    let app = test_app(&server).await;
    let id = asset_id();
    let saved = put_edits(&app, id, exposure_manifest(0.5)).await;
    put_edits(&app, id, exposure_manifest(1.5)).await;
    let entry_id = history_entry_id(&app, id, &saved["hash"]).await;

    server.reset().await;
    mock_video_detail(&server).await;
    assert_refused(restore_history(&app, id, entry_id).await, "restore").await;
}

#[tokio::test]
async fn edit_jobs_fail_the_video_item_without_writing_edits() {
    let server = MockServer::start().await;
    mock_video_detail(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let app = wrap_auth(app::router(state.clone()), token.clone());
    let preset = send(
        &app,
        "POST",
        "/api/presets".into(),
        json!({ "name": "Warm", "manifest": exposure_manifest(1.5) }),
    )
    .await;
    let preset_id = body_json(preset).await["id"].clone();
    let key = AssetKey::from(asset_id());

    let apply = JobSeed::new(APPLY_PRESET_KIND)
        .params(json!({ "preset_id": preset_id }))
        .create(&state, &token)
        .await;
    let paste = JobSeed::new(PASTE_EDITS_KIND)
        .params(json!({ "manifest": exposure_manifest(0.5) }))
        .create(&state, &token)
        .await;
    let applied = run_apply_preset_item(&state, &apply, key).await;
    let pasted = run_paste_edits_item(&state, &paste, key).await;

    for (job, outcome) in [("apply preset", applied), ("paste edits", pasted)] {
        let err = outcome.expect_err(job).to_string();
        assert!(err.contains(REFUSAL), "{job}: {err}");
    }
    assert!(history(&app, asset_id()).await.is_empty());
}
