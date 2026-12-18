use crate::common::*;
use axum::http::{HeaderValue, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::matchers::{self, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn asset_thumb_proxies_bytes_and_content_type() {
    for (query, upstream) in [
        ("?size=preview", "preview"),
        ("?size=thumbnail", "thumbnail"),
        ("", "preview"),
    ] {
        let server = MockServer::start().await;
        mock_thumb(&server, upstream).await;
        let app = test_app(&server).await;
        let resp = app
            .oneshot(get(&format!("/api/assets/{}/thumb{query}", asset_id())))
            .await
            .unwrap();
        if resp.status() != StatusCode::OK {
            panic!("{query}: status {}", resp.status());
        }
        let ct = header_str(&resp, "content-type").unwrap_or_default();
        if !ct.starts_with("image/jpeg") {
            panic!("{query}: content-type: {ct}");
        }
        let bytes = body_bytes(resp).await;
        if &bytes[..2] != b"\xff\xd8" {
            panic!("{query}: not jpeg soi");
        }
    }
}

#[tokio::test]
async fn an_unversioned_asset_thumb_caches_for_a_day_and_revalidates_by_etag() {
    let server = MockServer::start().await;
    mock_thumb(&server, "preview").await;
    let app = test_app(&server).await;
    let uri = format!("/api/assets/{}/thumb?size=preview", asset_id());

    let resp = app.clone().oneshot(get(&uri)).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        header_str(&resp, "cache-control").as_deref(),
        Some("private, max-age=86400")
    );
    let etag = header_str(&resp, "etag").unwrap();
    assert!(etag.len() > 2 && etag.starts_with('"') && etag.ends_with('"'));

    let mut req = get(&uri);
    req.headers_mut()
        .insert("if-none-match", HeaderValue::from_str(&etag).unwrap());
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(header_str(&resp, "etag").as_deref(), Some(etag.as_str()));
    assert!(body_bytes(resp).await.is_empty());

    let mut req = get(&uri);
    req.headers_mut()
        .insert("if-none-match", HeaderValue::from_static("\"stale\""));
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_versioned_asset_thumb_is_immutable() {
    let server = MockServer::start().await;
    mock_thumb(&server, "preview").await;
    let app = test_app(&server).await;
    let uri = format!(
        "/api/assets/{}/thumb?size=preview&c=1QcSHQRnh493V4dIh4eXh1h4kJUI",
        asset_id()
    );

    let resp = app.clone().oneshot(get(&uri)).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        header_str(&resp, "cache-control").as_deref(),
        Some("private, max-age=31536000, immutable")
    );
    let etag = header_str(&resp, "etag").unwrap();

    let mut req = get(&uri);
    req.headers_mut()
        .insert("if-none-match", HeaderValue::from_str(&etag).unwrap());
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(
        header_str(&resp, "cache-control").as_deref(),
        Some("private, max-age=31536000, immutable")
    );

    let resp = app
        .oneshot(get(&format!(
            "/api/assets/{}/thumb?size=preview&c=",
            asset_id()
        )))
        .await
        .unwrap();
    assert_eq!(
        header_str(&resp, "cache-control").as_deref(),
        Some("private, max-age=86400")
    );
}

#[tokio::test]
async fn asset_thumb_rejects_bad_size() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(get(&format!("/api/assets/{}/thumb?size=nope", asset_id())))
        .await
        .unwrap();
    if resp.status() != StatusCode::BAD_REQUEST {
        panic!("status {}", resp.status());
    }
}

#[tokio::test]
async fn upstream_404_maps_to_404() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(get(&format!("/api/assets/{}", asset_id())))
        .await
        .unwrap();
    if resp.status() != StatusCode::NOT_FOUND {
        panic!("status {}", resp.status());
    }
}

#[tokio::test]
async fn asset_detail_returns_exif_and_favorite() {
    let server = MockServer::start().await;
    mock_asset_detail(&server).await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(get(&format!("/api/assets/{}", asset_id())))
        .await
        .unwrap();
    if resp.status() != StatusCode::OK {
        panic!("status {}", resp.status());
    }
    let json = body_json(resp).await;
    if json["isFavorite"] != true {
        panic!("favorite: {json}");
    }
    if json["exifInfo"]["rating"] != 4 {
        panic!("rating: {json}");
    }
    if json["exifInfo"]["exifImageWidth"] != 4032 {
        panic!("width: {json}");
    }
    if json["tags"][0]["value"] != "Landscape" {
        panic!("tags: {json}");
    }
    if json["ownerId"] != test_user_id().to_string() {
        panic!("owner: {json}");
    }
    if json["originalPath"] != "/library/2026/01/DSC0001.ARW" {
        panic!("path: {json}");
    }
    if json["thumbhash"] != "1QcSHQRnh493V4dIh4eXh1h4kJUI" {
        panic!("thumbhash: {json}");
    }
    if json["exifInfo"]["description"] != "Harbour at dawn" || json["exifInfo"]["latitude"] != 59.91
    {
        panic!("description and place: {json}");
    }
}

