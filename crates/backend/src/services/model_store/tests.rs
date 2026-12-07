use super::*;
use crate::services::edits_store::EditsStore;
use crate::services::model_download::Downloaded;
use ml::{CatalogFile, catalog};

async fn store() -> (ModelStore, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let edits = EditsStore::migrated_memory().await.unwrap();
    let store = ModelStore::new(edits.pool(), dir.path()).unwrap();
    (store, dir)
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn entry_for(id: &str, model: &[u8], extra: &[&[u8]]) -> CatalogEntry {
    let mut e = catalog::find(id).unwrap().clone();
    e.sha256 = leak(blob_store::content_hash(model));
    let files: Vec<CatalogFile> = extra
        .iter()
        .map(|bytes| CatalogFile {
            url: "https://example.invalid/extra",
            sha256: leak(blob_store::content_hash(bytes)),
            size_bytes: bytes.len() as u64,
        })
        .collect();
    e.extra = Box::leak(files.into_boxed_slice());
    e
}

async fn downloaded(store: &ModelStore, bytes: &[u8]) -> Downloaded {
    let path = store.dir().join(format!(".tmp-{}", Uuid::new_v4()));
    fs::write(&path, bytes).await.unwrap();
    Downloaded {
        path,
        hash: blob_store::content_hash(bytes),
        len: bytes.len() as u64,
    }
}

async fn fetched(store: &ModelStore, model: &[u8], extra: &[&[u8]]) -> FetchedFiles {
    let mut files = Vec::new();
    for bytes in extra {
        files.push(downloaded(store, bytes).await);
    }
    FetchedFiles {
        model: downloaded(store, model).await,
        extra: files,
    }
}

async fn install(store: &ModelStore, entry: &CatalogEntry, model: &[u8]) -> ModelMeta {
    let files = fetched(store, model, &[]).await;
    store.install_downloaded(entry, files, None).await.unwrap()
}

#[tokio::test]
async fn sweeps_partial_downloads_on_open() {
    let dir = tempfile::tempdir().unwrap();
    let models = dir.path().join("models");
    std::fs::create_dir_all(&models).unwrap();
    let partial = models.join(format!(".tmp-{}", Uuid::new_v4()));
    let blob = models.join("deadbeef.onnx");
    std::fs::write(&partial, b"half a model").unwrap();
    std::fs::write(&blob, b"a real blob").unwrap();

    let edits = EditsStore::migrated_memory().await.unwrap();
    ModelStore::new(edits.pool(), dir.path()).unwrap();

    assert!(!partial.exists(), "partial download survived the sweep");
    assert!(blob.exists(), "sweep removed an installed blob");
}

#[tokio::test]
async fn removing_one_install_keeps_a_file_another_install_uses() {
    let (store, _dir) = store().await;
    let shared = b"shared weights";
    install(&store, &entry_for("ormbg", shared, &[]), shared).await;
    let e = entry_for("sam2_tiny", b"encoder", &[shared]);
    let files = fetched(&store, b"encoder", &[shared]).await;
    store.install_downloaded(&e, files, None).await.unwrap();
    let shared_blob = store.blob_path(&blob_store::content_hash(shared));
    let encoder_blob = store.blob_path(&blob_store::content_hash(b"encoder"));

    store.remove("sam2_tiny").await.unwrap();
    assert!(shared_blob.exists());
    assert!(!encoder_blob.exists());

    store.remove("ormbg").await.unwrap();
    assert!(!shared_blob.exists());
}

#[tokio::test]
async fn rejects_checksum_mismatch() {
    let (store, _dir) = store().await;
    let entry = catalog::find("ormbg").unwrap();
    let files = fetched(&store, b"not the real model", &[]).await;
    let err = store
        .install_downloaded(entry, files, None)
        .await
        .unwrap_err();
    assert!(matches!(err, ModelStoreError::Checksum { .. }));
}

#[tokio::test]
async fn rejects_empty_model() {
    let (store, _dir) = store().await;
    let entry = catalog::find("ormbg").unwrap();
    let files = fetched(&store, b"", &[]).await;
    let err = store
        .install_downloaded(entry, files, None)
        .await
        .unwrap_err();
    assert!(matches!(err, ModelStoreError::Invalid(_)));
}

#[tokio::test]
async fn a_wrong_or_missing_extra_file_installs_nothing() {
    let (store, _dir) = store().await;
    let e = entry_for("sam3_parts", b"encoder", &[b"decoder", b"phrases"]);

    let short = fetched(&store, b"encoder", &[b"decoder"]).await;
    let err = store.install_downloaded(&e, short, None).await.unwrap_err();
    assert!(matches!(err, ModelStoreError::Invalid(_)), "{err}");

    let swapped = fetched(&store, b"encoder", &[b"phrases", b"decoder"]).await;
    let err = store
        .install_downloaded(&e, swapped, None)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, ModelStoreError::Checksum { id, .. } if id == "sam3_parts (file 2)"),
        "{err}"
    );

    assert!(store.find_by_catalog("sam3_parts").await.unwrap().is_none());
    let mut names = std::fs::read_dir(store.dir()).unwrap();
    assert!(names.next().is_none(), "a rejected install left files");
}

