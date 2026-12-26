use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bytes::Bytes;
use futures_util::StreamExt;
use reqwest::multipart::{Form, Part};
use reqwest::{Body, RequestBuilder};
use tokio::io::AsyncRead;
use tokio_util::io::ReaderStream;

use super::transport::send_post_json;
use super::{ImmichError, ImmichResult};

const CHUNK_BYTES: usize = 64 * 1024;
const TOO_LARGE: u16 = 413;

pub struct UploadRequest<'a, R> {
    pub filename: &'a str,
    pub content_type: &'a str,
    pub content: R,
    pub size: u64,
    pub sidecar: Option<Vec<u8>>,
    pub is_favorite: bool,
    pub created_at: &'a str,
    pub modified_at: &'a str,
    pub stall: Duration,
}

pub(super) async fn send<R>(
    req: RequestBuilder,
    upload: UploadRequest<'_, R>,
) -> ImmichResult<Bytes>
where
    R: AsyncRead + Send + 'static,
{
    let moved = Arc::new(AtomicBool::new(false));
    let sent = moved.clone();
    let content = ReaderStream::with_capacity(upload.content, CHUNK_BYTES)
        .inspect(move |_| sent.store(true, Ordering::Relaxed));
    let part = Part::stream_with_length(Body::wrap_stream(content), upload.size)
        .file_name(upload.filename.to_string())
        .mime_str(upload.content_type)
        .map_err(|e| ImmichError::Decode(format!("mime: {e}")))?;
    let form = match upload.sidecar {
        Some(sidecar) => {
            let name = format!("{}.xmp", upload.filename);
            Form::new().part("sidecarData", Part::bytes(sidecar).file_name(name))
        }
        None => Form::new(),
    };
    let form = form
        .text("filename", upload.filename.to_string())
        .text("fileCreatedAt", upload.created_at.to_string())
        .text("fileModifiedAt", upload.modified_at.to_string())
        .text("isFavorite", upload.is_favorite.to_string())
        .part("assetData", part);
    let mut request = pin!(send_post_json(req.multipart(form).timeout(Duration::MAX)));
    loop {
        match tokio::time::timeout(upload.stall, &mut request).await {
            Ok(Err(ImmichError::Rejected {
                status: TOO_LARGE, ..
            })) => {
                return Err(ImmichError::Rejected {
                    status: TOO_LARGE,
                    message: too_large(upload.filename, upload.size),
                });
            }
            Ok(result) => return result,
            Err(_) if moved.swap(false, Ordering::Relaxed) => {}
            Err(_) => {
                tracing::warn!(target: "upstream", stall_secs = upload.stall.as_secs(), "immich upload stalled");
                return Err(ImmichError::Timeout);
            }
        }
    }
}

fn too_large(filename: &str, size: u64) -> String {
    let megabytes = size.div_ceil(1_000_000);
    format!(
        "{filename} ({megabytes} MB) is over the upload limit of a proxy in front of Immich. Use Immich's internal address or raise that limit."
    )
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;
    use url::Url;

    use super::*;
    use crate::immich::client::{ClientTimeout, ImmichAuth, ImmichClient};
    use crate::immich::dto::UploadResponse;

    const STALL: Duration = Duration::from_millis(500);
    const SIZE: usize = 32 << 20;
    const CREATED: &str = r#"{"id":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee","status":"created"}"#;

    async fn answer(socket: &mut TcpStream, status: &str, body: &str) {
        let reply = format!(
            "HTTP/1.1 {status}\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        );
        socket.write_all(reply.as_bytes()).await.unwrap();
    }

    async fn upload<F>(
        serve: impl FnOnce(TcpStream) -> F + Send + 'static,
    ) -> ImmichResult<UploadResponse>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let client = ImmichClient::with_auth(
            base,
            ImmichAuth::ApiKey("key".into()),
            ClientTimeout::Total(STALL),
            None,
        )
        .unwrap();
        let server = tokio::spawn(async move { serve(listener.accept().await.unwrap().0).await });
        let request = UploadRequest {
            filename: "IMG_1.tif",
            content_type: "image/tiff",
            content: Cursor::new(vec![7u8; SIZE]),
            size: SIZE as u64,
            sidecar: None,
            is_favorite: false,
            created_at: "2026-01-01T00:00:00Z",
            modified_at: "2026-01-01T00:00:00Z",
            stall: STALL,
        };
        let result = client.upload_asset(request).await;
        server.abort();
        result
    }

    #[tokio::test]
    async fn a_slow_upload_outlives_the_client_timeout() {
        let started = tokio::time::Instant::now();
        let result = upload(|mut socket| async move {
            let mut megabyte = vec![0u8; 1 << 20];
            for _ in 0..SIZE >> 20 {
                socket.read_exact(&mut megabyte).await.unwrap();
                tokio::time::sleep(Duration::from_millis(40)).await;
            }
            answer(&mut socket, "201 Created", CREATED).await;
        })
        .await;
        assert_eq!(result.unwrap().status, "created");
        assert!(started.elapsed() > STALL * 2, "{:?}", started.elapsed());
    }

    #[tokio::test]
    async fn an_upload_nobody_reads_times_out() {
        let result = upload(|socket| async move {
            std::future::pending::<()>().await;
            drop(socket);
        })
        .await;
        assert!(matches!(result, Err(ImmichError::Timeout)), "{result:?}");
    }

    #[tokio::test]
    async fn a_file_over_a_proxy_limit_is_named() {
        let result = upload(|mut socket| async move {
            answer(&mut socket, "413 Payload Too Large", "<html></html>").await;
            tokio::io::copy(&mut socket, &mut tokio::io::sink())
                .await
                .unwrap();
        })
        .await;
        match result {
            Err(ImmichError::Rejected { status, message }) => {
                assert_eq!(status, TOO_LARGE);
                assert!(
                    message.starts_with("IMG_1.tif (34 MB) is over"),
                    "{message}"
                );
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
    }
}