#[tokio::test]
async fn asset_update_forwards_a_description_for_the_source() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path(format!("/api/assets/{}", asset_id())))
        .and(matchers::body_json(json!({ "description": "Fjord" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": asset_id(),
            "originalFileName": "DSC0001.ARW",
            "exifInfo": { "description": "Fjord" },
            "tags": []
        })))
        .expect(1)
        .mount(&server)
        .await;
    let resp = test_app(&server)
        .await
        .oneshot(json_request(
            "PUT",
            &format!("/api/assets/{}_1", asset_id()),
            json!({ "description": "Fjord" }),
        ))
        .await
        .unwrap();
    if resp.status() != StatusCode::OK {
        panic!("status {}", resp.status());
    }
    let json = body_json(resp).await;
    if json["exifInfo"]["description"] != "Fjord" || json["copyOf"] != asset_id().to_string() {
        panic!("body: {json}");
    }
}

#[tokio::test]
async fn asset_update_clears_a_description_with_null_on_immich_4() {
    for ((major, minor), forwarded) in [((3, 4), json!("")), ((4, 0), Value::Null)] {
        let server = MockServer::start().await;
        mock_server_version(&server, major, minor, 0).await;
        Mock::given(method("PATCH"))
            .and(path(format!("/api/assets/{}", asset_id())))
            .and(matchers::body_json(json!({ "description": forwarded })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": asset_id(),
                "originalFileName": "DSC0001.ARW",
                "exifInfo": { "description": "" },
                "tags": []
            })))
            .expect(1)
            .mount(&server)
            .await;
        let resp = test_app(&server)
            .await
            .oneshot(json_request(
                "PUT",
                &format!("/api/assets/{}", asset_id()),
                json!({ "description": "" }),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "{major}.{minor}");
    }
}

#[tokio::test]
async fn asset_update_proxies_to_immich() {
    let server = MockServer::start().await;
    mock_asset_update(&server).await;
    let app = test_app(&server).await;
    let resp = app
        .oneshot(json_request(
            "PUT",
            &format!("/api/assets/{}", asset_id()),
            json!({"rating": 5, "isFavorite": true}),
        ))
        .await
        .unwrap();
    if resp.status() != StatusCode::OK {
        panic!("status {}", resp.status());
    }
    let json = body_json(resp).await;
    if json["exifInfo"]["rating"] != 5 {
        panic!("rating: {json}");
    }
}

#[tokio::test]
async fn asset_update_reports_immich_refusal() {
    for (upstream, expected) in [
        (
            ResponseTemplate::new(400).set_body_json(json!({
                "message": "Not found or no asset.update access",
                "error": "Bad Request",
                "statusCode": 400
            })),
            "Immich refused the request: Not found or no asset.update access",
        ),
        (
            ResponseTemplate::new(400).set_body_json(
                json!({ "message": ["rating must be <= 5", "rating must be an integer"] }),
            ),
            "Immich refused the request: rating must be <= 5; rating must be an integer",
        ),
        (
            ResponseTemplate::new(400).set_body_json(json!({
                "message": "Validation failed",
                "errors": [
                    {
                        "code": "too_big",
                        "path": ["rating"],
                        "message": "Too big: expected number to be <=5"
                    },
                    {
                        "code": "custom",
                        "path": [],
                        "message": "Latitude and longitude must be provided together"
                    },
                    {
                        "code": "too_big",
                        "path": ["exif", 0, "latitude"],
                        "message": "Too big: expected number to be <=90"
                    }
                ]
            })),
            "Immich refused the request: rating: Too big: expected number to be <=5; Latitude and longitude must be provided together; exif.0.latitude: Too big: expected number to be <=90",
        ),
        (
            ResponseTemplate::new(413).set_body_string("<html>too large</html>"),
            "Immich refused the request: HTTP 413",
        ),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path(format!("/api/assets/{}", asset_id())))
            .respond_with(upstream)
            .mount(&server)
            .await;
        let resp = test_app(&server)
            .await
            .oneshot(json_request(
                "PUT",
                &format!("/api/assets/{}", asset_id()),
                json!({"isFavorite": true}),
            ))
            .await
            .unwrap();
        if resp.status() != StatusCode::UNPROCESSABLE_ENTITY {
            panic!("{expected}: status {}", resp.status());
        }
        let json = body_json(resp).await;
        if json["code"] != "upstream_rejected" || json["message"] != expected {
            panic!("body: {json}");
        }
    }
}
