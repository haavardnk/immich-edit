use crate::common::*;
use axum::http::StatusCode;
use immich_edit_backend::services::imports::{ImportStaging, ImportStore};
use immich_edit_backend::services::purge::purge_instance;
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn create(app: &axum::Router, files: Value) -> String {
    create_import(app, json!({ "files": files })).await
}

#[tokio::test]
async fn an_import_resumes_where_the_server_stopped() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let id = create(&app, json!([{ "path": "DCIM/IMG_1.CR3", "size": 6 }])).await;
    let file = format!("{id}/files/0");

    let (status, body) = append_chunk(&app, &file, 0, b"abc").await;
    assert_eq!((status, &body["received"]), (StatusCode::OK, &json!(3)));

    let (status, body) = append_chunk(&app, &file, 0, b"abc").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "chunk_offset");
    assert_eq!(body["received"], 3);

    let wrong = hex::encode(Sha1::digest(b"xyz"));
    let (status, body) = send_chunk(&app, &file, 3, b"def", &wrong).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "chunk_mismatch");
    let (status, _) = send_chunk(&app, &file, 3, b"def", "nope").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = append_chunk(&app, &file, 3, b"defg").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = append_chunk(&app, &file, 3, b"def").await;
    assert_eq!((status, &body["received"]), (StatusCode::OK, &json!(6)));
    let (_, body) = send_json(&app, "GET", &format!("/api/imports/{id}"), None).await;
    assert_eq!(body["staged"], 1);
    assert_eq!(body["files"][0]["state"], "staged");
}

