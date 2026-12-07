use crate::common::*;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;
use wiremock::MockServer;

fn list_request() -> Request<Body> {
    Request::builder()
        .uri("/api/export-presets")
        .body(Body::empty())
        .unwrap()
}

#[tokio::test]
async fn an_export_preset_survives_create_list_update_and_delete() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;

    let form = serde_json::json!({ "format": "jpeg", "quality": 85, "albumIds": ["a1"] });
    let resp = app
        .clone()
        .oneshot(json_request(
            "POST",
            "/api/export-presets",
            serde_json::json!({ "name": "  Web JPEG  ", "form": form }),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let created = body_json(resp).await;
    assert_eq!(created["name"], "Web JPEG");
    assert_eq!(created["form"], form);
    let id = created["id"].as_str().unwrap().to_string();

    let resp = app
        .clone()
        .oneshot(json_request(
            "PUT",
            &format!("/api/export-presets/{id}"),
            serde_json::json!({ "name": "Print TIFF", "form": { "format": "tiff" } }),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let listed = body_json(app.clone().oneshot(list_request()).await.unwrap()).await;
    assert_eq!(listed.as_array().map(Vec::len), Some(1));
    assert_eq!(listed[0]["name"], "Print TIFF");
    assert_eq!(listed[0]["form"], serde_json::json!({ "format": "tiff" }));

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/export-presets/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    let listed = body_json(app.oneshot(list_request()).await.unwrap()).await;
    assert_eq!(listed.as_array().map(Vec::len), Some(0));
}

#[tokio::test]
async fn an_export_preset_keeps_its_destination() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let create = |body: serde_json::Value| {
        let app = app.clone();
        async move {
            let resp = app
                .oneshot(json_request("POST", "/api/export-presets", body))
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            body_json(resp).await
        }
    };

    let download = create(serde_json::json!({ "name": "Web", "form": {} })).await;
    let immich = create(serde_json::json!({
        "name": "Album",
        "form": {},
        "destination": "immich"
    }))
    .await;
    assert_eq!(download["destination"], "download");
    assert_eq!(immich["destination"], "immich");

    let id = immich["id"].as_str().unwrap();
    let resp = app
        .clone()
        .oneshot(json_request(
            "PUT",
            &format!("/api/export-presets/{id}"),
            serde_json::json!({ "name": "Album 2", "form": { "format": "png" } }),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["destination"], "immich");

    let resp = app
        .clone()
        .oneshot(json_request(
            "PUT",
            &format!("/api/export-presets/{id}"),
            serde_json::json!({ "name": "Album 2", "form": {}, "destination": "download" }),
        ))
        .await
        .unwrap();
    assert_eq!(body_json(resp).await["destination"], "download");

    let listed = body_json(app.clone().oneshot(list_request()).await.unwrap()).await;
    let destinations: Vec<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|preset| preset["destination"].as_str())
        .collect();
    assert_eq!(destinations, ["download", "download"]);

    let resp = app
        .oneshot(json_request(
            "POST",
            "/api/export-presets",
            serde_json::json!({ "name": "Bad", "form": {}, "destination": "dropbox" }),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn export_preset_bodies_are_validated() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    for body in [
        serde_json::json!({ "name": "  ", "form": {} }),
        serde_json::json!({ "name": "x".repeat(81), "form": {} }),
        serde_json::json!({ "name": "List", "form": [1, 2] }),
        serde_json::json!({ "name": "Huge", "form": { "blob": "x".repeat(17 * 1024) } }),
    ] {
        let resp = app
            .clone()
            .oneshot(json_request("POST", "/api/export-presets", body.clone()))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "{body}");
    }
    let resp = app
        .oneshot(json_request(
            "POST",
            "/api/export-presets",
            serde_json::json!({ "name": "é".repeat(80), "form": {} }),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn export_preset_names_are_unique_ignoring_case() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let send = |method: &'static str, uri: String, name: &'static str| {
        let app = app.clone();
        async move {
            app.oneshot(json_request(
                method,
                &uri,
                serde_json::json!({ "name": name, "form": {} }),
            ))
            .await
            .unwrap()
        }
    };

    let web = body_json(send("POST", "/api/export-presets".into(), "Web").await).await;
    let print = body_json(send("POST", "/api/export-presets".into(), "Print").await).await;
    let print_uri = format!("/api/export-presets/{}", print["id"].as_str().unwrap());

    let resp = send("POST", "/api/export-presets".into(), "  web ").await;
    assert_eq!(resp.status(), StatusCode::CONFLICT);
    assert_eq!(
        body_json(resp).await["message"],
        "You already have a preset called web"
    );

    let resp = send("PUT", print_uri.clone(), "WEB").await;
    assert_eq!(resp.status(), StatusCode::CONFLICT);

    let resp = send("PUT", print_uri.clone(), "PRINT").await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["name"], "PRINT");

    let resp = send(
        "PUT",
        "/api/export-presets/00000000-0000-0000-0000-000000000001".into(),
        "Web",
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    let listed = body_json(app.oneshot(list_request()).await.unwrap()).await;
    let names: Vec<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|preset| preset["name"].as_str())
        .collect();
    assert_eq!(names, ["PRINT", "Web"]);
    assert_eq!(web["name"], "Web");
}

#[tokio::test]
async fn an_export_preset_keeps_replace_original() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let send = |method: &'static str, uri: String, body: serde_json::Value| {
        let app = app.clone();
        async move {
            let resp = app.oneshot(json_request(method, &uri, body)).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            body_json(resp).await
        }
    };

    let plain = send(
        "POST",
        "/api/export-presets".into(),
        serde_json::json!({ "name": "Plain", "form": {} }),
    )
    .await;
    assert_eq!(plain["replace_original"], false);

    let replace = send(
        "POST",
        "/api/export-presets".into(),
        serde_json::json!({
            "name": "Replace",
            "form": {},
            "destination": "immich",
            "replace_original": true
        }),
    )
    .await;
    assert_eq!(replace["replace_original"], true);

    let uri = format!("/api/export-presets/{}", replace["id"].as_str().unwrap());
    let renamed = send(
        "PUT",
        uri.clone(),
        serde_json::json!({ "name": "Replace all", "form": {} }),
    )
    .await;
    assert_eq!(renamed["replace_original"], true);

    let cleared = send(
        "PUT",
        uri,
        serde_json::json!({ "name": "Replace all", "form": {}, "replace_original": false }),
    )
    .await;
    assert_eq!(cleared["replace_original"], false);
}

#[tokio::test]
async fn a_download_preset_never_replaces_the_original() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let send = |method: &'static str, uri: String, body: serde_json::Value| {
        let app = app.clone();
        async move {
            let resp = app.oneshot(json_request(method, &uri, body)).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            body_json(resp).await
        }
    };

    let download = send(
        "POST",
        "/api/export-presets".into(),
        serde_json::json!({ "name": "Files", "form": {}, "replace_original": true }),
    )
    .await;
    assert_eq!(download["destination"], "download");
    assert_eq!(download["replace_original"], false);

    let swap = send(
        "POST",
        "/api/export-presets".into(),
        serde_json::json!({
            "name": "Swap",
            "form": {},
            "destination": "immich",
            "replace_original": true
        }),
    )
    .await;
    let uri = format!("/api/export-presets/{}", swap["id"].as_str().unwrap());
    let moved = send(
        "PUT",
        uri.clone(),
        serde_json::json!({ "name": "Swap", "form": {}, "destination": "download" }),
    )
    .await;
    assert_eq!(moved["replace_original"], false);

    let ticked = send(
        "PUT",
        uri,
        serde_json::json!({ "name": "Swap", "form": {}, "replace_original": true }),
    )
    .await;
    assert_eq!(ticked["destination"], "download");
    assert_eq!(ticked["replace_original"], false);
}

