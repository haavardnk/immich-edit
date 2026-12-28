use axum::Json;
use serde::Serialize;

use crate::error::AppError;
use crate::routes::auth::AuthCtx;

#[derive(Debug, Serialize)]
pub struct ImportServer {
    extensions: Vec<String>,
    room: Option<u64>,
    cloudflare: bool,
}

pub async fn server(ctx: AuthCtx) -> Result<Json<ImportServer>, AppError> {
    let (types, quota) = tokio::join!(ctx.immich.accepted_files(), ctx.immich.quota());
    let types = types?;
    let room = quota.map_or_else(
        |error| {
            tracing::warn!(%error, "import without a quota check");
            None
        },
        |quota| quota.room(),
    );
    Ok(Json(ImportServer {
        room,
        cloudflare: types.cloudflare,
        extensions: types.extensions,
    }))
}
