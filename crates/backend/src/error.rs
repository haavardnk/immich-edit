use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use raw_pipeline::PipelineError;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::immich::ImmichError;
use crate::services::edited_thumb::EditedThumbError;
use crate::services::render::RenderError;
use crate::telemetry::ErrorChain;
use crate::telemetry::http::ErrorReport;

tokio::task_local! {
    pub static REQUEST_ID: String;
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum AppError {
    #[error("not found")]
    NotFound,
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("unauthorized")]
    Unauthorized,
    #[error("upstream auth failed")]
    UpstreamAuth,
    #[error("upstream unavailable")]
    UpstreamUnavailable,
    #[error("upstream redirected")]
    UpstreamRedirect,
    #[error("upstream rejected: {0}")]
    UpstreamRejected(String),
    #[error("upstream timeout")]
    UpstreamTimeout,
    #[error("unsupported format: {0}")]
    UnsupportedFormat(String),
    #[error("unprocessable: {0}")]
    Unprocessable(String),
    #[error("insufficient memory: {0}")]
    InsufficientMemory(String),
    #[error("internal error")]
    Internal,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("superseded")]
    Superseded,
    #[error("setup required")]
    SetupRequired,
    #[error("admin required")]
    AdminRequired,
    #[error("forbidden")]
    Forbidden,
    #[error("access disabled")]
    AccessDisabled,
    #[error("rate limited")]
    RateLimited(Option<u64>),
    #[error("the Immich trash is turned off")]
    TrashDisabled,
    #[error("chunk offset differs; the server has {0} bytes")]
    ChunkOffset(u64),
    #[error("chunk does not match its SHA-1")]
    ChunkMismatch,
    #[error("import staging is full")]
    StagingFull,
    #[error("the server disk is almost full")]
    DiskFull,
    #[error("the Immich quota has no room")]
    QuotaFull,
}

impl AppError {
    pub fn internal(context: &'static str, err: &(dyn std::error::Error + 'static)) -> Self {
        tracing::error!(error = %ErrorChain(err), "{context}");
        Self::Internal
    }

    fn parts(&self) -> (StatusCode, &'static str, String) {
        match self {
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "resource not found".into(),
            ),
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, "bad_request", m.clone()),
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "authentication required".into(),
            ),
            Self::UpstreamAuth => (
                StatusCode::BAD_GATEWAY,
                "upstream_auth",
                "upstream rejected credentials".into(),
            ),
            Self::UpstreamUnavailable => (
                StatusCode::BAD_GATEWAY,
                "upstream_unavailable",
                "upstream unavailable".into(),
            ),
            Self::UpstreamRedirect => (
                StatusCode::BAD_GATEWAY,
                "upstream_redirect",
                "Immich redirected the request; an access proxy such as Cloudflare Access may be in front of it".into(),
            ),
            Self::UpstreamRejected(m) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "upstream_rejected",
                format!("Immich refused the request: {m}"),
            ),
            Self::UpstreamTimeout => (
                StatusCode::GATEWAY_TIMEOUT,
                "upstream_timeout",
                "upstream timed out".into(),
            ),
            Self::UnsupportedFormat(m) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "unsupported_format",
                m.clone(),
            ),
            Self::Unprocessable(m) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "unprocessable", m.clone())
            }
            Self::InsufficientMemory(m) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "insufficient_memory",
                format!("This photo is too large for the server's memory: {m}"),
            ),
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "internal error".into(),
            ),
            Self::Conflict(m) => (StatusCode::CONFLICT, "conflict", m.clone()),
            Self::Superseded => (
                StatusCode::CONFLICT,
                "superseded",
                "superseded by newer render".into(),
            ),
            Self::SetupRequired => (
                StatusCode::PRECONDITION_REQUIRED,
                "setup_required",
                "instance setup required".into(),
            ),
            Self::AdminRequired => (
                StatusCode::FORBIDDEN,
                "admin_required",
                "administrator access required".into(),
            ),
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                "forbidden",
                "request rejected".into(),
            ),
            Self::AccessDisabled => (
                StatusCode::FORBIDDEN,
                "access_disabled",
                "local access is disabled for this account".into(),
            ),
            Self::RateLimited(_) => (
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "too many attempts; try again later".into(),
            ),
            Self::TrashDisabled => (
                StatusCode::CONFLICT,
                "trash_disabled",
                "The Immich trash is turned off, so Immich would delete these photos for good. Turn the trash on in Immich's administration settings first.".into(),
            ),
            Self::ChunkOffset(received) => (
                StatusCode::CONFLICT,
                "chunk_offset",
                format!("The server has {received} bytes of this file."),
            ),
            Self::ChunkMismatch => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "chunk_mismatch",
                "The chunk changed on the way to the server.".into(),
            ),
            Self::QuotaFull => (
                StatusCode::INSUFFICIENT_STORAGE,
                "quota_full",
                "These files do not fit in your Immich storage quota.".into(),
            ),
            Self::StagingFull => (
                StatusCode::INSUFFICIENT_STORAGE,
                "staging_full",
                "Import staging is full. Copying continues as files reach Immich.".into(),
            ),
            Self::DiskFull => (
                StatusCode::INSUFFICIENT_STORAGE,
                "disk_full",
                "The server's disk is almost full. Free space on it to continue copying.".into(),
            ),
        }
    }
}

