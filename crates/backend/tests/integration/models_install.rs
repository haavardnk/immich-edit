use std::path::PathBuf;
use std::time::Duration;

use axum::http::StatusCode;
use immich_edit_backend::services::model_store::ModelStore;
use immich_edit_backend::state::AppState;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tower::ServiceExt;
use wiremock::MockServer;

use crate::common::{
    empty_request, install_catalog_files, json_request, router, seed_session, test_state,
    with_staged_downloads, wrap_auth,
};

const SAM2: &str = "/api/admin/models/sam2_tiny";

async fn admin_app(server: &MockServer, state: AppState) -> axum::Router {
    let token = seed_session(server, &state).await;
    wrap_auth(router(state), token)
}

async fn installed(state: &AppState, id: &str) -> bool {
    for _ in 0..500 {
        if state.models.find_by_catalog(id).await.unwrap().is_some() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}

fn blobs(state: &AppState, meta_hashes: &[String]) -> Vec<PathBuf> {
    meta_hashes
        .iter()
        .map(|h| state.models.blob_path(h))
        .collect()
}

#[tokio::test]
async fn a_queued_install_stores_and_removes_every_file() {
    let server = MockServer::start().await;
    let state = with_staged_downloads(test_state(&server).await, &[b"encoder", b"decoder"]);
    let app = admin_app(&server, state.clone()).await;

    let resp = app
        .clone()
        .oneshot(empty_request("POST", SAM2))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::ACCEPTED);
    assert!(installed(&state, "sam2_tiny").await);

    let meta = state
        .models
        .find_by_catalog("sam2_tiny")
        .await
        .unwrap()
        .unwrap();
    let paths = state.models.resolve_paths("sam2_tiny").await.unwrap();
    assert_eq!(std::fs::read(&paths.model).unwrap(), b"encoder");
    assert_eq!(std::fs::read(&paths.extra[0]).unwrap(), b"decoder");

    let files: Vec<String> = std::iter::once(meta.content_hash.clone())
        .chain(meta.extra_hashes.clone())
        .collect();
    let removed = app.oneshot(empty_request("DELETE", SAM2)).await.unwrap();
    assert_eq!(removed.status(), StatusCode::NO_CONTENT);
    for blob in blobs(&state, &files) {
        assert!(!blob.exists(), "{}", blob.display());
    }
}

#[tokio::test]
async fn other_models_install_with_or_without_a_body_and_no_licence_record() {
    for body in [None, Some(serde_json::json!({ "accept_licence": true }))] {
        let server = MockServer::start().await;
        let state = with_staged_downloads(test_state(&server).await, &[b"ormbg"]);
        let app = admin_app(&server, state.clone()).await;
        let uri = "/api/admin/models/ormbg";
        let request = match &body {
            Some(body) => json_request("POST", uri, body.clone()),
            None => empty_request("POST", uri),
        };
        let resp = app.oneshot(request).await.unwrap();
        assert_eq!(resp.status(), StatusCode::ACCEPTED, "{body:?}");
        assert!(installed(&state, "ormbg").await);
        let meta = state
            .models
            .find_by_catalog("ormbg")
            .await
            .unwrap()
            .unwrap();
        assert!(meta.licence.is_none());
        assert!(meta.extra_hashes.is_empty());
    }
}

#[tokio::test]
async fn a_retired_multi_file_install_is_pruned_with_every_file() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    install_catalog_files(&state, "sam2_tiny", &[b"encoder", b"decoder"]).await;
    let meta = state
        .models
        .find_by_catalog("sam2_tiny")
        .await
        .unwrap()
        .unwrap();
    let files: Vec<String> = std::iter::once(meta.content_hash.clone())
        .chain(meta.extra_hashes.clone())
        .collect();
    assert!(blobs(&state, &files).iter().all(|b| b.exists()));

    sqlx::query("UPDATE models SET catalog_id = 'sam2_retired' WHERE id = ?")
        .bind(&meta.id)
        .execute(&state.edits.pool())
        .await
        .unwrap();
    assert_eq!(
        state.models.prune_retired().await.unwrap(),
        ["sam2_retired"]
    );
    assert!(blobs(&state, &files).iter().all(|b| !b.exists()));
}

