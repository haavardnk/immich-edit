use std::collections::HashSet;

use chrono::{DateTime, NaiveDateTime};
use serde::Deserialize;

use crate::error::AppError;
use crate::services::imports::{CardFile, FileKind, NewImportFile, assign_shots, camera_time};

const MAX_FILES: usize = 10_000;
const MAX_PATH_CHARS: usize = 1024;
const MAX_FILE_BYTES: i64 = 1 << 40;
const MAX_SIDECAR_BYTES: i64 = 16 << 20;

#[derive(Debug, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub size: i64,
    pub modified_at: Option<String>,
    pub captured_at: Option<NaiveDateTime>,
    #[serde(default)]
    pub restore: bool,
}

pub fn validate(entries: Vec<FileEntry>) -> Result<Vec<NewImportFile>, AppError> {
    if entries.is_empty() {
        return Err(AppError::BadRequest("no files".into()));
    }
    if entries.len() > MAX_FILES {
        return Err(AppError::BadRequest(format!("at most {MAX_FILES} files")));
    }
    let shots = {
        let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assign_shots(&paths).map_err(AppError::BadRequest)?
    };
    let mut paths = HashSet::new();
    let mut files = Vec::new();
    for (entry, shot) in entries.into_iter().zip(shots) {
        if !is_card_path(&entry.path) {
            return Err(AppError::BadRequest(format!(
                "invalid path {:?}",
                entry.path
            )));
        }
        if !(1..=MAX_FILE_BYTES).contains(&entry.size) {
            return Err(AppError::BadRequest(format!(
                "{} must have 1 byte to 1 TiB",
                entry.path
            )));
        }
        if FileKind::of(&entry.path) == FileKind::Sidecar && entry.size > MAX_SIDECAR_BYTES {
            return Err(AppError::BadRequest(format!(
                "{} is too large for a sidecar",
                entry.path
            )));
        }
        if !paths.insert(entry.path.clone()) {
            return Err(AppError::BadRequest(format!(
                "{} is listed twice",
                entry.path
            )));
        }
        files.push(NewImportFile {
            modified_at: timestamp(entry.modified_at)?,
            captured_at: entry.captured_at.map(camera_time),
            restore: entry.restore,
            shot,
            path: entry.path,
            size: entry.size,
        });
    }
    Ok(files)
}

pub fn card_files(entries: Vec<FileEntry>) -> Result<Vec<CardFile>, AppError> {
    if entries.len() > MAX_FILES {
        return Err(AppError::BadRequest(format!("at most {MAX_FILES} files")));
    }
    Ok(entries
        .into_iter()
        .map(|entry| CardFile {
            path: entry.path,
            size: entry.size,
            taken: entry.captured_at,
        })
        .collect())
}

fn is_card_path(path: &str) -> bool {
    path.chars().count() <= MAX_PATH_CHARS
        && !path.chars().any(|c| c.is_control() || c == '\\')
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

fn timestamp(value: Option<String>) -> Result<Option<String>, AppError> {
    value
        .map(|value| {
            DateTime::parse_from_rfc3339(&value)
                .map(|time| time.to_rfc3339())
                .map_err(|_| AppError::BadRequest(format!("invalid time {value:?}")))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_relative_paths_inside_the_card_are_accepted() {
        for path in ["IMG_1.CR3", "DCIM/100CANON/IMG 1.CR3", "a..b/ø.jpg"] {
            assert!(is_card_path(path), "{path:?} is refused");
        }
        for path in [
            "", "/a", "a/", "a//b", "../a", "a/../b", "./a", "a\\b", "a\0b", "a\nb",
        ] {
            assert!(!is_card_path(path), "{path:?} is accepted");
        }
    }
}
