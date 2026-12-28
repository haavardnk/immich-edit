use super::*;
use crate::services::edits_store::EditsStore;
use crate::services::imports::ImportOptions;
use crate::services::imports::NewImportFile;

const OWNER: Uuid = Uuid::from_u128(7);

fn chunk(offset: u64, bytes: &'static [u8]) -> Chunk {
    Chunk {
        offset,
        sha1: Sha1::digest(bytes).into(),
        bytes: Bytes::from_static(bytes),
    }
}

async fn setup(dir: &Path) -> (ImportStaging, ImportStore, Uuid) {
    let edits = EditsStore::migrated_memory().await.unwrap();
    let store = ImportStore::new(edits.pool());
    let staging = ImportStaging::new(dir, 1 << 30, store.clone()).unwrap();
    let file = NewImportFile {
        shot: 1,
        restore: false,
        path: "IMG_1.CR3".into(),
        size: 6,
        modified_at: None,
        captured_at: None,
    };
    let import = store
        .create(OWNER, "CARD", &[file], &ImportOptions::default())
        .await
        .unwrap();
    (staging, store, import)
}

#[tokio::test]
async fn a_restarted_server_hashes_the_whole_file() {
    let dir = tempfile::tempdir().unwrap();
    let (staging, store, import) = setup(dir.path()).await;
    staging
        .append(OWNER, import, 0, chunk(0, b"abc"))
        .await
        .unwrap();
    let path = staging.import_dir(OWNER, import).unwrap().join("0");
    let mut unacknowledged = OpenOptions::new().append(true).open(&path).unwrap();
    unacknowledged.write_all(b"torn write").unwrap();

    let restarted = ImportStaging::new(dir.path(), 1 << 30, store.clone()).unwrap();
    let received = restarted.append(OWNER, import, 0, chunk(3, b"def")).await;

    assert_eq!(received.unwrap(), 6);
    assert_eq!(std::fs::read(&path).unwrap(), b"abcdef");
    let slot = store.file(OWNER, import, 0).await.unwrap().unwrap();
    assert_eq!(slot.file.state, FileState::Staged);
    assert_eq!(slot.file.sha1, Some(hex::encode(Sha1::digest(b"abcdef"))));
}

#[tokio::test]
async fn a_lost_partial_file_starts_over() {
    let dir = tempfile::tempdir().unwrap();
    let (staging, _, import) = setup(dir.path()).await;
    staging
        .append(OWNER, import, 0, chunk(0, b"abc"))
        .await
        .unwrap();
    std::fs::remove_file(staging.import_dir(OWNER, import).unwrap().join("0")).unwrap();

    let lost = staging.append(OWNER, import, 0, chunk(3, b"def")).await;
    assert!(matches!(lost, Err(StagingError::Offset(0))), "{lost:?}");
    let whole = staging.append(OWNER, import, 0, chunk(0, b"abcdef")).await;
    assert_eq!(whole.unwrap(), 6);
}

#[tokio::test]
async fn a_chunk_is_recorded_after_its_request_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (staging, store, import) = setup(dir.path()).await;
    let held = staging.lock_file(import, 0).await;
    let request = staging.append(OWNER, import, 0, chunk(0, b"abc"));
    let cut = tokio::time::timeout(std::time::Duration::from_millis(20), request).await;
    assert!(cut.is_err());
    drop(held);

    let mut received = 0;
    for _ in 0..200 {
        received = store
            .file(OWNER, import, 0)
            .await
            .unwrap()
            .unwrap()
            .file
            .received;
        if received == 3 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(received, 3);
}
