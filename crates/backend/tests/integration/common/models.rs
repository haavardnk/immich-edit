use immich_edit_backend::config::MlRuntimeMode;
use immich_edit_backend::services::ml_runtime::InferencePermits;
use immich_edit_backend::services::model_download::Downloaded;
use immich_edit_backend::services::segment::SegmentService;
use immich_edit_backend::state::AppState;
use wiremock::MockServer;

use super::test_state;

pub async fn install_catalog_bytes(state: &AppState, catalog_id: &str, bytes: &[u8]) {
    let entry = ml::catalog::find(catalog_id).unwrap();
    std::fs::create_dir_all(state.models.dir()).unwrap();
    let path = state.models.dir().join(format!("{catalog_id}.download"));
    std::fs::write(&path, bytes).unwrap();
    let downloaded = Downloaded {
        path,
        hash: entry.sha256.to_string(),
        len: bytes.len() as u64,
    };
    state
        .models
        .install_downloaded(entry, downloaded, None)
        .await
        .unwrap();
}

pub async fn segmentation_on(server: &MockServer) -> AppState {
    let mut state = test_state(server).await;
    let mut config = (*state.config).clone();
    config.ml_runtime = MlRuntimeMode::Cpu;
    state.segment = SegmentService::new(
        &config,
        state.models.clone(),
        state.segment.embeddings().clone(),
        InferencePermits::new(config.ml_max_concurrency),
    );
    state
}
