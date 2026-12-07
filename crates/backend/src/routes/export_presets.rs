use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use uuid::Uuid;

use crate::error::AppError;
use crate::routes::auth::AuthCtx;
use crate::services::edits_store::{
    ExportDestination, ExportPresetRecord, ExportPresetSaved, ExportPresetWrite,
};
use crate::state::AppState;

const MAX_NAME_LEN: usize = 80;
const MAX_FORM_BYTES: usize = 16 * 1024;

#[derive(Debug, Deserialize)]
pub struct ExportPresetBody {
    pub name: String,
    pub form: serde_json::Value,
    pub destination: Option<ExportDestination>,
    pub replace_original: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct DefaultPresetBody {
    pub id: Option<Uuid>,
}

fn parse_body(body: ExportPresetBody) -> Result<ExportPresetBody, AppError> {
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::BadRequest("export preset name required".into()));
    }
    if name.chars().count() > MAX_NAME_LEN {
        return Err(AppError::BadRequest("export preset name too long".into()));
    }
    if !body.form.is_object() {
        return Err(AppError::BadRequest(
            "export preset form must be an object".into(),
        ));
    }
    if body.form.to_string().len() > MAX_FORM_BYTES {
        return Err(AppError::BadRequest("export preset form too large".into()));
    }
    Ok(ExportPresetBody { name, ..body })
}

fn preset_write(body: &ExportPresetBody) -> ExportPresetWrite<'_> {
    ExportPresetWrite {
        name: &body.name,
        form: &body.form,
        destination: body.destination,
        replace_original: body.replace_original,
    }
}

fn saved(write: ExportPresetSaved, name: &str) -> Result<Json<ExportPresetRecord>, AppError> {
    match write {
        ExportPresetSaved::Saved(record) => Ok(Json(record)),
        ExportPresetSaved::Duplicate => Err(AppError::Conflict(format!(
            "You already have a preset called {name}"
        ))),
        ExportPresetSaved::Missing => Err(AppError::NotFound),
    }
}

pub async fn list(
    State(state): State<AppState>,
    ctx: AuthCtx,
) -> Result<Json<Vec<ExportPresetRecord>>, AppError> {
    Ok(Json(state.edits.list_export_presets(ctx.owner).await?))
}

pub async fn create(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Json(body): Json<ExportPresetBody>,
) -> Result<Json<ExportPresetRecord>, AppError> {
    let body = parse_body(body)?;
    let write = state
        .edits
        .create_export_preset(ctx.owner, preset_write(&body))
        .await?;
    saved(write, &body.name)
}

pub async fn update(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(body): Json<ExportPresetBody>,
) -> Result<Json<ExportPresetRecord>, AppError> {
    let body = parse_body(body)?;
    let write = state
        .edits
        .update_export_preset(ctx.owner, id, preset_write(&body))
        .await?;
    saved(write, &body.name)
}

pub async fn set_default(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Json(body): Json<DefaultPresetBody>,
) -> Result<StatusCode, AppError> {
    if state
        .edits
        .set_default_export_preset(ctx.owner, body.id)
        .await?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

pub async fn delete(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    if state.edits.delete_export_preset(ctx.owner, id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}
