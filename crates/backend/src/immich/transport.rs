use bytes::Bytes;
use reqwest::{Client, Request, RequestBuilder, Response};

use super::{ImmichError, ImmichResult};
use crate::telemetry::ErrorChain;

pub(super) async fn send(req: RequestBuilder) -> ImmichResult<Bytes> {
    let resp = run_idempotent(req).await?;
    resp.bytes().await.map_err(body_err)
}

pub(super) fn parse_json<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> ImmichResult<T> {
    serde_json::from_slice(bytes).map_err(|e| ImmichError::Decode(e.to_string()))
}

pub(super) async fn send_post_json(req: RequestBuilder) -> ImmichResult<Bytes> {
    let resp = run(req).await?;
    resp.bytes().await.map_err(body_err)
}

fn split(req: RequestBuilder) -> ImmichResult<(Client, Request)> {
    let (client, request) = req.build_split();
    Ok((client, request.map_err(map_send_err)?))
}

pub(super) async fn run(req: RequestBuilder) -> ImmichResult<Response> {
    let (client, request) = split(req)?;
    let method = request.method().clone();
    let path = request.url().path().to_owned();
    logged(&method, &path, execute(&client, request, &never).await)
}

fn logged(
    method: &reqwest::Method,
    path: &str,
    result: ImmichResult<Response>,
) -> ImmichResult<Response> {
    let Err(err) = &result else {
        return result;
    };
    if matches!(err, ImmichError::Unauthorized | ImmichError::NotFound) {
        tracing::debug!(target: "upstream", %method, path, error = %ErrorChain(err), "immich request failed");
    } else {
        tracing::warn!(target: "upstream", %method, path, error = %ErrorChain(err), "immich request failed");
    }
    result
}

pub(super) fn body_err(err: reqwest::Error) -> ImmichError {
    let detail = ErrorChain(&err.without_url()).to_string();
    tracing::warn!(target: "upstream", error = %detail, "immich response body failed");
    ImmichError::Transport(detail)
}

fn never(_: &Response) -> bool {
    false
}

async fn execute(
    client: &Client,
    request: Request,
    pass: &impl Fn(&Response) -> bool,
) -> ImmichResult<Response> {
    let resp = client.execute(request).await.map_err(map_send_err)?;
    if resp.status().is_success() || pass(&resp) {
        return Ok(resp);
    }
    Err(error_for(resp).await)
}

async fn error_for(resp: Response) -> ImmichError {
    match resp.status().as_u16() {
        401 => ImmichError::Unauthorized,
        403 => forbidden(resp).await,
        404 => ImmichError::NotFound,
        408 => ImmichError::Timeout,
        code @ 300..=399 => ImmichError::Redirect(code),
        code @ 400..=499 => ImmichError::Rejected {
            status: code,
            message: rejection_message(resp, code).await,
        },
        code => ImmichError::Status(code),
    }
}

async fn forbidden(resp: Response) -> ImmichError {
    let message = rejection_message(resp, 403).await;
    if message.starts_with("Missing required permission") {
        ImmichError::Rejected {
            status: 403,
            message,
        }
    } else {
        ImmichError::Unauthorized
    }
}

async fn rejection_message(resp: Response, code: u16) -> String {
    const MAX_CHARS: usize = 300;
    let body = resp.bytes().await.unwrap_or_default();
    let message = serde_json::from_slice::<serde_json::Value>(&body)
        .ok()
        .and_then(|json| validation_issues(&json).or_else(|| message_text(&json)))
        .map(|text| text.trim().chars().take(MAX_CHARS).collect::<String>())
        .filter(|text| !text.is_empty());
    message.unwrap_or_else(|| format!("HTTP {code}"))
}

fn message_text(json: &serde_json::Value) -> Option<String> {
    match json.get("message")? {
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Array(items) => Some(
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .collect::<Vec<_>>()
                .join("; "),
        ),
        _ => None,
    }
}

fn validation_issues(json: &serde_json::Value) -> Option<String> {
    let issues: Vec<String> = json
        .get("errors")?
        .as_array()?
        .iter()
        .filter_map(validation_issue)
        .collect();
    (!issues.is_empty()).then(|| issues.join("; "))
}

fn validation_issue(issue: &serde_json::Value) -> Option<String> {
    let message = issue.get("message")?.as_str()?;
    let path: Vec<String> = issue
        .get("path")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .map(|part| match part {
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .collect();
    if path.is_empty() {
        return Some(message.to_owned());
    }
    Some(format!("{}: {message}", path.join(".")))
}

pub(super) async fn run_idempotent(req: RequestBuilder) -> ImmichResult<Response> {
    run_idempotent_passing(req, never).await
}

pub(super) async fn run_idempotent_passing(
    req: RequestBuilder,
    pass: impl Fn(&Response) -> bool,
) -> ImmichResult<Response> {
    const ATTEMPTS: u32 = 3;
    let (client, request) = split(req)?;
    let method = request.method().clone();
    let path = request.url().path().to_owned();
    for attempt in 1..ATTEMPTS {
        let Some(try_req) = request.try_clone() else {
            break;
        };
        match execute(&client, try_req, &pass).await {
            Err(err) if is_retryable(&err) => {
                tracing::debug!(target: "upstream", %method, path, attempt, error = %ErrorChain(&err), "retrying immich request");
                let base_ms = 100u64 << (attempt - 1);
                let jitter_ms = jitter_ms(base_ms);
                tokio::time::sleep(std::time::Duration::from_millis(base_ms + jitter_ms)).await;
            }
            result => return logged(&method, &path, result),
        }
    }
    logged(&method, &path, execute(&client, request, &pass).await)
}

fn is_retryable(err: &ImmichError) -> bool {
    matches!(
        err,
        ImmichError::Status(502..=504) | ImmichError::Transport(_) | ImmichError::Timeout
    )
}

fn jitter_ms(base: u64) -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    nanos % base.max(1)
}

fn map_send_err(err: reqwest::Error) -> ImmichError {
    if err.is_timeout() {
        ImmichError::Timeout
    } else {
        ImmichError::Transport(ErrorChain(&err.without_url()).to_string())
    }
}
