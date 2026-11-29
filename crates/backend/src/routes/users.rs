use axum::Json;
use axum::extract::Path;
use uuid::Uuid;

use crate::error::AppError;
use crate::immich::dto::UserName;
use crate::routes::auth::AuthCtx;

pub async fn detail(ctx: AuthCtx, Path(id): Path<Uuid>) -> Result<Json<UserName>, AppError> {
    Ok(Json(ctx.immich.user(id).await?))
}
