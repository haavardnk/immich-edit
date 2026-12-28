use std::path::PathBuf;

use crate::common::*;
use axum::http::StatusCode;
use immich_edit_backend::services::libraries::{Libraries, LibraryStore};
use immich_edit_backend::services::purge::purge_instance;
use immich_edit_backend::state::AppState;
use serde_json::{Value, json};
use uuid::Uuid;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ARCHIVE: Uuid = Uuid::from_u128(0xa1);
const FAMILY: Uuid = Uuid::from_u128(0xb2);

fn library(id: Uuid, owner: Uuid, name: &str, paths: &[&str]) -> Value {
    json!({
        "id": id,
        "ownerId": owner,
        "name": name,
        "assetCount": 0,
        "importPaths": paths,
        "exclusionPatterns": [],
    })
}

async fn mock_libraries(server: &MockServer, libraries: Value) {
    Mock::given(method("GET"))
        .and(path("/api/libraries"))
        .and(header("x-api-key", TEST_API_KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(libraries))
        .mount(server)
        .await;
    for (id, name) in [(test_user_id(), "Admin"), (member_user_id(), "Member")] {
        Mock::given(method("GET"))
            .and(path(format!("/api/users/{id}")))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "id": id, "name": name })),
            )
            .mount(server)
            .await;
    }
}

async fn mock_photos(server: &MockServer, key: &str, id: Uuid, photos: &[(&str, u64)]) {
    let items: Vec<Value> = photos
        .iter()
        .map(|(path, size)| {
            json!({
                "id": Uuid::new_v4(),
                "originalFileName": "a.jpg",
                "originalPath": path,
                "exifInfo": { "fileSizeInByte": size },
            })
        })
        .collect();
    Mock::given(method("POST"))
        .and(path("/api/search/metadata"))
        .and(header("x-api-key", key))
        .and(body_partial_json(json!({ "libraryId": id })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "assets": { "items": items, "total": items.len(), "count": items.len(), "nextPage": null }
        })))
        .mount(server)
        .await;
}

async fn state_with_folders(server: &MockServer) -> (AppState, PathBuf) {
    let mut state = test_state(server).await;
    let root = tempfile::tempdir().unwrap().keep();
    for folder in ["archive", "family"] {
        std::fs::create_dir(root.join(folder)).unwrap();
    }
    std::fs::write(root.join("archive/a.jpg"), b"12345").unwrap();
    std::fs::write(root.join("family/b.jpg"), b"1234567").unwrap();
    state.libraries = Libraries::new(
        LibraryStore::new(state.edits.pool()),
        format!("/mnt={}", root.display()).parse().unwrap(),
        state.config.data_dir.clone(),
    );
    (state, root)
}

async fn check(app: &axum::Router) -> Value {
    let (status, body) = send_json(app, "POST", "/api/libraries/check", None).await;
    assert_eq!(status, StatusCode::OK);
    body
}

fn statuses(body: &Value) -> Vec<(&str, &str)> {
    body["libraries"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|library| {
            let name = library["name"].as_str().unwrap();
            let paths = library["paths"].as_array().unwrap();
            paths
                .iter()
                .map(move |path| (name, path["status"].as_str().unwrap()))
        })
        .collect()
}

#[tokio::test]
async fn an_admin_finds_the_list_and_each_owner_proves_their_folder() {
    let server = MockServer::start().await;
    let (state, _root) = state_with_folders(&server).await;
    mock_libraries(
        &server,
        json!([
            library(
                ARCHIVE,
                test_user_id(),
                "Archive",
                &["/mnt/archive", "/mnt/gone"]
            ),
            library(FAMILY, member_user_id(), "Family", &["/mnt/family"]),
        ]),
    )
    .await;
    mock_photos(&server, TEST_API_KEY, ARCHIVE, &[("/mnt/archive/a.jpg", 5)]).await;
    mock_photos(&server, MEMBER_API_KEY, FAMILY, &[("/mnt/family/b.jpg", 7)]).await;
    let (admin, member) = two_owner_routers(&server, state).await;

    let body = check(&member).await;
    assert_eq!(body, json!({ "listed": false, "libraries": [] }));

    let body = check(&admin).await;
    assert_eq!(body["listed"], true);
    assert_eq!(
        statuses(&body),
        [
            ("Archive", "ready"),
            ("Archive", "not_mounted"),
            ("Family", "owner_needed")
        ]
    );
    assert!(body["libraries"][0]["paths"][0]["free"].as_u64().unwrap() > 0);
    assert_eq!(body["libraries"][1]["owner"], "Member");
    assert_eq!(body["libraries"][1]["mine"], false);

    let body = check(&member).await;
    assert_eq!(statuses(&body), [("Family", "ready")]);
    assert_eq!(body["libraries"][0]["mine"], true);

    let body = check(&admin).await;
    assert_eq!(statuses(&body)[2], ("Family", "ready"));
}

#[tokio::test]
async fn an_empty_library_waits_for_an_admin_once() {
    let server = MockServer::start().await;
    mock_me(&server, test_user_id(), true).await;
    let (state, _root) = state_with_folders(&server).await;
    mock_libraries(
        &server,
        json!([library(
            FAMILY,
            member_user_id(),
            "Family",
            &["/mnt/family"]
        )]),
    )
    .await;
    mock_photos(&server, MEMBER_API_KEY, FAMILY, &[]).await;
    let (admin, member) = two_owner_routers(&server, state.clone()).await;
    check(&admin).await;
    assert_eq!(statuses(&check(&member).await), [("Family", "empty")]);

    let uri = format!("/api/libraries/{FAMILY}/confirm");
    let (status, _) = send_json(&member, "POST", &uri, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = send_json(&admin, "POST", &uri, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let unknown = format!("/api/libraries/{ARCHIVE}/confirm");
    let (status, _) = send_json(&admin, "POST", &unknown, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    check(&admin).await;
    assert_eq!(statuses(&check(&member).await), [("Family", "ready")]);

    purge_instance(&state).await;
    assert!(state.libraries.store().list().await.unwrap().is_empty());
}

#[tokio::test]
async fn moving_a_library_takes_its_confirmation_away() {
    let server = MockServer::start().await;
    let (state, _root) = state_with_folders(&server).await;
    let store = state.libraries.store();
    let read = |paths: &[&str]| {
        serde_json::from_value(library(FAMILY, member_user_id(), "Family", paths)).unwrap()
    };
    let names = Default::default();
    store
        .replace(&[read(&["/mnt/family"])], &names)
        .await
        .unwrap();
    assert!(store.confirm(FAMILY).await.unwrap());
    store
        .replace(&[read(&["/mnt/family"])], &names)
        .await
        .unwrap();
    assert!(store.list().await.unwrap()[0].confirmed);
    store
        .replace(&[read(&["/mnt/archive"])], &names)
        .await
        .unwrap();
    assert!(!store.list().await.unwrap()[0].confirmed);
    store.replace(&[], &names).await.unwrap();
    assert!(store.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn the_stored_list_stays_when_immich_refuses() {
    let server = MockServer::start().await;
    let (state, _root) = state_with_folders(&server).await;
    let known = library(ARCHIVE, test_user_id(), "Archive", &["/mnt/archive"]);
    state
        .libraries
        .store()
        .replace(
            &[serde_json::from_value(known).unwrap()],
            &Default::default(),
        )
        .await
        .unwrap();
    let app = seed_and_wrap(&server, state).await;

    let body = check(&app).await;
    assert_eq!(body["listed"], false);
    assert_eq!(statuses(&body), [("Archive", "owner_needed")]);
}
