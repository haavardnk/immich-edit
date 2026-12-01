use crate::common::*;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const IMMICH_CACHE: &str = "private, max-age=86400, stale-while-revalidate=2592000";

fn playback_path() -> String {
    format!("/api/assets/{}/video/playback", asset_id())
}

fn video_request(headers: &[(&str, &str)]) -> Request<Body> {
    headers
        .iter()
        .fold(
            Request::builder().uri(format!("/api/assets/{}/video", asset_id())),
            |req, (name, value)| req.header(*name, *value),
        )
        .body(Body::empty())
        .unwrap()
}

#[tokio::test]
async fn a_ranged_video_request_streams_the_part_with_its_validators() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(playback_path()))
        .and(header("range", "bytes=0-99"))
        .and(header("accept", "*/*"))
        .respond_with(
            ResponseTemplate::new(206)
                .insert_header("content-type", "video/mp4")
                .insert_header("content-range", "bytes 0-99/1000")
                .insert_header("accept-ranges", "bytes")
                .insert_header("etag", "\"v1\"")
                .insert_header("last-modified", "Tue, 01 Dec 2026 10:00:00 GMT")
                .insert_header("cache-control", IMMICH_CACHE)
                .set_body_bytes(vec![7u8; 100]),
        )
        .expect(1)
        .mount(&server)
        .await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(video_request(&[("range", "bytes=0-99")]))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
    for (name, expected) in [
        ("content-type", Some("video/mp4")),
        ("content-length", Some("100")),
        ("content-range", Some("bytes 0-99/1000")),
        ("accept-ranges", Some("bytes")),
        ("etag", Some("\"v1\"")),
        ("last-modified", Some("Tue, 01 Dec 2026 10:00:00 GMT")),
        ("cache-control", Some("private, no-cache")),
    ] {
        assert_eq!(header_str(&resp, name).as_deref(), expected, "{name}");
    }
    assert_eq!(body_bytes(resp).await, vec![7u8; 100]);
}

#[tokio::test]
async fn a_revalidated_video_passes_not_modified_through() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(playback_path()))
        .and(header("if-none-match", "\"v1\""))
        .respond_with(ResponseTemplate::new(304).insert_header("etag", "\"v1\""))
        .expect(1)
        .mount(&server)
        .await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(video_request(&[("if-none-match", "\"v1\"")]))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(header_str(&resp, "etag").as_deref(), Some("\"v1\""));
    assert_eq!(
        header_str(&resp, "cache-control").as_deref(),
        Some("private, no-cache")
    );
}

#[tokio::test]
async fn an_unsatisfiable_range_is_416_and_a_missing_video_stays_404() {
    for (upstream, expected, content_range) in [
        (
            ResponseTemplate::new(404).insert_header("content-range", "bytes */10"),
            StatusCode::RANGE_NOT_SATISFIABLE,
            Some("bytes */10"),
        ),
        (
            ResponseTemplate::new(404).set_body_json(serde_json::json!({ "message": "Not found" })),
            StatusCode::NOT_FOUND,
            None,
        ),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(playback_path()))
            .respond_with(upstream)
            .mount(&server)
            .await;
        let app = test_app(&server).await;
        let resp = app
            .oneshot(video_request(&[("range", "bytes=20-")]))
            .await
            .unwrap();
        assert_eq!(resp.status(), expected);
        assert_eq!(header_str(&resp, "content-range").as_deref(), content_range);
    }
}

#[tokio::test]
async fn video_playback_needs_a_session() {
    let server = MockServer::start().await;
    let app = router(test_state(&server).await);
    let resp = app.oneshot(video_request(&[])).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert!(
        server
            .received_requests()
            .await
            .unwrap_or_default()
            .is_empty()
    );
}

#[tokio::test]
async fn a_virtual_copy_has_no_video() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(get(&format!("/api/assets/{}_1/video", asset_id())))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let playback = server
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.url.path().ends_with("/video/playback"))
        .count();
    assert_eq!(playback, 0);
}

#[tokio::test]
async fn a_whole_video_keeps_its_ranges_and_is_never_gzipped() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(playback_path()))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "video/mp4")
                .insert_header("accept-ranges", "bytes")
                .set_body_bytes(vec![7u8; 1000]),
        )
        .mount(&server)
        .await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(video_request(&[("accept-encoding", "gzip")]))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(header_str(&resp, "content-encoding"), None);
    assert_eq!(header_str(&resp, "accept-ranges").as_deref(), Some("bytes"));
    assert_eq!(body_bytes(resp).await, vec![7u8; 1000]);
}

#[tokio::test]
async fn only_conditional_headers_cross_to_immich_and_only_media_types_come_back() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(playback_path()))
        .and(header("x-api-key", TEST_API_KEY))
        .and(header("if-range", "\"v1\""))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/html")
                .insert_header("set-cookie", "immich_access_token=leak")
                .set_body_bytes(vec![7u8; 10]),
        )
        .expect(1)
        .mount(&server)
        .await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(video_request(&[
            ("if-range", "\"v1\""),
            ("if-modified-since", "Tue, 01 Dec 2026 10:00:00 GMT"),
            ("x-forwarded-for", "203.0.113.9"),
        ]))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        header_str(&resp, "content-type").as_deref(),
        Some("application/octet-stream")
    );
    assert_eq!(header_str(&resp, "set-cookie"), None);
    let requests = server.received_requests().await.unwrap_or_default();
    let sent = requests
        .iter()
        .find(|r| r.url.path() == playback_path())
        .unwrap();
    assert_eq!(
        sent.headers.get("if-modified-since").unwrap(),
        "Tue, 01 Dec 2026 10:00:00 GMT"
    );
    for name in ["cookie", "authorization", "x-forwarded-for"] {
        assert!(!sent.headers.contains_key(name), "{name} reached Immich");
    }
}
