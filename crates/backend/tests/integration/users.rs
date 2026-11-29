use crate::common::*;
use axum::http::StatusCode;
use tower::ServiceExt;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const OLA: &str = "7b1c2d3e-4f50-4a61-8b72-9c83d4e5f601";

#[tokio::test]
async fn a_user_lookup_answers_only_id_name_and_colour() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/api/users/{OLA}")))
        .and(header("x-api-key", "test-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": OLA,
            "name": "Ola",
            "email": "ola@photos.example.net",
            "avatarColor": "green",
            "profileImagePath": "",
            "profileChangedAt": "2026-11-01T10:00:00.000Z"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let app = test_app(&server).await;

    let resp = app
        .oneshot(get(&format!("/api/users/{OLA}")))
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let json = body_json(resp).await;
    assert_eq!(
        json,
        serde_json::json!({ "id": OLA, "name": "Ola", "avatarColor": "green" })
    );
}

#[tokio::test]
async fn an_unknown_user_is_an_upstream_rejection() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/api/users/{OLA}")))
        .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
            "message": "User not found",
            "error": "Bad Request",
            "statusCode": 400
        })))
        .mount(&server)
        .await;
    let app = test_app(&server).await;

    let resp = app
        .oneshot(get(&format!("/api/users/{OLA}")))
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let json = body_json(resp).await;
    assert_eq!(json["code"], "upstream_rejected");
}

#[tokio::test]
async fn a_user_id_must_be_a_uuid() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;

    let resp = app.oneshot(get("/api/users/me")).await.unwrap();

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_user_lookup_requires_auth() {
    let server = MockServer::start().await;
    mock_ping_ok(&server).await;
    let app = router(test_state(&server).await);

    let resp = app
        .oneshot(get(&format!("/api/users/{OLA}")))
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert!(
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .all(|request| !request.url.path().starts_with("/api/users"))
    );
}