impl From<ImmichError> for AppError {
    fn from(err: ImmichError) -> Self {
        match err {
            ImmichError::Unauthorized => Self::UpstreamAuth,
            ImmichError::NotFound => Self::NotFound,
            ImmichError::Timeout => Self::UpstreamTimeout,
            ImmichError::Rejected { message, .. } => Self::UpstreamRejected(message),
            ImmichError::Redirect(_) => Self::UpstreamRedirect,
            ImmichError::Status(_) | ImmichError::Transport(_) => Self::UpstreamUnavailable,
            ImmichError::Decode(detail) => {
                tracing::warn!(target: "upstream", detail = detail.as_str(), "immich response could not be decoded");
                Self::UpstreamUnavailable
            }
            ImmichError::UnsupportedMedia(msg) => Self::UnsupportedFormat(msg),
        }
    }
}

impl From<RenderError> for AppError {
    fn from(err: RenderError) -> Self {
        match err {
            RenderError::Upstream(e) => e.into(),
            RenderError::Pipeline(PipelineError::Unsupported(msg)) => Self::UnsupportedFormat(msg),
            RenderError::Pipeline(PipelineError::OverBudget(msg)) => Self::InsufficientMemory(msg),
            RenderError::Pipeline(PipelineError::Cancelled) => Self::Superseded,
            RenderError::Pipeline(e) => Self::internal("render pipeline", &e),
            RenderError::Lut(m) | RenderError::Dcp(m) => Self::BadRequest(m),
        }
    }
}

impl From<EditedThumbError> for AppError {
    fn from(err: EditedThumbError) -> Self {
        match err {
            EditedThumbError::NotFound => Self::NotFound,
            EditedThumbError::Render(e) => e.into(),
            EditedThumbError::Io(e) => Self::internal("edited thumb io", &e),
        }
    }
}

#[cfg(feature = "ml")]
impl From<crate::services::denoise::DenoiseError> for AppError {
    fn from(err: crate::services::denoise::DenoiseError) -> Self {
        use crate::services::denoise::{BUSY_RETRY_SECS, DenoiseError as E};
        match err {
            E::Upstream(e) => e.into(),
            E::Unsupported(m) => Self::UnsupportedFormat(m),
            E::TooLarge(m) => Self::InsufficientMemory(m),
            E::Internal { context, cause } => Self::internal(context, &*cause),
            E::Busy => Self::RateLimited(Some(BUSY_RETRY_SECS)),
            e @ (E::Purged | E::StillRunning) => Self::Conflict(e.user_message().into()),
        }
    }
}

