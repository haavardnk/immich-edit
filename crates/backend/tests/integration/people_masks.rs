use axum::http::StatusCode;
use immich_edit_backend::state::AppState;
use serde_json::Value;
use tower::ServiceExt;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::common::{
    asset_id, body_json, install_catalog_bytes, json_request, seed_and_wrap, segmentation_on,
    test_state,
};

async fn mock_faces(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/api/faces"))
        .and(query_param("id", asset_id().to_string()))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
            {
                "imageWidth": 1000,
                "imageHeight": 500,
                "boundingBoxX1": 500,
                "boundingBoxY1": 100,
                "boundingBoxX2": 600,
                "boundingBoxY2": 200,
                "person": null
            },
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

async fn people_error(state: AppState, server: &MockServer, body: Value) -> Value {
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
    body_json(res).await
}

fn asset_requests(requests: &[wiremock::Request]) -> Vec<String> {
    requests
        .iter()
        .map(|r| r.url.path().to_owned())
        .filter(|p| p.starts_with("/api/assets"))
        .collect()
}

#[tokio::test]
async fn people_masks_are_rejected_when_segmentation_is_off() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let body = people_error(state, &server, serde_json::json!({ "kind": "people" })).await;
    assert_eq!(body["message"], "segmentation is disabled on this server");
}

#[tokio::test]
async fn people_masks_need_an_installed_scene_model() {
    let server = MockServer::start().await;
    let state = segmentation_on(&server).await;
    let body = people_error(state, &server, serde_json::json!({ "kind": "people" })).await;
    assert_eq!(body["message"], "no model installed for semantic");
}

#[tokio::test]
async fn people_masks_need_eomt_and_say_so_before_rendering() {
    let server = MockServer::start().await;
    mock_faces(&server).await;
    let state = segmentation_on(&server).await;
    install_catalog_bytes(&state, "segformer_b2_ade", b"segformer").await;
    let body = people_error(
        state,
        &server,
        serde_json::json!({ "kind": "people", "face_id": "face-shown" }),
    )
    .await;
    assert_eq!(body["message"], "People masks need the EoMT Scene model");
    let requests = server.received_requests().await.unwrap();
    assert!(requests.iter().all(|r| r.url.path() != "/api/faces"));
    assert_eq!(asset_requests(&requests), Vec::<String>::new());
}

#[tokio::test]
async fn an_unknown_hidden_or_blank_face_is_rejected_before_rendering() {
    for face_id in ["face-missing", "face-hidden", ""] {
        let server = MockServer::start().await;
        mock_faces(&server).await;
        let state = segmentation_on(&server).await;
        install_catalog_bytes(&state, "eomt_s_coco", b"eomt").await;
        let body = people_error(
            state,
            &server,
            serde_json::json!({ "kind": "people", "face_id": face_id }),
        )
        .await;
        assert_eq!(body["message"], "unknown face", "{face_id}");
        let requests = server.received_requests().await.unwrap();
        assert!(requests.iter().any(|r| r.url.path() == "/api/faces"));
        assert_eq!(asset_requests(&requests), Vec::<String>::new());
    }
}

#[tokio::test]
async fn people_mask_bake_parameters_are_validated_first() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let body = people_error(
        state,
        &server,
        serde_json::json!({ "kind": "people", "feather": -1.0 }),
    )
    .await;
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .starts_with("feather out of range"),
        "{body}"
    );
}