#[tokio::test]
async fn every_file_of_a_model_is_installed_resolved_and_removed() {
    let (store, _dir) = store().await;
    let e = entry_for("sam3_parts", b"encoder", &[b"decoder", b"phrases"]);
    let licence = LicenceAcceptance::now(Uuid::nil());
    let files = fetched(&store, b"encoder", &[b"decoder", b"phrases"]).await;
    let meta = store
        .install_downloaded(&e, files, Some(licence.clone()))
        .await
        .unwrap();
    assert_eq!(meta.size, 7 + 7 + 7);
    assert_eq!(meta.licence.as_ref(), Some(&licence));

    let found = store.find_by_catalog("sam3_parts").await.unwrap().unwrap();
    assert_eq!(found.extra_hashes, meta.extra_hashes);
    assert_eq!(found.licence, Some(licence));
    assert_eq!(found.size, 21);

    let paths = store.resolve_paths("sam3_parts").await.unwrap();
    assert_eq!(fs::read(&paths.model).await.unwrap(), b"encoder");
    let extra: Vec<Vec<u8>> = paths
        .extra
        .iter()
        .map(|p| std::fs::read(p).unwrap())
        .collect();
    assert_eq!(extra, [b"decoder".to_vec(), b"phrases".to_vec()]);

    std::fs::remove_file(&paths.extra[1]).unwrap();
    assert!(matches!(
        store.resolve_paths("sam3_parts").await.unwrap_err(),
        ModelStoreError::NotFound
    ));

    store.remove("sam3_parts").await.unwrap();
    assert!(!paths.model.exists());
    assert!(!paths.extra[0].exists());
    assert!(store.find_by_catalog("sam3_parts").await.unwrap().is_none());
}

#[tokio::test]
async fn an_install_with_fewer_files_than_the_catalog_does_not_resolve() {
    let (store, _dir) = store().await;
    let e = entry_for("sam2_tiny", b"encoder", &[]);
    install(&store, &e, b"encoder").await;
    assert!(matches!(
        store.resolve_paths("sam2_tiny").await.unwrap_err(),
        ModelStoreError::NotFound
    ));
}

#[tokio::test]
async fn a_failed_install_removes_only_the_files_no_install_uses() {
    let (store, _dir) = store().await;
    let shared = b"shared decoder";
    install(&store, &entry_for("ormbg", shared, &[]), shared).await;
    sqlx::query(
        "CREATE TRIGGER refuse_installs BEFORE INSERT ON models \
         BEGIN SELECT RAISE(ABORT, 'injected failure'); END",
    )
    .execute(&store.pool)
    .await
    .unwrap();

    let e = entry_for("sam3_parts", b"encoder", &[shared, b"phrases"]);
    let files = fetched(&store, b"encoder", &[shared, b"phrases"]).await;
    let err = store.install_downloaded(&e, files, None).await.unwrap_err();
    assert!(matches!(err, ModelStoreError::Db(_)), "{err}");

    assert!(store.find_by_catalog("sam3_parts").await.unwrap().is_none());
    assert!(
        !store
            .blob_path(&blob_store::content_hash(b"encoder"))
            .exists()
    );
    assert!(
        !store
            .blob_path(&blob_store::content_hash(b"phrases"))
            .exists()
    );
    assert!(store.blob_path(&blob_store::content_hash(shared)).exists());
    let left: Vec<String> = std::fs::read_dir(store.dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left.len(), 1, "{left:?}");
}

#[tokio::test]
async fn preference_requires_install_and_clears_on_remove() {
    let (store, _dir) = store().await;
    assert!(matches!(
        store.set_preferred("subject", "ormbg").await.unwrap_err(),
        ModelStoreError::NotFound
    ));

    let bytes = b"pretend onnx payload";
    install(&store, &entry_for("ormbg", bytes, &[]), bytes).await;

    store.set_preferred("subject", "ormbg").await.unwrap();
    assert_eq!(
        store.preferred("subject").await.unwrap().as_deref(),
        Some("ormbg")
    );

    store.remove("ormbg").await.unwrap();
    assert!(store.preferred("subject").await.unwrap().is_none());
}

#[tokio::test]
async fn install_is_idempotent_and_resolvable() {
    let (store, _dir) = store().await;
    let bytes = b"pretend onnx payload";
    let e = entry_for("ormbg", bytes, &[]);

    let first = install(&store, &e, bytes).await;
    let second = install(&store, &e, bytes).await;
    assert_eq!(first.id, second.id);
    assert!(first.licence.is_none());
    assert!(store.find_by_catalog("ormbg").await.unwrap().is_some());

    let path = store.resolve_path("ormbg").await.unwrap();
    assert_eq!(tokio::fs::read(&path).await.unwrap(), bytes);

    store.remove("ormbg").await.unwrap();
    assert!(store.find_by_catalog("ormbg").await.unwrap().is_none());
    assert!(matches!(
        store.resolve_path("ormbg").await.unwrap_err(),
        ModelStoreError::NotFound
    ));
}

#[tokio::test]
async fn prunes_models_that_left_the_catalog() {
    let (store, _dir) = store().await;
    let e = entry_for("sam3_parts", b"retired", &[b"decoder", b"phrases"]);
    let files = fetched(&store, b"retired", &[b"decoder", b"phrases"]).await;
    let meta = store.install_downloaded(&e, files, None).await.unwrap();
    let blobs: Vec<PathBuf> = std::iter::once(&meta.content_hash)
        .chain(&meta.extra_hashes)
        .map(|h| store.blob_path(h))
        .collect();
    sqlx::query("UPDATE models SET catalog_id = 'modnet' WHERE id = ?")
        .bind(&meta.id)
        .execute(&store.pool)
        .await
        .unwrap();
    store.set_preferred("people", "modnet").await.unwrap();

    assert_eq!(store.prune_retired().await.unwrap(), ["modnet"]);
    assert!(store.find_by_catalog("modnet").await.unwrap().is_none());
    assert!(store.preferred("people").await.unwrap().is_none());
    assert!(blobs.iter().all(|b| !b.exists()), "{blobs:?}");
    assert!(store.prune_retired().await.unwrap().is_empty());
}