impl From<crate::services::map::GeocodeError> for AppError {
    fn from(err: crate::services::map::GeocodeError) -> Self {
        use crate::services::map::GeocodeError as E;
        match err {
            E::Off => Self::Conflict(err.to_string()),
            E::BadQuery => Self::BadRequest(err.to_string()),
            E::Throttled => Self::RateLimited(Some(60)),
            E::Upstream(_) => Self::UpstreamUnavailable,
        }
    }
}

macro_rules! internal_from {
    ($ty:path, $ctx:literal) => {
        impl From<$ty> for AppError {
            fn from(err: $ty) -> Self {
                Self::internal($ctx, &err)
            }
        }
    };
}

macro_rules! store_from {
    ($ty:path, $ctx:literal) => {
        impl From<$ty> for AppError {
            fn from(err: $ty) -> Self {
                use $ty as E;
                match err {
                    E::NotFound => Self::NotFound,
                    E::Invalid(m) => Self::BadRequest(m),
                    e => Self::internal($ctx, &e),
                }
            }
        }
    };
    ($ty:path, $ctx:literal, dup) => {
        impl From<$ty> for AppError {
            fn from(err: $ty) -> Self {
                use $ty as E;
                match err {
                    E::NotFound => Self::NotFound,
                    E::Invalid(m) => Self::BadRequest(m),
                    E::Duplicate(meta) => {
                        Self::Conflict(format!(concat!($ctx, " already exists: {}"), meta.id))
                    }
                    e => Self::internal($ctx, &e),
                }
            }
        }
    };
}

impl From<crate::services::edits_store::EditsStoreError> for AppError {
    fn from(err: crate::services::edits_store::EditsStoreError) -> Self {
        use crate::services::edits_store::EditsStoreError as E;
        match err {
            E::DeletedCopy => Self::NotFound,
            e => Self::internal("edits store", &e),
        }
    }
}

internal_from!(crate::services::job_store::JobStoreError, "job store");
internal_from!(crate::services::imports::ImportStoreError, "import store");
internal_from!(
    crate::services::libraries::LibraryStoreError,
    "library store"
);

impl From<crate::services::imports::StagingError> for AppError {
    fn from(err: crate::services::imports::StagingError) -> Self {
        use crate::services::imports::{Shortage, StagingError as E};
        match err {
            E::NotFound => Self::NotFound,
            E::Finished => Self::Conflict("This import is finished.".into()),
            E::Offset(received) => Self::ChunkOffset(received),
            E::Mismatch => Self::ChunkMismatch,
            E::ChunkLength => Self::BadRequest(err.to_string()),
            E::Full(Shortage::Limit) => Self::StagingFull,
            E::Full(Shortage::Disk) => Self::DiskFull,
            e => Self::internal("import staging", &e),
        }
    }
}
internal_from!(std::io::Error, "io");
store_from!(crate::services::dcp_store::DcpStoreError, "dcp", dup);
store_from!(crate::services::lut_store::LutStoreError, "lut", dup);
store_from!(
    crate::services::watermark_store::WatermarkStoreError,
    "watermark",
    dup
);
#[cfg(feature = "ml")]
store_from!(crate::services::model_store::ModelStoreError, "model store");
store_from!(
    crate::services::raster_store::RasterStoreError,
    "raster store"
);

macro_rules! configurable_from {
    ($ty:path, $ctx:literal) => {
        impl From<$ty> for AppError {
            fn from(err: $ty) -> Self {
                use $ty as E;
                match err {
                    E::AlreadyConfigured => Self::Conflict("instance already configured".into()),
                    e => Self::internal($ctx, &e),
                }
            }
        }
    };
}

configurable_from!(crate::services::auth_store::AuthStoreError, "auth store");
configurable_from!(
    crate::services::instance_store::InstanceStoreError,
    "instance store"
);

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let request_id = REQUEST_ID
            .try_with(|s| s.clone())
            .unwrap_or_else(|_| Uuid::new_v4().to_string());
        let (status, code, message) = self.parts();
        let mut body: Value = json!({
            "code": code,
            "message": message,
            "request_id": request_id,
        });
        if let Self::ChunkOffset(received) = self {
            body["received"] = json!(received);
        }
        let mut resp = (status, Json(body)).into_response();
        resp.extensions_mut().insert(ErrorReport {
            code: Some(code),
            message,
        });
        if let Self::RateLimited(Some(secs)) = self
            && let Ok(v) = axum::http::HeaderValue::from_str(&secs.to_string())
        {
            resp.headers_mut().insert("retry-after", v);
        }
        resp
    }
}

