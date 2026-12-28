use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{DateTime, Duration, NaiveDateTime, SecondsFormat};
use serde::Serialize;
use uuid::Uuid;

use super::store::{ImportStore, PastFile};
use crate::error::AppError;
use crate::immich::ImmichClient;
use crate::immich::dto::AssetSummary;
use crate::services::libraries::Libraries;

const PAGE: u32 = 1000;
const CHECK_BATCH: usize = 1000;
const ZONE_SLACK: Duration = Duration::days(1);
const MAX_SEARCHED: Duration = Duration::days(92);

#[derive(Debug, Clone)]
pub struct CardFile {
    pub path: String,
    pub size: i64,
    pub taken: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct KnownPhoto {
    pub asset_id: Uuid,
    pub trashed: bool,
}

const DISK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

type Key = (String, i64);

impl PastFile {
    fn written_as(&self, libraries: &Libraries) -> Option<(Uuid, PathBuf)> {
        let asset = self.asset_id.as_deref()?.parse().ok()?;
        let path = libraries.local(self.target.as_deref()?)?;
        Some((asset, path))
    }
}

pub fn camera_time(time: NaiveDateTime) -> String {
    time.format("%Y-%m-%dT%H:%M:%S%.f").to_string()
}

fn key(path: &str, size: i64) -> Key {
    let name = path.rsplit('/').next().unwrap_or(path);
    (name.to_lowercase(), size)
}

pub async fn find_known(
    immich: &ImmichClient,
    store: &ImportStore,
    libraries: &Libraries,
    owner: Uuid,
    files: &[CardFile],
) -> Result<Vec<Option<KnownPhoto>>, AppError> {
    let mut known = from_past_imports(immich, store, libraries, owner, files).await?;
    let mut wanted: HashMap<Key, Vec<usize>> = HashMap::new();
    let mut times = Vec::new();
    for (index, file) in files.iter().enumerate() {
        if let (None, Some(taken)) = (known[index], file.taken) {
            wanted
                .entry(key(&file.path, file.size))
                .or_default()
                .push(index);
            times.push(taken);
        }
    }
    let spans = spans(times);
    let searched: Duration = spans.iter().map(|(from, to)| *to - *from).sum();
    if searched > MAX_SEARCHED {
        return Err(AppError::BadRequest(
            "these photos span too many days for one request".into(),
        ));
    }
    for (from, to) in spans {
        for page in 1.. {
            let found = immich.search_metadata(&page_body(from, to, page)).await?;
            for asset in found.items.iter().filter(|a| a.owner_id == Some(owner)) {
                let Some((asset_key, taken)) = identity(asset) else {
                    continue;
                };
                for &index in wanted.get(&asset_key).into_iter().flatten() {
                    if files[index]
                        .taken
                        .is_some_and(|t| (t - taken).abs() <= ZONE_SLACK)
                    {
                        known[index] = Some(KnownPhoto {
                            asset_id: asset.id.source(),
                            trashed: asset.is_trashed,
                        });
                    }
                }
            }
            if found.next_page.is_none() {
                break;
            }
        }
    }
    Ok(known)
}

async fn from_past_imports(
    immich: &ImmichClient,
    store: &ImportStore,
    libraries: &Libraries,
    owner: Uuid,
    files: &[CardFile],
) -> Result<Vec<Option<KnownPhoto>>, AppError> {
    let sizes: Vec<i64> = files.iter().map(|file| file.size).collect();
    let mut past: HashMap<(Key, Option<String>), String> = HashMap::new();
    let mut found = HashMap::new();
    let mut answers = true;
    for file in store.past_files(owner, &sizes).await? {
        if let Some((asset_id, path)) = file.written_as(libraries).filter(|_| answers) {
            let looked = tokio::time::timeout(DISK_TIMEOUT, tokio::fs::metadata(path)).await;
            answers = looked.is_ok();
            if matches!(looked, Ok(Ok(there)) if there.len() == file.size as u64) {
                let trashed = false;
                found.insert(file.sha1.clone(), KnownPhoto { asset_id, trashed });
            }
        }
        past.insert((key(&file.path, file.size), file.captured_at), file.sha1);
    }
    let hashes: Vec<Option<String>> = files
        .iter()
        .map(|file| {
            let taken = file.taken.map(camera_time);
            past.get(&(key(&file.path, file.size), taken)).cloned()
        })
        .collect();
    let asked: Vec<String> = hashes
        .iter()
        .flatten()
        .filter(|hash| !found.contains_key(*hash))
        .cloned()
        .collect();
    for batch in asked.chunks(CHECK_BATCH) {
        for check in immich.upload_check(batch).await? {
            if let Some(asset_id) = check.asset_id {
                let trashed = check.is_trashed.unwrap_or(false);
                found.insert(check.id, KnownPhoto { asset_id, trashed });
            }
        }
    }
    Ok(hashes
        .into_iter()
        .map(|hash| hash.and_then(|hash| found.get(&hash).copied()))
        .collect())
}

fn identity(asset: &AssetSummary) -> Option<(Key, NaiveDateTime)> {
    let size = asset.exif_info.as_ref()?.file_size_in_byte?;
    let taken = DateTime::parse_from_rfc3339(asset.local_date_time.as_deref()?).ok()?;
    let key = key(&asset.original_file_name, i64::try_from(size).ok()?);
    Some((key, taken.naive_local()))
}

fn spans(mut times: Vec<NaiveDateTime>) -> Vec<(NaiveDateTime, NaiveDateTime)> {
    times.sort_unstable();
    let mut spans: Vec<(NaiveDateTime, NaiveDateTime)> = Vec::new();
    for time in times {
        let (from, to) = (time - ZONE_SLACK, time + ZONE_SLACK);
        match spans.last_mut() {
            Some(last) if from <= last.1 => last.1 = to,
            _ => spans.push((from, to)),
        }
    }
    spans
}

fn page_body(from: NaiveDateTime, to: NaiveDateTime, page: u32) -> serde_json::Value {
    let utc = |time: NaiveDateTime| time.and_utc().to_rfc3339_opts(SecondsFormat::Millis, true);
    serde_json::json!({
        "takenAfter": utc(from),
        "takenBefore": utc(to),
        "withDeleted": true,
        "withExif": true,
        "size": PAGE,
        "page": page,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_days_share_one_search() {
        let day = |d| {
            chrono::NaiveDate::from_ymd_opt(2026, 1, d)
                .unwrap()
                .and_hms_opt(12, 0, 0)
                .unwrap()
        };
        assert_eq!(
            spans(vec![day(20), day(3), day(2), day(5)]),
            [(day(1), day(6)), (day(19), day(21))]
        );
    }
}