#[tokio::test]
async fn an_installed_click_model_keeps_its_decoder_through_the_migration() {
    let dir = tempfile::tempdir().unwrap();
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(SqliteConnectOptions::new().in_memory(true))
        .await
        .unwrap();
    let migrator = sqlx::migrate!("./migrations");
    migrator.run_to(36, &pool).await.unwrap();

    let entry = ml::catalog::find("sam2_tiny").unwrap();
    let decoder = entry.extra[0].sha256;
    sqlx::query(
        "INSERT INTO models (id, catalog_id, name, kind, content_hash, aux_hash, size, license, source_url, deleted, created_at) \
         VALUES ('m1', 'sam2_tiny', 'SAM 2 Tiny', 'click', ?, ?, 10, 'Apache-2.0', ?, 0, '2026-01-01T00:00:00Z')",
    )
    .bind(entry.sha256)
    .bind(decoder)
    .bind(entry.url)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO models (id, catalog_id, name, kind, content_hash, size, license, source_url, deleted, created_at) \
         VALUES ('m2', 'ormbg', 'Open Remove Background', 'subject', 'ormbg-hash', 10, 'Apache-2.0', NULL, 0, '2026-01-01T00:00:00Z')",
    )
    .execute(&pool)
    .await
    .unwrap();

    migrator.run(&pool).await.unwrap();

    let store = ModelStore::new(pool.clone(), dir.path()).unwrap();
    std::fs::write(store.blob_path(entry.sha256), b"encoder").unwrap();
    std::fs::write(store.blob_path(decoder), b"decoder").unwrap();
    let paths = store.resolve_paths("sam2_tiny").await.unwrap();
    assert_eq!(paths.model, store.blob_path(entry.sha256));
    assert_eq!(paths.extra, [store.blob_path(decoder)]);

    let ormbg = store.find_by_catalog("ormbg").await.unwrap().unwrap();
    assert!(ormbg.extra_hashes.is_empty());
    assert!(ormbg.licence.is_none());

    let columns: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info('models')")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(!columns.contains(&"aux_hash".to_string()), "{columns:?}");
}

async fn model_columns(pool: &sqlx::SqlitePool) -> Vec<String> {
    sqlx::query_scalar("SELECT name FROM pragma_table_info('models')")
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn memory_pool() -> sqlx::SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(SqliteConnectOptions::new().in_memory(true))
        .await
        .unwrap()
}

#[tokio::test]
async fn model_files_and_licence_columns_land_in_separate_migrations() {
    let migrator = sqlx::migrate!("./migrations");
    let existing = memory_pool().await;
    migrator.run_to(36, &existing).await.unwrap();
    sqlx::query(
        "INSERT INTO models (id, catalog_id, name, kind, content_hash, aux_hash, size, license, deleted, created_at) \
         VALUES ('m1', 'mobilesam', 'MobileSAM', 'click', 'enc', 'dec', 10, 'Apache-2.0', 0, '2026-01-01T00:00:00Z')",
    )
    .execute(&existing)
    .await
    .unwrap();

    migrator.run_to(40, &existing).await.unwrap();
    let columns = model_columns(&existing).await;
    assert!(!columns.contains(&"aux_hash".to_string()), "{columns:?}");
    assert!(
        !columns.contains(&"licence_accepted_by".to_string()),
        "{columns:?}"
    );
    let files: Vec<(String, i64, String)> =
        sqlx::query_as("SELECT model_id, position, content_hash FROM model_files")
            .fetch_all(&existing)
            .await
            .unwrap();
    assert_eq!(files, [("m1".to_string(), 1, "dec".to_string())]);

    migrator.run(&existing).await.unwrap();
    let fresh = memory_pool().await;
    migrator.run(&fresh).await.unwrap();
    for pool in [&existing, &fresh] {
        let columns = model_columns(pool).await;
        assert!(
            columns.contains(&"licence_accepted_by".to_string()),
            "{columns:?}"
        );
        assert!(
            columns.contains(&"licence_accepted_at".to_string()),
            "{columns:?}"
        );
        assert!(!columns.contains(&"aux_hash".to_string()), "{columns:?}");
    }
    let fresh_files: i64 = sqlx::query_scalar("SELECT count(*) FROM model_files")
        .fetch_one(&fresh)
        .await
        .unwrap();
    assert_eq!(fresh_files, 0);
}
