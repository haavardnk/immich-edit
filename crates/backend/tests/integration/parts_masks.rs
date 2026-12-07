use axum::http::StatusCode;
use immich_edit_backend::config::MlRuntimeMode;
use immich_edit_backend::state::AppState;
use serde_json::Value;
use tower::ServiceExt;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::common::{
    asset_id, body_json, install_catalog_bytes, json_request, seed_and_wrap, segmentation_with,
    test_state,
};

async fn mock_faces(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/api/faces"))
        .and(query_param("id", asset_id().to_string()))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
            {
                "id": "face-shown",
                "imageWidth": 1000,
                "imageHeight": 500,
                "boundingBoxX1": 100,
                "boundingBoxY1": 100,
                "boundingBoxX2": 200,
                "boundingBoxY2": 200,
                "person": null
            },
            {
                "id": "face-hidden",
                "imageWidth": 1000,
                "imageHeight": 500,
                "boundingBoxX1": 300,
                "boundingBoxY1": 100,
                "boundingBoxX2": 400,
                "boundingBoxY2": 200,
                "person": {
                    "id": "33333333-0000-0000-0000-000000000001",
                    "name": "Hidden",
                    "isHidden": true
                }
            }
        ])))
        .mount(server)
        .await;
}

async fn parts_state(server: &MockServer, mode: MlRuntimeMode) -> AppState {
    mock_faces(server).await;
    let state = segmentation_with(server, mode).await;
    install_catalog_bytes(&state, "sam3_parts", b"sam3").await;
    state
}

async fn parts_error(state: AppState, server: &MockServer, body: Value) -> String {
    let app = seed_and_wrap(server, state).await;
    let res = app
        .oneshot(json_request(
            "POST",
            &format!("/api/assets/{}/masks/generate", asset_id()),
            body,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    body_json(res).await["message"].as_str().unwrap().to_owned()
}

async fn requested_paths(server: &MockServer) -> Vec<String> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_owned())
        .filter(|p| p.starts_with("/api/assets") || p == "/api/faces")
        .collect()
}

fn lips_for(face_id: &str) -> Value {
    serde_json::json!({ "kind": "parts", "class": "lips", "face_id": face_id })
}

#[tokio::test]
async fn parts_masks_are_rejected_when_segmentation_is_off() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let message = parts_error(state, &server, lips_for("face-shown")).await;
    assert_eq!(message, "segmentation is disabled on this server");
}

#[tokio::test]
async fn parts_masks_need_an_installed_parts_model() {
    let server = MockServer::start().await;
    let state = segmentation_with(&server, MlRuntimeMode::Auto).await;
    let message = parts_error(state, &server, lips_for("face-shown")).await;
    assert_eq!(message, "no model installed for parts");
}

#[tokio::test]
async fn parts_masks_need_a_class() {
    let server = MockServer::start().await;
    let state = parts_state(&server, MlRuntimeMode::Auto).await;
    let message = parts_error(state, &server, serde_json::json!({ "kind": "parts" })).await;
    assert_eq!(message, "parts masks need a class");
}

#[tokio::test]
async fn an_unknown_part_wins_over_the_gpu_and_face_checks() {
    for class in ["person", "nose", ""] {
        let server = MockServer::start().await;
        let state = parts_state(&server, MlRuntimeMode::Cpu).await;
        let body = serde_json::json!({ "kind": "parts", "class": class, "face_id": "face-hidden" });
        let message = parts_error(state, &server, body).await;
        assert_eq!(message, format!("unknown mask class: {class}"));
        assert_eq!(requested_paths(&server).await, Vec::<String>::new());
    }
}

#[tokio::test]
async fn a_cpu_runtime_is_refused_before_the_face_lookup() {
    let server = MockServer::start().await;
    let state = parts_state(&server, MlRuntimeMode::Cpu).await;
    let message = parts_error(state, &server, lips_for("face-hidden")).await;
    assert_eq!(message, "SAM 3 needs a GPU");
    assert_eq!(requested_paths(&server).await, Vec::<String>::new());
}

#[tokio::test]
async fn a_gpu_that_failed_to_open_is_refused_before_the_face_lookup() {
    let server = MockServer::start().await;
    let state = parts_state(&server, MlRuntimeMode::Auto).await;
    let install = state
        .models
        .find_by_catalog("sam3_parts")
        .await
        .unwrap()
        .unwrap()
        .id;
    state.segment.parts_gpu().record(&install, false);
    let message = parts_error(state, &server, lips_for("face-shown")).await;
    assert_eq!(message, "SAM 3 needs a GPU");
    assert_eq!(requested_paths(&server).await, Vec::<String>::new());
}

#[tokio::test]
async fn an_install_with_a_missing_file_is_refused_before_rendering() {
    let server = MockServer::start().await;
    let state = parts_state(&server, MlRuntimeMode::Auto).await;
    let paths = state.models.resolve_paths("sam3_parts").await.unwrap();
    std::fs::remove_file(&paths.extra[1]).unwrap();
    let body = serde_json::json!({ "kind": "parts", "class": "hair" });
    let message = parts_error(state, &server, body).await;
    assert_eq!(message, "no model installed for parts");
    assert_eq!(requested_paths(&server).await, Vec::<String>::new());
}

#[tokio::test]
async fn an_unknown_or_hidden_face_is_rejected_before_rendering() {
    for (mode, face_id) in [
        (MlRuntimeMode::Auto, "face-missing"),
        (MlRuntimeMode::Gpu, "face-hidden"),
        (MlRuntimeMode::Auto, ""),
    ] {
        let server = MockServer::start().await;
        let state = parts_state(&server, mode).await;
        let message = parts_error(state, &server, lips_for(face_id)).await;
        assert_eq!(message, "unknown face", "{face_id}");
        assert_eq!(requested_paths(&server).await, ["/api/faces"], "{face_id}");
    }
}

#[tokio::test]
async fn parts_bake_parameters_are_validated_first() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let body = serde_json::json!({ "kind": "parts", "class": "lips", "grow": f32::MAX });
    let message = parts_error(state, &server, body).await;
    assert!(message.starts_with("grow out of range"), "{message}");
}
