use crate::common::*;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use immich_edit_backend::config::MlRuntimeMode;
use immich_edit_backend::state::AppState;
use tower::ServiceExt;
use wiremock::MockServer;

#[tokio::test]
async fn models_list_requires_auth() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let app = router(test_state(&server).await);
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/masks/models")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn models_list_reports_catalog_and_install_state() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let app = router(state);
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/masks/models")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let json = body_json(resp).await;
    assert_eq!(json["enabled"], false);
    assert_eq!(json["runtime"], "off");
    let models = json["models"].as_array().unwrap();
    assert!(!models.is_empty());

    let birefnet = models.iter().find(|m| m["id"] == "birefnet_lite").unwrap();
    assert_eq!(birefnet["kind"], "subject");
    assert_eq!(birefnet["tier"], "recommended");
    assert_eq!(birefnet["license"], "MIT");
    assert_eq!(birefnet["installed"], false);
    assert_eq!(birefnet["installing"], false);
    assert_eq!(birefnet["progress_bytes"], 0);
    assert!(birefnet["install_error"].is_null());
    assert!(birefnet["size_bytes"].as_u64().unwrap() > 0);
    assert!(birefnet["gpu_mb"].as_u64().unwrap() > 0);

    assert_eq!(birefnet["requires_acceptance"], false);
    assert_eq!(birefnet["gpu_only"], false);
    assert!(birefnet["licence_url"].is_null());
    assert_eq!(birefnet["file_count"], 1);
    let sam2 = models.iter().find(|m| m["id"] == "sam2_tiny").unwrap();
    assert_eq!(sam2["file_count"], 2);
    for model in models.iter().filter(|m| m["id"] != "sam3_parts") {
        assert!(model["licence_terms"].is_null(), "{}", model["id"]);
    }

    let ormbg = models.iter().find(|m| m["id"] == "ormbg").unwrap();
    assert_eq!(ormbg["tier"], "alternative");

    let sam3 = models.iter().find(|m| m["id"] == "sam3_parts").unwrap();
    assert_eq!(sam3["name"], "SAM 3");
    assert_eq!(sam3["kind"], "parts");
    assert_eq!(sam3["tier"], "optional");
    assert_eq!(sam3["license"], "SAM License");
    assert_eq!(sam3["source"], "jessolmstead/greycard-sam3");
    assert_eq!(sam3["requires_acceptance"], true);
    assert_eq!(sam3["gpu_only"], true);
    assert_eq!(
        sam3["licence_url"],
        "https://huggingface.co/jessolmstead/greycard-sam3/blob/1e8b05a723c0dfa07b932c6748c75dd77b7cbaa3/LICENSE"
    );
    assert_eq!(sam3["size_bytes"], 908_762_234u64 + 129_854_990 + 524_962);
    assert_eq!(sam3["input_edge"], 1008);
    assert_eq!(sam3["file_count"], 3);
    assert_eq!(
        sam3["licence_terms"],
        "This model is under Meta's SAM License, not an open-source licence. Whoever downloads it agrees to its terms, including trade-control and sanctions rules."
    );

    assert_eq!(json["active"].as_object().unwrap().len(), 0);
    assert_eq!(json["parts_masks"], false);
}

