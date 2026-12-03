use crate::common::*;
use axum::body::Body;
use axum::http::Request;
use immich_edit_backend::asset_key::AssetKey;
use immich_edit_backend::services::paste_edits::{PASTE_EDITS_KIND, run_paste_edits_item};
use tower::ServiceExt;
use uuid::Uuid;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn mock_asset_named(server: &MockServer, id: Uuid, file_name: &str) {
    Mock::given(method("GET"))
        .and(path(format!("/api/assets/{id}")))
        .and(header("x-api-key", TEST_API_KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": id,
            "originalFileName": file_name,
            "type": "IMAGE",
            "ownerId": test_user_id(),
            "exifInfo": { "make": "SONY", "model": "ILCE-7M3", "lensModel": "FE 35mm F1.8" },
        })))
        .mount(server)
        .await;
}

async fn lens_auto(app: &axum::Router, id: Uuid) -> serde_json::Value {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/assets/{id}/lens-profile"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    body_json(res).await["auto"].clone()
}

#[tokio::test]
async fn embedded_dng_corrections_turn_the_automatic_lens_profile_off() {
    let server = MockServer::start().await;
    let cases = [
        ("DJI_0765.DNG", "DJI_FC7303_16-9.dng", false),
        ("R0000001.dng", "Ricoh_GR_12bit_4-3.dng", true),
    ];
    let mut ids = Vec::new();
    for (name, fixture, _) in cases {
        let id = Uuid::new_v4();
        mock_asset_named(&server, id, name).await;
        mock_original_with(&server, id, raw_response(fixture, "image/x-adobe-dng")).await;
        ids.push(id);
    }
    let missing = Uuid::new_v4();
    mock_asset_named(&server, missing, "DSC0001.ARW").await;
    let app = test_app(&server).await;

    for ((name, _, expected), id) in cases.iter().zip(&ids) {
        assert_eq!(lens_auto(&app, *id).await, *expected, "{name}");
    }
    assert_eq!(lens_auto(&app, missing).await, true);
}

async fn get_json(app: &axum::Router, uri: String) -> serde_json::Value {
    let res = app
        .clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert!(res.status().is_success(), "{}", res.status());
    body_json(res).await
}

#[tokio::test]
async fn a_lens_picked_from_the_choices_replaces_the_matched_profile() {
    let server = MockServer::start().await;
    let id = Uuid::new_v4();
    mock_asset_named(&server, id, "DSC0001.ARW").await;
    let app = test_app(&server).await;

    let matched = get_json(&app, format!("/api/assets/{id}/lens-profile")).await;
    assert_eq!(matched["matched"], true);
    assert_eq!(matched["picked"], false);

    let choices = get_json(&app, format!("/api/assets/{id}/lens-profiles")).await;
    let choices = choices.as_array().expect("choice list");
    let picked = choices
        .iter()
        .find(|choice| choice["adapted"] == false && Some(&choice["name"]) != matched.get("lens"))
        .expect("another native lens");
    assert!(choices.iter().any(|choice| choice["adapted"] == true));
    let name = picked["name"].as_str().unwrap();

    let uri = format!(
        "/api/assets/{id}/lens-profile?lens={}",
        url::form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>()
    );
    let profile = get_json(&app, uri).await;
    assert_eq!(profile["picked"], true);
    assert_eq!(profile["lens"], name);
}

#[tokio::test]
async fn paste_projects_the_lens_profile_without_downloading_the_original() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let target = Uuid::new_v4();
    mock_asset_named(&server, target, "DSC0001.ARW").await;
    mock_original(&server, target).await;
    let job = JobSeed::new(PASTE_EDITS_KIND)
        .assets(&[target])
        .params(serde_json::json!({
            "tools": { "lens": true },
            "manifest": { "schema_version": 3, "ops": { "lens_profile": {
                "profile_enabled": true, "k1": 0.5, "ca_enabled": false
            } } }
        }))
        .create(&state, &token)
        .await;

    run_paste_edits_item(&state, &job, AssetKey::from(target))
        .await
        .unwrap();

    assert_eq!(originals_fetched(&server, target).await, 0);
    let lens = state
        .edits
        .get_edits_or_default(job.user_id, AssetKey::from(target))
        .await
        .unwrap()
        .lens;
    assert_eq!(lens.profile_enabled, Some(true));
    assert_ne!(lens.k1, 0.5);
    assert_ne!(lens.k1, 0.0);
}