pub async fn api_not_found() -> AppError {
    AppError::NotFound
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::auth_store::AuthStoreError;
    use crate::services::edited_thumb::EditedThumbError;
    use crate::services::instance_store::InstanceStoreError;
    #[cfg(feature = "ml")]
    use crate::services::model_store::ModelStoreError;

    fn status_of(err: AppError) -> StatusCode {
        err.parts().0
    }

    #[test]
    fn render_error_maps_to_status() {
        let cases = [
            (
                RenderError::Pipeline(PipelineError::Cancelled),
                StatusCode::CONFLICT,
            ),
            (
                RenderError::Pipeline(PipelineError::Unsupported("nef".into())),
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            (RenderError::Lut("bad".into()), StatusCode::BAD_REQUEST),
            (
                RenderError::Upstream(ImmichError::NotFound),
                StatusCode::NOT_FOUND,
            ),
        ];
        for (err, expected) in cases {
            assert_eq!(status_of(err.into()), expected);
        }
    }

    #[test]
    fn an_over_budget_render_explains_the_memory_it_needs() {
        let refused = PipelineError::OverBudget("render needs 9000 MiB of memory".into());
        let (status, code, message) = AppError::from(RenderError::Pipeline(refused)).parts();
        if (status, code) != (StatusCode::UNPROCESSABLE_ENTITY, "insufficient_memory")
            || !message.contains("needs 9000 MiB of memory")
        {
            panic!("an over-budget render answered {status} {code}: {message}");
        }
    }

    #[test]
    fn immich_errors_map_to_codes() {
        let cases = [
            (ImmichError::Redirect(302), "upstream_redirect"),
            (ImmichError::Status(502), "upstream_unavailable"),
            (ImmichError::Unauthorized, "upstream_auth"),
            (
                ImmichError::UnsupportedMedia("Videos are not supported".into()),
                "unsupported_format",
            ),
        ];
        for (err, expected) in cases {
            let app: AppError = err.into();
            assert_eq!(app.parts().1, expected);
        }
    }

    #[cfg(feature = "ml")]
    #[test]
    fn denoise_errors_map_to_codes_without_leaking_causes() {
        use crate::services::denoise::DenoiseError;
        let cases = [
            (
                DenoiseError::internal("bake", std::io::Error::other("/srv/models")),
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
            ),
            (
                DenoiseError::Upstream(ImmichError::Timeout),
                StatusCode::GATEWAY_TIMEOUT,
                "upstream_timeout",
            ),
            (DenoiseError::StillRunning, StatusCode::CONFLICT, "conflict"),
            (DenoiseError::Purged, StatusCode::CONFLICT, "conflict"),
            (
                DenoiseError::Busy,
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
            ),
        ];
        for (err, status, code) in cases {
            let (got_status, got_code, message) = AppError::from(err).parts();
            assert_eq!((got_status, got_code), (status, code));
            assert!(!message.contains("/srv"), "{message}");
        }
    }

    #[cfg(feature = "ml")]
    #[test]
    fn model_store_errors_map_to_status() {
        assert_eq!(
            status_of(ModelStoreError::NotFound.into()),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            status_of(ModelStoreError::Invalid("nope".into()).into()),
            StatusCode::BAD_REQUEST
        );
    }

    #[test]
    fn store_errors_map_to_status() {
        assert_eq!(
            status_of(EditedThumbError::NotFound.into()),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            status_of(AuthStoreError::AlreadyConfigured.into()),
            StatusCode::CONFLICT
        );
        assert_eq!(
            status_of(InstanceStoreError::AlreadyConfigured.into()),
            StatusCode::CONFLICT
        );
    }
}
