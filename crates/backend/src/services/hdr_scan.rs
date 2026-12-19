use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use futures_util::{StreamExt, stream};
use raw_pipeline::decode::{HdrProbe, probe_hdr};
use raw_pipeline::hdr::SourceHdrKind;
use serde_json::{Value, json};
use tokio::time::Instant;
use uuid::Uuid;

use crate::error::AppError;
use crate::immich::dto::AssetSummary;
use crate::immich::{ImmichClient, ImmichError};
use crate::services::edits_store::{EditsStore, ProbedSource};

const PAGE: u32 = 1000;
const FANOUT: usize = 4;
const FIRST_READ: usize = 64 << 10;
const MOST_READ: usize = 1 << 20;
const RESCAN_AFTER: Duration = Duration::from_secs(10 * 60);
const OVERLAP: TimeDelta = TimeDelta::days(1);
const HDR_TYPES: [&str; 5] = [
    "image/jpeg",
    "image/heic",
    "image/heif",
    "image/avif",
    "image/jxl",
];
const HDR_EXTENSIONS: [&str; 7] = ["jpg", "jpeg", "heic", "heif", "hif", "avif", "jxl"];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ScanReport {
    pub listed: usize,
    pub probed: usize,
    pub hdr: usize,
    pub failed: usize,
}

#[derive(Clone, Copy)]
struct Scan {
    started: Instant,
    running: bool,
}

#[derive(Clone, Default)]
pub struct HdrScanner {
    scans: Arc<Mutex<HashMap<Uuid, Scan>>>,
}

fn table(scans: &Mutex<HashMap<Uuid, Scan>>) -> MutexGuard<'_, HashMap<Uuid, Scan>> {
    scans.lock().unwrap_or_else(|e| e.into_inner())
}

impl HdrScanner {
    pub fn kick(&self, edits: EditsStore, owner: Uuid, client: ImmichClient) -> bool {
        let mut scans = table(&self.scans);
        match scans.get(&owner) {
            Some(scan) if scan.running => return true,
            Some(scan) if scan.started.elapsed() < RESCAN_AFTER => return false,
            _ => {}
        }
        scans.insert(
            owner,
            Scan {
                started: Instant::now(),
                running: true,
            },
        );
        drop(scans);
        let scans = self.scans.clone();
        tokio::spawn(async move {
            match scan(&edits, owner, &client).await {
                Ok(report) if report.probed > 0 => tracing::info!(
                    %owner,
                    listed = report.listed,
                    probed = report.probed,
                    hdr = report.hdr,
                    failed = report.failed,
                    "scanned photos for hdr files"
                ),
                Ok(_) => {}
                Err(error) => tracing::warn!(%owner, %error, "hdr scan stopped"),
            }
            if let Some(scan) = table(&scans).get_mut(&owner) {
                scan.running = false;
            }
        });
        true
    }
}

fn may_be_hdr(asset: &AssetSummary) -> bool {
    if let Some(mime) = asset.original_mime_type.as_deref() {
        return HDR_TYPES.contains(&mime.to_ascii_lowercase().as_str());
    }
    asset
        .original_file_name
        .rsplit_once('.')
        .is_some_and(|(_, ext)| HDR_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

fn page_body(since: Option<DateTime<Utc>>, page: u32) -> Value {
    let mut body = json!({ "type": "IMAGE", "order": "asc", "size": PAGE, "page": page });
    if let Some(since) = since {
        body["createdAfter"] = since.to_rfc3339_opts(SecondsFormat::Millis, true).into();
    }
    body
}

async fn probe(client: &ImmichClient, source: Uuid) -> Option<Option<SourceHdrKind>> {
    let mut want = FIRST_READ;
    loop {
        let head = match client.original_head(source, want).await {
            Ok(head) => head,
            Err(ImmichError::NotFound | ImmichError::UnsupportedMedia(_)) => return Some(None),
            Err(_) => return None,
        };
        match probe_hdr(&head) {
            HdrProbe::Hdr(kind) => return Some(Some(kind)),
            HdrProbe::Sdr => return Some(None),
            HdrProbe::Short(_) if head.len() < want => return Some(None),
            HdrProbe::Short(needed) if needed > MOST_READ => return Some(None),
            HdrProbe::Short(needed) => want = needed,
        }
    }
}

pub async fn scan(
    edits: &EditsStore,
    owner: Uuid,
    client: &ImmichClient,
) -> Result<ScanReport, AppError> {
    let since = edits.hdr_scan_mark(owner).await?;
    let started = Utc::now();
    let mut report = ScanReport::default();
    for page in 1.. {
        let found = client.search_metadata(&page_body(since, page)).await?;
        report.listed += found.items.len();
        let candidates: Vec<Uuid> = found
            .items
            .iter()
            .filter(|asset| may_be_hdr(asset))
            .map(|asset| asset.id.source())
            .collect();
        let fresh = edits.unprobed(owner, &candidates).await?;
        let results: Vec<(Uuid, Option<Option<SourceHdrKind>>)> = stream::iter(fresh)
            .map(|source| async move { (source, probe(client, source).await) })
            .buffer_unordered(FANOUT)
            .collect()
            .await;
        let probed: Vec<ProbedSource> = results
            .iter()
            .filter_map(|&(source, kind)| Some((source, kind?)))
            .collect();
        report.failed += results.len() - probed.len();
        report.probed += probed.len();
        report.hdr += probed.iter().filter(|(_, kind)| kind.is_some()).count();
        edits.record_hdr_probes(owner, &probed, Utc::now()).await?;
        if found.next_page.is_none() {
            break;
        }
    }
    if report.failed == 0 {
        edits.set_hdr_scan_mark(owner, started - OVERLAP).await?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests;