#[tokio::test]
async fn parts_are_listed_in_menu_order() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let json = list_models(state, &token).await;

    let groups: Vec<(&str, &str)> = json["part_groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| (g["id"].as_str().unwrap(), g["name"].as_str().unwrap()))
        .collect();
    assert_eq!(
        groups,
        [("face", "Face"), ("body", "Body"), ("clothing", "Clothing")]
    );
    let parts: Vec<(&str, &str, &str)> = json["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["id"].as_str().unwrap(),
                p["name"].as_str().unwrap(),
                p["group"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        parts,
        [
            ("face", "Face", "face"),
            ("face_skin", "Face skin", "face"),
            ("eyes", "Eyes", "face"),
            ("iris", "Iris", "face"),
            ("eyebrows", "Eyebrows", "face"),
            ("lips", "Lips", "face"),
            ("teeth", "Teeth", "face"),
            ("mouth", "Mouth", "face"),
            ("skin", "Skin", "body"),
            ("hair", "Hair", "body"),
            ("hands", "Hands", "body"),
            ("clothing", "All clothing", "clothing"),
            ("upper_clothing", "Upper body", "clothing"),
            ("lower_clothing", "Lower body", "clothing"),
            ("shoes", "Shoes", "clothing"),
        ]
    );
}

#[tokio::test]
async fn parts_masks_need_the_model_and_a_runtime_that_can_use_the_gpu() {
    for (mode, installed, want, available) in [
        (MlRuntimeMode::Auto, false, false, true),
        (MlRuntimeMode::Gpu, false, false, true),
        (MlRuntimeMode::Auto, true, true, true),
        (MlRuntimeMode::Gpu, true, true, true),
        (MlRuntimeMode::Cpu, false, false, false),
        (MlRuntimeMode::Cpu, true, false, false),
        (MlRuntimeMode::Off, true, false, false),
    ] {
        let server = MockServer::start().await;
        mock_ping_ok(&server).await;
        let state = segmentation_with(&server, mode).await;
        if installed {
            install_catalog_bytes(&state, "sam3_parts", b"sam3").await;
        }
        let token = seed_session(&server, &state).await;
        let json = list_models(state, &token).await;
        assert_eq!(json["parts_masks"], want, "{mode:?} installed {installed}");
        assert_eq!(
            json["parts_available"], available,
            "{mode:?} installed {installed}"
        );
        let active = json["active"]["parts"].as_str();
        assert_eq!(active, installed.then_some("sam3_parts"), "{mode:?}");
    }
}

#[tokio::test]
async fn a_failed_gpu_open_hides_parts_masks_until_the_model_is_reinstalled() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let state = segmentation_with(&server, MlRuntimeMode::Auto).await;
    install_catalog_bytes(&state, "sam3_parts", b"sam3").await;
    let token = seed_session(&server, &state).await;
    let install = state
        .models
        .find_by_catalog("sam3_parts")
        .await
        .unwrap()
        .unwrap()
        .id;

    state.segment.parts_gpu().record(&install, true);
    assert_eq!(
        list_models(state.clone(), &token).await["parts_masks"],
        true
    );
    state.segment.parts_gpu().record(&install, false);
    let json = list_models(state.clone(), &token).await;
    assert_eq!(json["parts_masks"], false);
    assert_eq!(json["parts_available"], false);

    state.models.remove("sam3_parts").await.unwrap();
    install_catalog_bytes(&state, "sam3_parts", b"sam3").await;
    assert_eq!(list_models(state, &token).await["parts_masks"], true);
}

#[tokio::test]
async fn selecting_unknown_model_is_not_found() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let app = router(state);
    let resp = app
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/admin/masks/default")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"kind":"subject","model_id":"nope"}"#.to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn selecting_model_of_wrong_kind_is_rejected() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let app = router(state);
    let resp = app
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/admin/masks/default")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"kind":"sky","model_id":"ormbg"}"#.to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn selecting_uninstalled_model_is_rejected() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let app = router(state);
    let resp = app
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/admin/masks/default")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"kind":"subject","model_id":"ormbg"}"#.to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn installing_unknown_model_is_not_found() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let app = router(state);
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/models/not-a-real-model")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn cancelling_an_install_is_idempotent_for_catalog_models() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let app = router(state);
    for (id, want) in [
        ("ormbg", StatusCode::NO_CONTENT),
        ("not-a-real-model", StatusCode::NOT_FOUND),
    ] {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/admin/models/{id}/install"))
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), want, "{id}");
    }
}

#[tokio::test]
async fn removing_uninstalled_model_is_not_found() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let app = router(state);
    let resp = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/admin/models/ormbg")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

async fn list_models(state: AppState, token: &str) -> serde_json::Value {
    let resp = router(state)
        .oneshot(
            Request::builder()
                .uri("/api/masks/models")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await
}

fn available_ids(json: &serde_json::Value) -> Vec<&str> {
    json["semantic_classes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["available"] == true)
        .map(|c| c["id"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn scene_classes_follow_the_active_scene_model() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;

    let json = list_models(state.clone(), &token).await;
    let groups: Vec<&str> = json["semantic_groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["id"].as_str().unwrap())
        .collect();
    assert_eq!(groups, ["landscape", "plants", "buildings", "animals"]);
    assert_eq!(json["semantic_groups"][2]["name"], "Buildings & streets");
    assert_eq!(json["semantic_groups"][3]["name"], "Animals & vehicles");
    let person = json["semantic_classes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "person")
        .unwrap();
    assert!(person["group"].is_null(), "{person}");
    assert_eq!(json["people_masks"], false);
    let snow = json["semantic_classes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "snow")
        .unwrap();
    assert_eq!(snow["name"], "Snow");
    assert_eq!(snow["group"], "landscape");
    let all = json["semantic_classes"].as_array().unwrap().len();
    assert_eq!(available_ids(&json).len(), all);

    install_catalog_bytes(&state, "segformer_b2_ade", b"segformer").await;
    let json = list_models(state.clone(), &token).await;
    assert_eq!(json["active"]["semantic"], "segformer_b2_ade");
    assert_eq!(json["semantic_classes"].as_array().unwrap().len(), all);
    let ids = available_ids(&json);
    assert!(!ids.contains(&"snow"));
    assert!(ids.contains(&"water"));
    assert_eq!(ids.len(), all - 1);
    assert_eq!(json["people_masks"], false);

    install_catalog_bytes(&state, "eomt_s_coco", b"eomt").await;
    let json = list_models(state, &token).await;
    assert_eq!(json["active"]["semantic"], "eomt_s_coco");
    assert_eq!(available_ids(&json).len(), all);
    assert_eq!(json["people_masks"], true);
}
