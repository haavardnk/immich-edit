use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use immich_edit_backend::config::MlRuntimeMode;
use immich_edit_backend::services::ml_runtime::InferencePermits;
use immich_edit_backend::services::model_download::{Downloaded, FetchedFiles};
use immich_edit_backend::services::model_install::{FetchFuture, ModelFetcher, ModelInstaller};
use immich_edit_backend::services::segment::SegmentService;
use immich_edit_backend::state::AppState;
use ml::CatalogEntry;
use wiremock::MockServer;

use super::test_state;

fn staged(dir: &Path, name: String, hash: &str, bytes: &[u8]) -> Downloaded {
    std::fs::create_dir_all(dir).unwrap();
    let path: PathBuf = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    Downloaded {
        path,
        hash: hash.to_string(),
        len: bytes.len() as u64,
    }
}

fn staged_files(dir: &Path, entry: &CatalogEntry, files: &[&[u8]]) -> FetchedFiles {
    let bytes = |i: usize| files.get(i).or(files.last()).copied().unwrap_or_default();
    let model = staged(
        dir,
        format!("{}.download", entry.id),
        entry.sha256,
        bytes(0),
    );
    let extra = entry
        .extra
        .iter()
        .enumerate()
        .map(|(i, file)| {
            staged(
                dir,
                format!("{}.{i}.download", entry.id),
                file.sha256,
                bytes(i + 1),
            )
        })
        .collect();
    FetchedFiles { model, extra }
}

pub async fn install_catalog_bytes(state: &AppState, catalog_id: &str, bytes: &[u8]) {
    install_catalog_files(state, catalog_id, &[bytes]).await;
}

pub async fn install_catalog_files(state: &AppState, catalog_id: &str, files: &[&[u8]]) {
    let entry = ml::catalog::find(catalog_id).unwrap();
    let fetched = staged_files(state.models.dir(), entry, files);
    state
        .models
        .install_downloaded(entry, fetched, None)
        .await
        .unwrap();
}

struct StagedFetcher {
    files: Vec<Vec<u8>>,
}

impl ModelFetcher for StagedFetcher {
    fn fetch(
        &self,
        entry: &'static CatalogEntry,
        dir: PathBuf,
        received: Arc<AtomicU64>,
    ) -> FetchFuture {
        let files = self.files.clone();
        Box::pin(async move {
            let borrowed: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
            let fetched = staged_files(&dir, entry, &borrowed);
            received.store(entry.total_bytes(), Ordering::Relaxed);
            Ok(fetched)
        })
    }
}

pub fn with_staged_downloads(mut state: AppState, files: &[&[u8]]) -> AppState {
    let fetcher = StagedFetcher {
        files: files.iter().map(|f| f.to_vec()).collect(),
    };
    state.installs = ModelInstaller::with_fetcher(state.models.clone(), Arc::new(fetcher));
    state
}

pub async fn segmentation_on(server: &MockServer) -> AppState {
    segmentation_with(server, MlRuntimeMode::Cpu).await
}

pub async fn segmentation_with(server: &MockServer, mode: MlRuntimeMode) -> AppState {
    let mut state = test_state(server).await;
    let mut config = (*state.config).clone();
    config.ml_runtime = mode;
    state.config = Arc::new(config.clone());
    state.segment = SegmentService::new(
        &config,
        state.models.clone(),
        state.segment.embeddings().clone(),
        InferencePermits::new(config.ml_max_concurrency),
    );
    state
}