#[tokio::test]
async fn one_export_preset_is_the_default() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let create = |name: &'static str| {
        let app = app.clone();
        async move {
            let resp = app
                .oneshot(json_request(
                    "POST",
                    "/api/export-presets",
                    serde_json::json!({ "name": name, "form": {} }),
                ))
                .await
                .unwrap();
            body_json(resp).await["id"].as_str().unwrap().to_string()
        }
    };
    let set = |id: serde_json::Value| {
        let app = app.clone();
        async move {
            app.oneshot(json_request(
                "PUT",
                "/api/export-presets/default",
                serde_json::json!({ "id": id }),
            ))
            .await
            .unwrap()
            .status()
        }
    };
    let defaults = || {
        let app = app.clone();
        async move {
            let listed = body_json(app.oneshot(list_request()).await.unwrap()).await;
            listed
                .as_array()
                .unwrap()
                .iter()
                .filter(|preset| preset["is_default"] == true)
                .filter_map(|preset| preset["name"].as_str().map(str::to_string))
                .collect::<Vec<_>>()
        }
    };

    let web = create("Web").await;
    let print = create("Print").await;
    assert!(defaults().await.is_empty());

    assert_eq!(set(web.clone().into()).await, StatusCode::NO_CONTENT);
    assert_eq!(defaults().await, ["Web"]);
    assert_eq!(set(print.clone().into()).await, StatusCode::NO_CONTENT);
    assert_eq!(defaults().await, ["Print"]);

    let unknown = "00000000-0000-0000-0000-000000000001";
    assert_eq!(set(unknown.into()).await, StatusCode::NOT_FOUND);
    assert_eq!(defaults().await, ["Print"]);

    let resp = app
        .clone()
        .oneshot(json_request(
            "PUT",
            &format!("/api/export-presets/{print}"),
            serde_json::json!({ "name": "Print A3", "form": {} }),
        ))
        .await
        .unwrap();
    assert_eq!(body_json(resp).await["is_default"], true);

    assert_eq!(set(serde_json::Value::Null).await, StatusCode::NO_CONTENT);
    assert!(defaults().await.is_empty());

    assert_eq!(set(web.clone().into()).await, StatusCode::NO_CONTENT);
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/export-presets/{web}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    assert!(defaults().await.is_empty());
}
