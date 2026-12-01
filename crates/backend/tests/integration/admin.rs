use crate::common::*;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;
use uuid::Uuid;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn access_request(id: Uuid, enabled: bool) -> Request<Body> {
    Request::builder()
        .method("PUT")
        .uri(format!("/api/admin/users/{id}/access"))
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::json!({ "enabled": enabled }).to_string(),
        ))
        .unwrap()
}

#[tokio::test]
async fn an_admin_cannot_disable_their_own_account() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), true).await;
    let app = test_app(&server).await;

    let res = app
        .oneshot(access_request(test_user_id(), false))
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        body_json(res).await["message"],
        "cannot disable your own account"
    );
}

#[tokio::test]
async fn access_changes_for_an_unknown_user_are_not_found() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), true).await;
    let app = test_app(&server).await;

    let res = app
        .oneshot(access_request(Uuid::new_v4(), false))
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn disabling_a_member_revokes_their_sessions() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), true).await;
    let state = test_state(&server).await;
    let admin_token = seed_session(&server, &state).await;
    seed_member_session(&server, &state).await;
    let app = wrap_auth(router(state.clone()), admin_token);

    let res = app
        .oneshot(access_request(member_user_id(), false))
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    assert!(
        state
            .auth
            .list_sessions(member_user_id())
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        !state
            .auth
            .get_user(member_user_id())
            .await
            .unwrap()
            .unwrap()
            .access_enabled
    );
}

#[tokio::test]
async fn a_stale_admin_session_is_rejected() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), false).await;
    let app = test_app(&server).await;

    let res = app
        .oneshot(access_request(member_user_id(), false))
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn purging_an_unknown_user_is_not_found() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), true).await;
    let app = test_app(&server).await;

    let res = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/admin/users/{}/data", Uuid::new_v4()))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn purging_a_user_removes_their_saved_views_and_places() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), true).await;
    let (state, admin, member) = two_owner_state(&server).await;
    for app in [&admin, &member] {
        let res = app
            .clone()
            .oneshot(json_request(
                "POST",
                "/api/saved-views",
                serde_json::json!({ "name": "Picks", "url": "/photos?rating=5" }),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let res = app
            .clone()
            .oneshot(json_request(
                "POST",
                "/api/places",
                serde_json::json!({ "name": "Home", "lat": 60.39, "lon": 5.32, "radius_m": 100 }),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }
    let res = member
        .oneshot(json_request(
            "POST",
            "/api/export-presets",
            serde_json::json!({ "name": "Web JPEG", "form": { "format": "jpeg" } }),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let res = admin
        .oneshot(empty_request(
            "DELETE",
            &format!("/api/admin/users/{}/data", member_user_id()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let edits = &state.edits;
    assert!(
        edits
            .list_saved_views(member_user_id())
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        edits.list_saved_views(test_user_id()).await.unwrap().len(),
        1
    );
    assert!(
        edits
            .list_saved_places(member_user_id())
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        edits.list_saved_places(test_user_id()).await.unwrap().len(),
        1
    );
    assert_eq!(
        edits
            .list_export_presets(member_user_id())
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn a_rebind_needs_a_matching_confirmation_hostname() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), true).await;
    let app = test_app(&server).await;

    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/instance/rebind")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "immich_url": "http://192.168.1.10:2283",
                        "confirm_hostname": "192.168.1.11",
                        "api_key": "other-key",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        body_json(res).await["message"],
        "confirmation hostname does not match"
    );
}

fn rebind_request(confirm_hostname: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/api/admin/instance/rebind")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::json!({
                "immich_url": "http://192.168.1.10:2283",
                "confirm_hostname": confirm_hostname,
                "api_key": "other-key",
            })
            .to_string(),
        ))
        .unwrap()
}

#[tokio::test]
async fn a_rebind_goes_ahead_while_the_current_immich_is_unreachable() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/users/me"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;
    let app = test_app(&server).await;

    let res = app.oneshot(rebind_request("192.168.1.11")).await.unwrap();

    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        body_json(res).await["message"],
        "confirmation hostname does not match"
    );
}

#[tokio::test]
async fn a_rebind_still_needs_admin_rights_on_a_reachable_immich() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), false).await;
    let app = test_app(&server).await;

    let res = app.oneshot(rebind_request("192.168.1.10")).await.unwrap();

    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_json(res).await["code"], "admin_required");
}

