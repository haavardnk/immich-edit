use crate::common::*;
use axum::http::StatusCode;
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn capabilities(server: &MockServer) -> Value {
    let resp = test_app(server)
        .await
        .oneshot(get("/api/immich/capabilities"))
        .await
        .unwrap();
    if resp.status() != StatusCode::OK {
        panic!("capabilities returned {}", resp.status());
    }
    body_json(resp).await
}

#[tokio::test]
async fn structured_search_needs_immich_3_2() {
    for (major, minor, supported) in [(3, 0, false), (3, 1, false), (3, 2, true), (4, 0, true)] {
        let server = MockServer::start().await;
        mock_server_version(&server, major, minor, 1).await;
        let body = capabilities(&server).await;
        if body["structured_search"] != supported
            || body["immich_version"] != format!("{major}.{minor}.1")
        {
            panic!("{major}.{minor}: {body}");
        }
    }
}

#[tokio::test]
async fn tag_rename_needs_immich_3_3() {
    for (major, minor, supported) in [(3, 2, false), (3, 3, true), (4, 0, true)] {
        let server = MockServer::start().await;
        mock_server_version(&server, major, minor, 0).await;
        let body = capabilities(&server).await;
        if body["tag_rename"] != supported {
            panic!("{major}.{minor}: {body}");
        }
    }
}

#[tokio::test]
async fn structured_smart_search_and_album_pins_need_immich_4() {
    for (major, minor, supported) in [(3, 4, false), (4, 0, true), (4, 1, true)] {
        let server = MockServer::start().await;
        mock_server_version(&server, major, minor, 0).await;
        let body = capabilities(&server).await;
        if body["structured_smart"] != supported || body["album_pin"] != supported {
            panic!("{major}.{minor}: {body}");
        }
    }
}

#[tokio::test]
async fn search_modes_follow_immich_features() {
    for (features, smart, ocr) in [
        (Some((true, false)), true, false),
        (Some((false, true)), false, true),
        (None, true, true),
    ] {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, 3, 1).await;
        if let Some((smart_search, ocr)) = features {
            Mock::given(method("GET"))
                .and(path("/api/server/features"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "oauth": false,
                    "oauthAutoLaunch": false,
                    "passwordLogin": true,
                    "smartSearch": smart_search,
                    "ocr": ocr,
                })))
                .mount(&server)
                .await;
        }
        let body = capabilities(&server).await;
        if body["smart_search"] != smart || body["ocr"] != ocr {
            panic!("features {features:?}: {body}");
        }
    }
}

#[tokio::test]
async fn an_unreadable_version_falls_back_to_flat_search() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/server/version"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let body = capabilities(&server).await;
    if body["structured_search"] != false || !body["immich_version"].is_null() {
        panic!("unknown version: {body}");
    }
}

#[tokio::test]
async fn trash_follows_immich_features_and_config() {
    for (trash, days) in [(Some(true), Some(30)), (Some(false), None), (None, None)] {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, 3, 1).await;
        if let Some(trash) = trash {
            mock_trash_feature(&server, trash).await;
        }
        if let Some(days) = days {
            Mock::given(method("GET"))
                .and(path("/api/server/config"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "oauthButtonText": "",
                    "trashDays": days,
                })))
                .mount(&server)
                .await;
        }
        let body = capabilities(&server).await;
        if body["trash"] != trash.unwrap_or(false) || body["trash_days"] != json!(days) {
            panic!("trash {trash:?} days {days:?}: {body}");
        }
    }
}

#[tokio::test]
async fn a_member_sees_only_the_public_immich_domain() {
    for (domain, host) in [
        (
            Some("https://photos.example.net"),
            json!("photos.example.net"),
        ),
        (
            Some("http://photos.example.net:8443/immich"),
            json!("photos.example.net:8443"),
        ),
        (Some(""), Value::Null),
        (None, Value::Null),
    ] {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, 2, 2).await;
        let mut config = json!({ "oauthButtonText": "", "trashDays": 30 });
        if let Some(domain) = domain {
            config["externalDomain"] = json!(domain);
        }
        Mock::given(method("GET"))
            .and(path("/api/server/config"))
            .respond_with(ResponseTemplate::new(200).set_body_json(config))
            .mount(&server)
            .await;
        let (_admin, member) = two_owner_apps(&server).await;
        let resp = member
            .oneshot(get("/api/immich/capabilities"))
            .await
            .unwrap();
        if resp.status() != StatusCode::OK {
            panic!("capabilities returned {}", resp.status());
        }
        let body = body_json(resp).await;
        let internal = server.uri().trim_start_matches("http://").to_string();
        if body["external_host"] != host || body.to_string().contains(&internal) {
            panic!("domain {domain:?}: {body}");
        }
    }
}
