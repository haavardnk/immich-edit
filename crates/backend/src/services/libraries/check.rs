use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::Serialize;
use uuid::Uuid;

use super::Sample;
use super::mounts::{mount_points, shares_data};
use super::path_map::PathMap;
use crate::services::disk_space::available_bytes;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PathStatus {
    Ready {
        free: u64,
    },
    NotMounted,
    ReadOnly,
    NoPermission {
        folder: Option<String>,
        process: String,
    },
    OtherFolder {
        known: usize,
    },
    OwnerNeeded,
    Empty,
    AppData,
    Failed {
        message: String,
    },
}

pub struct Known<'a> {
    pub samples: Option<&'a [Sample]>,
    pub confirmed: bool,
}

pub fn check_path(path: &str, map: &PathMap, data_dir: &Path, known: &Known<'_>) -> PathStatus {
    let Some(local) = map.local(Path::new(path)) else {
        return PathStatus::Failed {
            message: "The path is not absolute.".into(),
        };
    };
    match inspect(&local, path, map, data_dir, known) {
        Ok(status) => status,
        Err(error) => refusal(&error, &local),
    }
}

fn inspect(
    local: &Path,
    path: &str,
    map: &PathMap,
    data_dir: &Path,
    known: &Known<'_>,
) -> io::Result<PathStatus> {
    let folder = local.canonicalize()?;
    if !folder.is_dir() {
        return Ok(PathStatus::NotMounted);
    }
    if shares_data(&folder, &data_dir.canonicalize()?, &mount_points()) {
        return Ok(PathStatus::AppData);
    }
    ask_access(&folder, libc::R_OK | libc::X_OK)?;
    let here: Vec<&Sample> = known
        .samples
        .unwrap_or_default()
        .iter()
        .filter(|sample| Path::new(&sample.path).starts_with(path))
        .collect();
    if !here.is_empty() && !here.iter().any(|sample| holds(sample, map)) {
        return Ok(PathStatus::OtherFolder { known: here.len() });
    }
    ask_access(&folder, libc::W_OK)?;
    if known.samples.is_none() {
        return Ok(PathStatus::OwnerNeeded);
    }
    if here.is_empty() && !known.confirmed {
        return Ok(PathStatus::Empty);
    }
    try_writing(&folder)?;
    Ok(PathStatus::Ready {
        free: available_bytes(&folder)?,
    })
}

fn holds(sample: &Sample, map: &PathMap) -> bool {
    map.local(Path::new(&sample.path))
        .and_then(|path| fs::metadata(path).ok())
        .is_some_and(|file| file.len() == sample.size)
}

fn ask_access(folder: &Path, mode: libc::c_int) -> io::Result<()> {
    let path = CString::new(folder.as_os_str().as_bytes())?;
    if unsafe { libc::access(path.as_ptr(), mode) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn try_writing(folder: &Path) -> io::Result<()> {
    let id = Uuid::new_v4();
    let names = ["part", "test"].map(|kind| folder.join(format!(".immich-edit-{id}.{kind}")));
    let written = write_and_rename(&names);
    let removed = names.iter().map(fs::remove_file).any(|gone| gone.is_ok());
    written?;
    if removed {
        Ok(())
    } else {
        Err(io::Error::other("The test file could not be removed."))
    }
}

fn write_and_rename([part, test]: &[PathBuf; 2]) -> io::Result<()> {
    let mut file: File = OpenOptions::new().write(true).create_new(true).open(part)?;
    file.write_all(b"immich-edit write test")?;
    file.sync_all()?;
    fs::rename(part, test)
}

fn refusal(error: &io::Error, folder: &Path) -> PathStatus {
    match error.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => PathStatus::NotMounted,
        ErrorKind::ReadOnlyFilesystem => PathStatus::ReadOnly,
        ErrorKind::PermissionDenied => PathStatus::NoPermission {
            folder: fs::metadata(folder)
                .ok()
                .map(|of| format!("{}:{}", of.uid(), of.gid())),
            process: format!("{}:{}", unsafe { libc::geteuid() }, unsafe {
                libc::getegid()
            }),
        },
        _ => PathStatus::Failed {
            message: error.to_string(),
        },
    }
}

#[cfg(test)]
mod tests;
