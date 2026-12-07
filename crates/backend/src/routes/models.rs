use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use ml::{ModelKind, catalog};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::config::MlRuntimeMode;
use crate::error::AppError;
use crate::routes::auth::{AdminCtx, AuthCtx};
use crate::services::model_store::{LicenceAcceptance, ModelStoreError};
use crate::services::person_mask::person_ids;
use crate::state::AppState;

mod parts;

use parts::{PartGroupView, PartView};

#[derive(Serialize)]
pub struct CatalogView {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: &'static str,
    pub tier: &'static str,
    pub license: &'static str,
    pub licence_url: Option<&'static str>,
    pub requires_acceptance: bool,
    pub licence_terms: Option<&'static str>,
    pub gpu_only: bool,
    pub file_count: usize,
    pub source: &'static str,
    pub notes: &'static str,
    pub size_bytes: u64,
    pub input_edge: u32,
    pub gpu_ms: u32,
    pub gpu_mb: u32,
    pub cpu_ms: u32,
    pub cpu_mb: u32,
    pub installed: bool,
    pub installing: bool,
    pub progress_bytes: u64,
    pub install_error: Option<String>,
}

#[derive(Serialize)]
pub struct SemanticClassView {
    pub id: &'static str,
    pub name: &'static str,
    pub group: Option<&'static str>,
    pub available: bool,
}

#[derive(Serialize)]
pub struct SemanticGroupView {
    pub id: &'static str,
    pub name: &'static str,
}

#[derive(Serialize)]
pub struct ModelsResponse {
    pub runtime: MlRuntimeMode,
    pub enabled: bool,
    pub models: Vec<CatalogView>,
    pub active: BTreeMap<&'static str, String>,
    pub semantic_classes: Vec<SemanticClassView>,
    pub semantic_groups: Vec<SemanticGroupView>,
    pub people_masks: bool,
    pub parts_masks: bool,
    pub parts_available: bool,
    pub parts: Vec<PartView>,
    pub part_groups: Vec<PartGroupView>,
}

#[derive(Deserialize)]
pub struct InstallBody {
    #[serde(default)]
    pub accept_licence: bool,
}

#[derive(Deserialize)]
pub struct SelectBody {
    pub kind: String,
    pub model_id: String,
}

fn tier_name(tier: ml::Tier) -> &'static str {
    match tier {
        ml::Tier::Recommended => "recommended",
        ml::Tier::Optional => "optional",
        ml::Tier::Alternative => "alternative",
        ml::Tier::LowMemory => "low_memory",
    }
}

async fn catalog_view(state: &AppState) -> Result<Vec<CatalogView>, AppError> {
    let installs = state.installs.snapshot();
    let mut out = Vec::with_capacity(catalog::CATALOG.len());
    for entry in catalog::CATALOG {
        let installed = state.models.find_by_catalog(entry.id).await?.is_some();
        let install = installs.get(entry.id);
        out.push(CatalogView {
            id: entry.id,
            name: entry.name,
            kind: entry.kind.as_str(),
            tier: tier_name(entry.tier),
            license: entry.license,
            licence_url: entry.licence_url,
            requires_acceptance: entry.requires_acceptance,
            licence_terms: entry.licence_terms,
            gpu_only: entry.gpu_only,
            file_count: entry.file_count(),
            source: entry.source,
            notes: entry.notes,
            size_bytes: entry.total_bytes(),
            input_edge: entry.input.edge(),
            gpu_ms: entry.cost.gpu_ms,
            gpu_mb: entry.cost.gpu_mb,
            cpu_ms: entry.cost.cpu_ms,
            cpu_mb: entry.cost.cpu_mb,
            installed,
            installing: install.is_some_and(|i| i.error.is_none()),
            progress_bytes: install.map_or(0, |i| i.received),
            install_error: install.and_then(|i| i.error.clone()),
        });
    }
    Ok(out)
}

pub async fn list(
    State(state): State<AppState>,
    _ctx: AuthCtx,
) -> Result<Json<ModelsResponse>, AppError> {
    let models = catalog_view(&state).await?;
    let mut active = BTreeMap::new();
    for kind in catalog::KINDS {
        if let Some(id) = state.segment.active_model(*kind).await {
            active.insert(kind.as_str(), id);
        }
    }
    let scene = active.get(ModelKind::Semantic.as_str()).map(String::as_str);
    let semantic_classes = semantic_classes(scene);
    let people_masks = scene.and_then(person_ids).is_some();
    let status = state.segment.parts_status().await;
    Ok(Json(ModelsResponse {
        runtime: state.config.ml_runtime,
        enabled: state.segment.enabled(),
        models,
        active,
        semantic_classes,
        semantic_groups: catalog::SEMANTIC_GROUPS
            .iter()
            .map(|g| SemanticGroupView {
                id: g.id,
                name: g.name,
            })
            .collect(),
        people_masks,
        parts_masks: status.ready,
        parts_available: status.available,
        parts: parts::parts(),
        part_groups: parts::part_groups(),
    }))
}

fn semantic_classes(active: Option<&str>) -> Vec<SemanticClassView> {
    let labels = active
        .and_then(catalog::find)
        .and_then(|entry| entry.input.image())
        .and_then(|spec| spec.labels);
    catalog::SEMANTIC_CLASSES
        .iter()
        .map(|c| SemanticClassView {
            id: c.id,
            name: c.name,
            group: c.group.map(|g| g.id),
            available: c.available(labels),
        })
        .collect()
}

pub async fn select(
    State(state): State<AppState>,
    _admin: AdminCtx,
    Json(body): Json<SelectBody>,
) -> Result<StatusCode, AppError> {
    let entry = catalog::find(&body.model_id).ok_or(AppError::NotFound)?;
    if entry.kind.as_str() != body.kind {
        return Err(AppError::BadRequest(format!(
            "{} is not a {} model",
            entry.id, body.kind
        )));
    }
    state
        .models
        .set_preferred(&body.kind, entry.id)
        .await
        .map_err(|e| match e {
            ModelStoreError::NotFound => AppError::BadRequest("model is not installed".into()),
            e => AppError::internal("set preferred model", &e),
        })?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn install(
    State(state): State<AppState>,
    AdminCtx(admin): AdminCtx,
    Path(id): Path<String>,
    body: Option<Json<InstallBody>>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let entry = catalog::find(&id).ok_or(AppError::NotFound)?;
    if entry.gpu_only && !state.segment.can_use_gpu() {
        return Err(AppError::BadRequest("this model needs a GPU".into()));
    }
    let accepted = body.is_some_and(|Json(body)| body.accept_licence);
    if entry.requires_acceptance && !accepted {
        return Err(AppError::BadRequest(
            "accept the model licence first".into(),
        ));
    }
    if state.models.find_by_catalog(entry.id).await?.is_some() {
        return Ok((
            StatusCode::OK,
            Json(serde_json::json!({ "id": entry.id, "installed": true })),
        ));
    }

    let licence = entry
        .requires_acceptance
        .then(|| LicenceAcceptance::now(admin.owner));
    state.installs.start(entry, licence);

    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({ "id": entry.id, "installing": true })),
    ))
}

pub async fn cancel_install(
    State(state): State<AppState>,
    _admin: AdminCtx,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let entry = catalog::find(&id).ok_or(AppError::NotFound)?;
    state.installs.cancel(entry.id);
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(state): State<AppState>,
    _admin: AdminCtx,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    state.models.remove(&id).await?;
    state.segment.forget_model(&id).await;
    Ok(StatusCode::NO_CONTENT)
}
