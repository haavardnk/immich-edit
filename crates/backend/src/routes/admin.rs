use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::error::AppError;
use crate::immich::url::validate_candidate_url;
use crate::routes::auth::AdminCtx;
use crate::services::credentials::validate_credentials;
use crate::services::login_session::{ClientMeta, finish_rebind};
use crate::services::purge;
use crate::state::AppState;

pub async fn list_users(
    State(state): State<AppState>,
    _admin: AdminCtx,
) -> Result<Response, AppError> {
    let users = state.auth.list_users().await?;
    let unfinished = state.imports.store().unfinished_files().await?;
    let body: Vec<serde_json::Value> = users
        .iter()
        .map(|u| {
            json!({
                "id": u.id,
                "email": u.email,
                "name": u.name,
                "is_admin": u.is_admin,
                "access_enabled": u.access_enabled,
                "unfinished_imports": unfinished.get(&u.id).copied().unwrap_or(0),
            })
        })
        .collect();
    Ok((StatusCode::OK, Json(json!({ "users": body }))).into_response())
}

#[derive(Deserialize)]
pub struct AccessBody {
    pub enabled: bool,
}

pub async fn set_access(
    State(state): State<AppState>,
    admin: AdminCtx,
    Path(id): Path<Uuid>,
    Json(body): Json<AccessBody>,
) -> Result<Response, AppError> {
    require_fresh_admin(&admin).await?;
    if id == admin.0.owner && !body.enabled {
        return Err(AppError::BadRequest(
            "cannot disable your own account".into(),
        ));
    }
    state.auth.get_user(id).await?.ok_or(AppError::NotFound)?;
    state.auth.set_access(id, body.enabled).await?;
    if !body.enabled {
        state.queue.cancel_owner(id).await;
        state.auth.revoke_all_for_user(id).await?;
        state.jobs.cancel_active_for_owner(id).await?;
    }
    Ok((StatusCode::OK, Json(json!({ "ok": true }))).into_response())
}

pub async fn purge_user_data(
    State(state): State<AppState>,
    admin: AdminCtx,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    require_fresh_admin(&admin).await?;
    state.auth.get_user(id).await?.ok_or(AppError::NotFound)?;
    purge::purge_owner(&state, id).await?;
    Ok((StatusCode::OK, Json(json!({ "ok": true }))).into_response())
}

pub async fn instance_info(
    State(state): State<AppState>,
    _admin: AdminCtx,
) -> Result<Response, AppError> {
    let cfg = state.instance.get().await?;
    let unfinished = state.imports.store().unfinished_files().await?;
    Ok((
        StatusCode::OK,
        Json(json!({
            "server_epoch": cfg.server_epoch,
            "immich_url": cfg.immich_url,
            "configured_at": cfg.configured_at,
            "unfinished_imports": unfinished.values().sum::<i64>(),
        })),
    )
        .into_response())
}

#[derive(Serialize, Deserialize)]
pub struct RenderDefaults {
    pub lens_auto: bool,
}

pub async fn render_defaults(
    State(state): State<AppState>,
    _admin: AdminCtx,
) -> Json<RenderDefaults> {
    Json(RenderDefaults {
        lens_auto: state.render.lens_auto(),
    })
}

pub async fn set_render_defaults(
    State(state): State<AppState>,
    admin: AdminCtx,
    Json(body): Json<RenderDefaults>,
) -> Result<Json<RenderDefaults>, AppError> {
    require_fresh_admin(&admin).await?;
    state.instance.set_lens_auto(body.lens_auto).await?;
    state.render.set_lens_auto(body.lens_auto);
    Ok(Json(body))
}

#[derive(Deserialize)]
pub struct RebindBody {
    pub immich_url: String,
    pub confirm_hostname: String,
    pub email: Option<String>,
    pub password: Option<String>,
    pub api_key: Option<String>,
}

pub async fn rebind(
    State(state): State<AppState>,
    admin: AdminCtx,
    client: ClientMeta,
    headers: HeaderMap,
    Json(body): Json<RebindBody>,
) -> Result<Response, AppError> {
    require_fresh_admin(&admin).await?;
    let base = validate_candidate_url(&body.immich_url)?;
    let host = base.host_str().unwrap_or_default();
    if !host.eq_ignore_ascii_case(body.confirm_hostname.trim()) {
        return Err(AppError::BadRequest(
            "confirmation hostname does not match".into(),
        ));
    }

    let (user, kind, cred) = validate_credentials(
        &base,
        state.config.cf_access.as_ref(),
        body.email.as_deref(),
        body.password.as_deref(),
        body.api_key.as_deref(),
    )
    .await?;

    if !user.is_admin {
        return Err(AppError::AdminRequired);
    }

    let response =
        finish_rebind(&state, base.as_str(), &user, kind, &cred, &headers, &client).await?;
    let _ = tokio::spawn(async move { purge::purge_instance(&state).await }).await;
    Ok(response)
}

pub(crate) async fn require_fresh_admin(admin: &AdminCtx) -> Result<(), AppError> {
    let user = match admin.0.immich.me().await {
        Ok(user) => user,
        Err(err) if err.is_unreachable() => {
            tracing::warn!(error = %err, "current immich unreachable; rebinding on the local admin session");
            return Ok(());
        }
        Err(err) => return Err(err.into()),
    };
    if user.id != admin.0.owner || !user.is_admin {
        return Err(AppError::AdminRequired);
    }
    Ok(())
}
