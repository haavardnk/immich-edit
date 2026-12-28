use bytes::Bytes;
use sha1::{Digest, Sha1};
use uuid::Uuid;

use super::*;
use crate::services::edits_store::EditsStore;
use crate::services::imports::ImportOptions;
use crate::services::imports::{Chunk, ImportStore, NewImportFile};

const OWNER: Uuid = Uuid::from_u128(7);

async fn import(staging: &ImportStaging, sent: &'static [u8]) -> Uuid {
    let file = NewImportFile {
        shot: 1,
        restore: false,
        path: "IMG_1.CR3".into(),
        size: 6,
        modified_at: None,
        captured_at: None,
    };
    let id = staging
        .store()
        .create(OWNER, "CARD", &[file], &ImportOptions::default())
        .await
        .unwrap();
    let chunk = Chunk {
        offset: 0,
        sha1: Sha1::digest(sent).into(),
        bytes: Bytes::from_static(sent),
    };
    staging.append(OWNER, id, 0, chunk).await.unwrap();
    id
}

#[tokio::test]
async fn only_idle_partial_files_are_swept() {
    let dir = tempfile::tempdir().unwrap();
    let edits = EditsStore::migrated_memory().await.unwrap();
    let store = ImportStore::new(edits.pool());
    let staging = ImportStaging::new(dir.path(), 1 << 30, store.clone()).unwrap();
    let partial = import(&staging, b"abc").await;
    let complete = import(&staging, b"abcdef").await;
    let paths = [partial, complete].map(|id| staging.import_dir(OWNER, id).unwrap().join("0"));

    let early = staging
        .sweep(Utc::now() + Duration::days(13))
        .await
        .unwrap();
    assert_eq!(early, SweepReport::default());
    assert!(paths.iter().all(|path| path.exists()));

    let late = staging
        .sweep(Utc::now() + Duration::days(15))
        .await
        .unwrap();
    assert_eq!((late.partials, late.imports), (1, 1));
    assert!(!paths[0].exists());
    assert!(paths[1].exists());
    assert!(store.get(OWNER, partial).await.unwrap().is_none());
    assert!(store.get(OWNER, complete).await.unwrap().is_some());
}

#[tokio::test]
async fn files_the_database_does_not_know_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let edits = EditsStore::migrated_memory().await.unwrap();
    let staging = ImportStaging::new(dir.path(), 1 << 30, ImportStore::new(edits.pool())).unwrap();
    let id = import(&staging, b"abcdef").await;
    let path = staging.import_dir(OWNER, id).unwrap().join("0");
    let empty = path
        .parent()
        .unwrap()
        .with_file_name(Uuid::from_u128(2).to_string());
    std::fs::create_dir(&empty).unwrap();
    staging.store().delete_unsent(OWNER, id).await.unwrap();

    staging
        .sweep(Utc::now() + Duration::days(15))
        .await
        .unwrap();
    assert!(path.exists());
    assert!(!empty.exists());
}