#[tokio::test]
async fn a_rebind_keeps_the_admins_account_settings() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let app = wrap_auth(router(state.clone()), token);
    let mut saved = Vec::new();
    for (method, uri, body) in [
        (
            "POST",
            "/api/export-presets",
            serde_json::json!({ "name": "Web JPEG", "form": { "format": "jpeg" } }),
        ),
        (
            "PUT",
            "/api/appearance",
            serde_json::json!({
                "mode": "light",
                "light_theme": "paper",
                "dark_theme": "midnight",
                "accents": { "blue": "sky" }
            }),
        ),
        (
            "PATCH",
            "/api/preferences",
            serde_json::json!({ "mask_overlay_color": "#112233", "shortcuts": { "help": ["F1"] } }),
        ),
    ] {
        let res = app
            .clone()
            .oneshot(json_request(method, uri, body))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{method} {uri}");
        saved.push(body_json(res).await);
    }

    rebind_instance(&server, &state).await;

    let owner = test_user_id();
    let presets = state.edits.list_export_presets(owner).await.unwrap();
    assert_eq!(
        serde_json::to_value(&presets).unwrap(),
        serde_json::json!([saved[0]])
    );
    let appearance = state.edits.get_appearance(owner).await.unwrap();
    assert_eq!(serde_json::to_value(appearance).unwrap(), saved[1]);
    let preferences = state.edits.get_preferences(owner).await.unwrap();
    assert_eq!(serde_json::to_value(preferences).unwrap(), saved[2]);
}

#[tokio::test]
async fn render_defaults_opt_out_persists_and_reaches_lens_profiles() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), true).await;
    let asset = Uuid::new_v4();
    Mock::given(method("GET"))
        .and(path(format!("/api/assets/{asset}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": asset,
            "exifInfo": { "make": "SONY", "model": "ILCE-7M3", "lensModel": "FE 35mm F1.8" },
        })))
        .mount(&server)
        .await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let app = wrap_auth(router(state.clone()), token);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/admin/render-defaults")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"lens_auto":false}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(!state.instance.get().await.unwrap().lens_auto);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/render-defaults")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(body_json(res).await["lens_auto"], false);

    let res = app
        .oneshot(
            Request::builder()
                .uri(format!("/api/assets/{asset}/lens-profile"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let profile = body_json(res).await;
    assert_eq!(profile["auto"], false);
    assert_eq!(profile["matched"], true);
}

#[tokio::test]
async fn a_rebind_to_a_blocked_url_is_rejected() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), true).await;
    let app = test_app(&server).await;

    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/instance/rebind")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "immich_url": "http://169.254.169.254",
                        "confirm_hostname": "169.254.169.254",
                        "api_key": "other-key",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn admin_users_lists_current_admin() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let resp = app.oneshot(get("/api/admin/users")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let json = body_json(resp).await;
    assert_eq!(json["users"].as_array().unwrap().len(), 1);
    assert_eq!(json["users"][0]["is_admin"], true);
}

#[tokio::test]
async fn admin_instance_reports_epoch() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let resp = app.oneshot(get("/api/admin/instance")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let json = body_json(resp).await;
    assert!(json["server_epoch"].is_number());
}

#[tokio::test]
async fn shared_profile_writes_require_admin() {
    let cases = [
        ("POST", "/api/luts?name=x"),
        ("DELETE", "/api/luts/some-id"),
        ("POST", "/api/dcp?name=x"),
        ("DELETE", "/api/dcp/some-id"),
        ("POST", "/api/watermarks?name=x"),
        ("DELETE", "/api/watermarks/some-id"),
    ];
    for (method, uri) in cases {
        let server = MockServer::start().await;
        let app = member_app(&server).await;
        let resp = app
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .body(Body::from("payload"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{method} {uri}");
        let json = body_json(resp).await;
        assert_eq!(json["code"], "admin_required", "{method} {uri}");
    }
}

#[tokio::test]
async fn shared_profile_reads_allow_members() {
    for uri in ["/api/luts", "/api/dcp", "/api/watermarks"] {
        let server = MockServer::start().await;
        let app = member_app(&server).await;
        let resp = app.oneshot(get(uri)).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "{uri}");
    }
}
