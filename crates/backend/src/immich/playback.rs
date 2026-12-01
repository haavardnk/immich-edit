use std::time::Duration;

use bytes::Bytes;
use futures_util::Stream;
use futures_util::stream::try_unfold;
use reqwest::header::{
    ACCEPT, CONTENT_RANGE, HeaderMap, HeaderName, HeaderValue, IF_MODIFIED_SINCE, IF_NONE_MATCH,
    IF_RANGE, RANGE,
};
use reqwest::{RequestBuilder, Response, StatusCode};

use super::transport::{body_err, run_idempotent_passing};
use super::{ImmichError, ImmichResult};

const FORWARDED: [HeaderName; 4] = [RANGE, IF_RANGE, IF_NONE_MATCH, IF_MODIFIED_SINCE];

pub struct Playback {
    status: StatusCode,
    response: Response,
    idle: Duration,
}

impl Playback {
    pub fn status(&self) -> StatusCode {
        self.status
    }

    pub fn headers(&self) -> &HeaderMap {
        self.response.headers()
    }

    pub fn into_stream(self) -> impl Stream<Item = ImmichResult<Bytes>> {
        let idle = self.idle;
        try_unfold(self.response, move |mut response| async move {
            match tokio::time::timeout(idle, response.chunk()).await {
                Ok(Ok(chunk)) => Ok(chunk.map(|bytes| (bytes, response))),
                Ok(Err(err)) => Err(body_err(err)),
                Err(_) => {
                    tracing::warn!(target: "upstream", idle_secs = idle.as_secs(), "immich video stream stalled");
                    Err(ImmichError::Timeout)
                }
            }
        })
    }
}

pub(super) async fn fetch(
    req: RequestBuilder,
    headers: &HeaderMap,
    idle: Duration,
) -> ImmichResult<Playback> {
    let req = FORWARDED.iter().fold(
        req.header(ACCEPT, HeaderValue::from_static("*/*")),
        |req, name| match headers.get(name) {
            Some(value) => req.header(name, value.clone()),
            None => req,
        },
    );
    let response = tokio::time::timeout(idle, run_idempotent_passing(req, passes))
        .await
        .map_err(|_| ImmichError::Timeout)??;
    let status = match response.status() {
        StatusCode::NOT_FOUND => StatusCode::RANGE_NOT_SATISFIABLE,
        status => status,
    };
    Ok(Playback {
        status,
        response,
        idle,
    })
}

fn passes(resp: &Response) -> bool {
    match resp.status() {
        StatusCode::NOT_MODIFIED | StatusCode::RANGE_NOT_SATISFIABLE => true,
        StatusCode::NOT_FOUND => unsatisfiable(resp.headers()),
        _ => false,
    }
}

fn unsatisfiable(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("bytes */"))
}

#[cfg(test)]
mod tests {
    use futures_util::{StreamExt, TryStreamExt};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use url::Url;
    use uuid::Uuid;

    use super::*;
    use crate::immich::client::{ClientTimeout, ImmichAuth, ImmichClient};

    const IDLE: Duration = Duration::from_millis(300);

    async fn immich_sending(gaps: Vec<Duration>) -> ImmichClient {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let mut request = [0u8; 4096];
            let _ = socket.read(&mut request).await;
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: video/mp4\r\ncontent-length: {}\r\n\r\n",
                gaps.len()
            );
            if socket.write_all(head.as_bytes()).await.is_err() {
                return;
            }
            for gap in gaps {
                tokio::time::sleep(gap).await;
                if socket.write_all(b"v").await.is_err() {
                    return;
                }
            }
        });
        let base = Url::parse(&format!("http://{addr}")).unwrap();
        ImmichClient::with_auth(
            base,
            ImmichAuth::ApiKey("key".into()),
            ClientTimeout::Unbounded,
            None,
        )
        .unwrap()
    }

    async fn playback(client: &ImmichClient) -> Playback {
        client
            .video_playback(Uuid::nil(), &HeaderMap::new(), IDLE)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_steady_stream_outlives_the_idle_limit() {
        let client = immich_sending(vec![Duration::from_millis(100); 6]).await;
        let body: Vec<Bytes> = playback(&client)
            .await
            .into_stream()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(body.concat(), b"vvvvvv");
    }

    #[tokio::test]
    async fn a_stalled_immich_times_the_stream_out() {
        let client = immich_sending(vec![Duration::ZERO, IDLE * 3]).await;
        let body: Result<Vec<Bytes>, _> = playback(&client).await.into_stream().try_collect().await;
        assert!(matches!(body, Err(ImmichError::Timeout)), "{body:?}");
    }

    #[tokio::test]
    async fn a_paused_viewer_does_not_time_the_stream_out() {
        let client = immich_sending(vec![Duration::ZERO, Duration::from_millis(50)]).await;
        let mut stream = Box::pin(playback(&client).await.into_stream());
        let first = stream.next().await.unwrap().unwrap();
        tokio::time::sleep(IDLE * 3).await;
        let rest: Vec<Bytes> = stream.try_collect().await.unwrap();
        assert_eq!(
            [first].into_iter().chain(rest).collect::<Vec<_>>().concat(),
            b"vv"
        );
    }
}
