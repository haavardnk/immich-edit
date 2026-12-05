use crate::common::*;
use axum::body::Body;
use axum::http::{Request, StatusCode};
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

    let ormbg = models.iter().find(|m| m["id"] == "ormbg").unwrap();
    assert_eq!(ormbg["tier"], "alternative");

    assert_eq!(json["active"].as_object().unwrap().len(), 0);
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
