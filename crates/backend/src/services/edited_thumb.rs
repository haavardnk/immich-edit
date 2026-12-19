use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use raw_pipeline::edits::Edits;
use raw_pipeline::frame::{JpegSubsampling, OutputFormat, PreviewMode, RenderOptions};
use tokio::fs;
use uuid::Uuid;

use crate::asset_key::AssetKey;
use crate::safe_path;
use crate::services::cleanup::warn_unless_missing;
use crate::services::render::{AssetRevision, RenderError, RenderIdentity, RenderService};
use crate::services::render_queue::{RenderPriority, RenderQueue};

const TTL: Duration = Duration::from_secs(60 * 60 * 24 * 30);

#[derive(Debug, thiserror::Error)]
pub enum EditedThumbError {
    #[error("not found")]
    NotFound,
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("render: {0}")]
    Render(#[from] RenderError),
}

pub struct ThumbRequest<'a> {
    pub asset_id: AssetKey,
    pub edits: Edits,
    pub revision: &'a AssetRevision,
    pub size: u32,
    pub hdr: bool,
}

pub struct Thumb {
    pub bytes: Vec<u8>,
    pub current: bool,
}

#[derive(Clone)]
pub struct EditedThumbService {
    dir: Arc<PathBuf>,
    queue: RenderQueue,
}

impl EditedThumbService {
    pub fn new(cache_dir: &Path, queue: RenderQueue) -> std::io::Result<Self> {
        let dir = cache_dir.join("edited-thumb");
        std::fs::create_dir_all(&dir)?;
        let svc = Self {
            dir: Arc::new(dir),
            queue,
        };
        svc.sweep_blocking();
        Ok(svc)
    }

    fn sweep_blocking(&self) {
        let dir = self.dir.clone();
        std::thread::spawn(move || {
            let now = SystemTime::now();
            let mut pending = vec![dir.as_ref().clone()];
            while let Some(current) = pending.pop() {
                let Ok(read) = std::fs::read_dir(&current) else {
                    continue;
                };
                for entry in read.flatten() {
                    let Ok(metadata) = entry.metadata() else {
                        continue;
                    };
                    if metadata.is_dir() {
                        pending.push(entry.path());
                        continue;
                    }
                    let Ok(modified) = metadata.modified() else {
                        continue;
                    };
                    if now.duration_since(modified).unwrap_or_default() > TTL {
                        let path = entry.path();
                        warn_unless_missing(std::fs::remove_file(&path), &path);
                    }
                }
            }
        });
    }

    fn cache_path(
        &self,
        identity: RenderIdentity,
        asset_id: AssetKey,
        hash: &str,
        size: u32,
        hdr: bool,
    ) -> std::io::Result<PathBuf> {
        let range = if hdr { "-hdr" } else { "" };
        safe_path::join(
            &self.dir,
            &[
                &identity.server_epoch.to_string(),
                &identity.owner.to_string(),
                &format!("{asset_id}-{hash}-{size}{range}.jpg"),
            ],
        )
    }

    pub async fn get_or_render(
        &self,
        render: &RenderService,
        identity: RenderIdentity,
        immich: crate::immich::ImmichClient,
        req: ThumbRequest<'_>,
    ) -> Result<Thumb, EditedThumbError> {
        let ThumbRequest {
            asset_id,
            edits,
            revision,
            size,
            hdr,
        } = req;
        let render_hash = format!("{}-{revision}", edits.stable_hash());
        let path = self.cache_path(identity, asset_id, &render_hash, size, hdr)?;
        if let Ok(bytes) = fs::read(&path).await {
            return Ok(Thumb {
                bytes,
                current: true,
            });
        }
        let work = async {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).await?;
            }
            if let Ok(bytes) = fs::read(&path).await {
                return Ok(Thumb {
                    bytes,
                    current: true,
                });
            }
            let opts = RenderOptions {
                max_edge: size,
                quality: false,
                output: OutputFormat::Jpeg {
                    quality: 80,
                    subsampling: JpegSubsampling::Chroma420,
                },
                preview_mode: PreviewMode::None,
                hdr,
                ..Default::default()
            };
            let source = asset_id.source();
            let rendered = render
                .render(identity, immich, source, edits.clone(), opts, None)
                .await?;
            if render.asset_revision(identity, source, &edits).await? != *revision {
                return Ok(Thumb {
                    bytes: rendered.bytes,
                    current: false,
                });
            }
            let tmp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
            fs::write(&tmp, &rendered.bytes).await?;
            if let Err(error) = fs::rename(&tmp, &path).await {
                let _ = fs::remove_file(&tmp).await;
                return Err(error.into());
            }
            Ok(Thumb {
                bytes: rendered.bytes,
                current: true,
            })
        };
        self.queue
            .run(RenderPriority::Background, work)
            .await
            .ok_or_else(|| EditedThumbError::Io(std::io::ErrorKind::Other.into()))?
    }

    pub async fn purge_asset(&self, server_epoch: i64, owner: Uuid, asset_id: AssetKey) {
        let Ok(dir) = safe_path::join(&self.dir, &[&server_epoch.to_string(), &owner.to_string()])
        else {
            return;
        };
        let prefix = format!("{asset_id}-");
        let Ok(mut entries) = fs::read_dir(&dir).await else {
            return;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                let path = entry.path();
                warn_unless_missing(fs::remove_file(&path).await, &path);
            }
        }
    }

    pub async fn purge_owner(&self, owner: Uuid) -> std::io::Result<()> {
        let mut epochs = fs::read_dir(self.dir.as_path()).await?;
        while let Some(epoch) = epochs.next_entry().await? {
            let path = epoch.path().join(owner.to_string());
            if let Err(error) = fs::remove_dir_all(path).await
                && error.kind() != std::io::ErrorKind::NotFound
            {
                return Err(error);
            }
        }
        Ok(())
    }

    pub async fn purge_all(&self) -> std::io::Result<()> {
        if let Err(error) = fs::remove_dir_all(self.dir.as_path()).await
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(error);
        }
        fs::create_dir_all(self.dir.as_path()).await
    }
}