#[tokio::test]
async fn finishing_keeps_staged_files_and_drops_the_rest() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let folder = state.config.data_dir.join("imports");
    let app = seed_and_wrap(&server, state).await;
    let files = json!([{ "path": "1.CR3", "size": 3 }, { "path": "2.CR3", "size": 6 }]);
    let id = create(&app, files).await;
    append_chunk(&app, &format!("{id}/files/0"), 0, b"abc").await;
    append_chunk(&app, &format!("{id}/files/1"), 0, b"abc").await;
    let staged = folder.join(test_user_id().to_string()).join(&id);
    assert!(staged.join("1").exists());

    let (status, body) = send_json(&app, "POST", &format!("/api/imports/{id}/finish"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["files"][0]["state"], "staged");
    assert_eq!(body["files"][1]["state"], "skipped");
    assert!(staged.join("0").exists());
    assert!(!staged.join("1").exists());
    let (status, _) = append_chunk(&app, &format!("{id}/files/1"), 0, b"abc").await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _) = send_json(&app, "DELETE", &format!("/api/imports/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!staged.exists());
    let (_, body) = send_json(&app, "GET", "/api/imports", None).await;
    assert_eq!(body, json!([]));
}

#[tokio::test]
async fn full_staging_refuses_chunks_until_there_is_room() {
    let server = MockServer::start().await;
    let mut state = test_state(&server).await;
    let store = ImportStore::new(state.edits.pool());
    state.imports = ImportStaging::new(&state.config.data_dir, 4, store).unwrap();
    let app = seed_and_wrap(&server, state).await;
    let first = create(&app, json!([{ "path": "1.CR3", "size": 6 }])).await;
    let second = create(&app, json!([{ "path": "2.CR3", "size": 3 }])).await;

    let (status, _) = append_chunk(&app, &format!("{first}/files/0"), 0, b"abcdef").await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = append_chunk(&app, &format!("{second}/files/0"), 0, b"abc").await;
    assert_eq!(status, StatusCode::INSUFFICIENT_STORAGE);
    assert_eq!(body["code"], "staging_full");

    send_json(&app, "DELETE", &format!("/api/imports/{first}"), None).await;
    let (status, _) = append_chunk(&app, &format!("{second}/files/0"), 0, b"abc").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_bad_file_list_is_refused() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    for files in [
        json!([]),
        json!([{ "path": "../1.CR3", "size": 1 }]),
        json!([{ "path": "1.CR3", "size": 0 }]),
        json!([{ "path": "1.CR3", "size": i64::MAX }]),
        json!([{ "path": "1.CR3", "size": 1 }, { "path": "1.CR3", "size": 1 }]),
        json!([{ "path": "1.CR3", "size": 1, "modified_at": "yesterday" }]),
    ] {
        let body = json!({ "files": files });
        let (status, _) = send_json(&app, "POST", "/api/imports", Some(body.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
}

#[tokio::test]
async fn an_import_belongs_to_its_user() {
    let server = MockServer::start().await;
    let (owner, member) = two_owner_apps(&server).await;
    let id = create(&owner, json!([{ "path": "1.CR3", "size": 3 }])).await;
    let file = format!("{id}/files/0");

    for (method, path) in [("GET", ""), ("DELETE", ""), ("POST", "/finish")] {
        let uri = format!("/api/imports/{id}{path}");
        let (status, _) = send_json(&member, method, &uri, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
    }
    let (status, _) = append_chunk(&member, &file, 0, b"abc").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, body) = send_json(&member, "GET", "/api/imports", None).await;
    assert_eq!(body, json!([]));

    let (status, _) = append_chunk(&owner, &file, 0, b"abc").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn purging_a_user_names_and_removes_their_unfinished_files() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), true).await;
    let (state, admin, member) = two_owner_state(&server).await;
    let folder = state.config.data_dir.join("imports");
    for app in [&admin, &member] {
        let files = json!([{ "path": "1.CR3", "size": 3 }, { "path": "2.CR3", "size": 3 }]);
        let id = create(app, files).await;
        append_chunk(app, &format!("{id}/files/0"), 0, b"abc").await;
    }
    let (_, instance) = send_json(&admin, "GET", "/api/admin/instance", None).await;
    assert_eq!(instance["unfinished_imports"], 2);
    let (_, body) = send_json(&admin, "GET", "/api/admin/users", None).await;
    for user in body["users"].as_array().unwrap() {
        assert_eq!(user["unfinished_imports"], 1, "{user}");
    }

    let uri = format!("/api/admin/users/{}/data", member_user_id());
    let (status, _) = send_json(&admin, "DELETE", &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    let member_folder = folder.join(member_user_id().to_string());
    assert_eq!(std::fs::read_dir(member_folder).unwrap().count(), 0);
    assert!(folder.join(test_user_id().to_string()).exists());
    let (_, instance) = send_json(&admin, "GET", "/api/admin/instance", None).await;
    assert_eq!(instance["unfinished_imports"], 1);

    rebind_instance(&server, &state).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let id = create(&app, json!([{ "path": "1.CR3", "size": 3 }])).await;
    append_chunk(&app, &format!("{id}/files/0"), 0, b"abc").await;
    purge_instance(&state).await;
    let left: Vec<_> = std::fs::read_dir(folder.join(test_user_id().to_string()))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(left, [id]);
}

#[tokio::test]
async fn a_started_file_always_has_room_to_finish() {
    let server = MockServer::start().await;
    let mut state = test_state(&server).await;
    let store = ImportStore::new(state.edits.pool());
    state.imports = ImportStaging::new(&state.config.data_dir, 4, store).unwrap();
    let app = seed_and_wrap(&server, state).await;
    let files = json!([{ "path": "1.MOV", "size": 3 }, { "path": "2.MOV", "size": 3 }]);
    let id = create(&app, files).await;

    let (status, _) = append_chunk(&app, &format!("{id}/files/0"), 0, b"a").await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = append_chunk(&app, &format!("{id}/files/1"), 0, b"a").await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::INSUFFICIENT_STORAGE, &json!("staging_full"))
    );
    let (status, _) = append_chunk(&app, &format!("{id}/files/0"), 1, b"bc").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn an_import_continues_after_signing_in_again() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let id = create(&app, json!([{ "path": "1.CR3", "size": 6 }])).await;
    let file = format!("{id}/files/0");
    append_chunk(&app, &file, 0, b"abc").await;
    state
        .auth
        .revoke_all_for_user(test_user_id())
        .await
        .unwrap();
    let (status, _) = append_chunk(&app, &file, 3, b"def").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let app = seed_and_wrap(&server, state).await;
    let (status, body) = append_chunk(&app, &file, 3, b"def").await;
    assert_eq!((status, &body["received"]), (StatusCode::OK, &json!(6)));
}

#[tokio::test]
async fn a_chunk_over_16_mib_is_too_large() {
    let server = MockServer::start().await;
    let app = test_app(&server).await;
    let size = 16 * 1024 * 1024 + 1;
    let id = create(&app, json!([{ "path": "1.MOV", "size": size }])).await;
    let (status, _) = append_chunk(&app, &format!("{id}/files/0"), 0, &vec![0; size]).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn the_browser_learns_what_immich_takes_and_how_much_room_is_left() {
    let server = MockServer::start().await;
    let app = seed_and_wrap(&server, test_state(&server).await).await;
    Mock::given(method("GET"))
        .and(path("/api/server/media-types"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("server", "cloudflare")
                .set_body_json(json!({
                    "image": [".cr3", ".JPG"], "video": [".mp4"], "sidecar": [".xmp"]
                })),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/users/me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "quotaSizeInBytes": 100, "quotaUsageInBytes": 88
        })))
        .mount(&server)
        .await;

    let (status, body) = send_json(&app, "GET", "/api/imports/server", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let expected = json!({
        "extensions": ["cr3", "jpg", "mp4", "xmp"], "room": 12, "cloudflare": true
    });
    assert_eq!(body, expected);
}

#[tokio::test]
async fn a_card_opens_when_immich_does_not_tell_the_quota() {
    let server = MockServer::start().await;
    let app = seed_and_wrap(&server, test_state(&server).await).await;
    Mock::given(method("GET"))
        .and(path("/api/server/media-types"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "image": [".jpg"], "video": [], "sidecar": [".xmp"]
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/users/me"))
        .respond_with(ResponseTemplate::new(500))
        .with_priority(1)
        .mount(&server)
        .await;

    let (status, body) = send_json(&app, "GET", "/api/imports/server", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["room"], Value::Null);
}

#[tokio::test]
async fn an_import_is_listed_under_the_name_of_its_card() {
    let server = MockServer::start().await;
    let app = seed_and_wrap(&server, test_state(&server).await).await;
    let files = json!([{ "path": "1.CR3", "size": 3 }]);
    create_import(&app, json!({ "name": "EOS_DIGITAL", "files": files })).await;
    let (_, body) = send_json(&app, "GET", "/api/imports", None).await;
    assert_eq!(body[0]["name"], "EOS_DIGITAL");
}
