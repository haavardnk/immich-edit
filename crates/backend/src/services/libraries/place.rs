use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::{MetadataExt, PermissionsExt, chown};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rustix::fs::{CWD, RenameFlags, renameat_with};
use sha1::{Digest, Sha1};

use crate::safe_path;

const FILE_MODE: u32 = 0o664;
const FOLDER_MODE: u32 = 0o775;
const SET_GROUP: u32 = 0o2000;
const HASH_BUFFER: usize = 1024 * 1024;
const UNSUPPORTED: [i32; 5] = [
    libc::EINVAL,
    libc::ENOSYS,
    libc::EOPNOTSUPP,
    libc::ENOTSUP,
    libc::EMLINK,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Free,
    Same,
    Taken,
}

pub fn make_folder(root: &Path, parts: &[String]) -> io::Result<PathBuf> {
    let root = root.canonicalize()?;
    let mut folder = root.clone();
    for part in parts {
        let next = safe_path::join(&folder, &[part])?;
        match fs::create_dir(&next) {
            Ok(()) => {
                share(&next, FOLDER_MODE)?;
                File::open(&folder)?.sync_all()?;
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        folder = next.canonicalize()?;
        if !folder.starts_with(&root) || !folder.is_dir() {
            return Err(io::Error::other(format!("{part} leads out of the library")));
        }
    }
    Ok(folder)
}

pub fn look(target: &Path, size: u64, sha1: &str, ours: bool) -> io::Result<Spot> {
    let found = match fs::symlink_metadata(target) {
        Ok(found) => found,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Spot::Free),
        Err(error) => return Err(error),
    };
    if ours && found.is_file() && found.len() == 0 {
        fs::remove_file(target)?;
        return Ok(Spot::Free);
    }
    let same = found.is_file() && found.len() == size && hash(target)? == sha1;
    Ok(if same { Spot::Same } else { Spot::Taken })
}

pub fn place(staged: &Path, target: &Path, modified: Option<SystemTime>) -> io::Result<()> {
    dress(staged, target, modified)?;
    match move_new(staged, target) {
        Err(error) if error.kind() == ErrorKind::CrossesDevices => {
            let near = beside(staged, target)?;
            let moved = copy(staged, &near)
                .and_then(|()| dress(&near, target, modified))
                .and_then(|()| move_new(&near, target));
            if let Err(error) = moved {
                crate::services::cleanup::warn_unless_missing(fs::remove_file(&near), &near);
                return Err(error);
            }
            File::open(folder_of(target)?)?.sync_all()?;
            fs::remove_file(staged)?;
        }
        moved => moved?,
    }
    File::open(folder_of(target)?)?.sync_all()
}

fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE).map_err(io::Error::from) {
        Err(error) if unsupported(&error) => link_new(from, to),
        moved => moved,
    }
}

fn link_new(from: &Path, to: &Path) -> io::Result<()> {
    match fs::hard_link(from, to) {
        Ok(()) => fs::remove_file(from),
        Err(error) if unsupported(&error) || error.raw_os_error() == Some(libc::EPERM) => {
            claim_new(from, to)
        }
        Err(error) => Err(error),
    }
}

fn claim_new(from: &Path, to: &Path) -> io::Result<()> {
    OpenOptions::new().write(true).create_new(true).open(to)?;
    fs::rename(from, to).inspect_err(|_| {
        crate::services::cleanup::warn_unless_missing(fs::remove_file(to), to);
    })
}

fn unsupported(error: &io::Error) -> bool {
    error
        .raw_os_error()
        .is_some_and(|code| UNSUPPORTED.contains(&code))
}

fn dress(file: &Path, target: &Path, modified: Option<SystemTime>) -> io::Result<()> {
    let group = fs::metadata(folder_of(target)?)?.gid();
    if let Err(error) = chown(file, None, Some(group)) {
        tracing::debug!(%error, "keep the group of an imported file");
    }
    fs::set_permissions(file, Permissions::from_mode(FILE_MODE))?;
    if let Some(modified) = modified {
        File::open(file)?.set_modified(modified)?;
    }
    Ok(())
}

pub fn share(folder: &Path, mode: u32) -> io::Result<()> {
    let parent = fs::metadata(folder_of(folder)?)?;
    if let Err(error) = chown(folder, None, Some(parent.gid())) {
        tracing::debug!(%error, "keep the group of a new folder");
    }
    fs::set_permissions(
        folder,
        Permissions::from_mode(mode | parent.mode() & SET_GROUP),
    )
}

fn folder_of(path: &Path) -> io::Result<&Path> {
    path.parent()
        .ok_or_else(|| io::Error::from(ErrorKind::InvalidInput))
}

fn beside(staged: &Path, target: &Path) -> io::Result<PathBuf> {
    let name = |path: Option<&Path>| {
        path.and_then(Path::file_name)
            .and_then(|name| name.to_str())
            .map(String::from)
            .ok_or_else(|| io::Error::from(ErrorKind::InvalidInput))
    };
    let hidden = format!(
        ".immich-edit-{}-{}",
        name(staged.parent())?,
        name(Some(staged))?
    );
    safe_path::join(folder_of(target)?, &[&hidden])
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let mut copy = File::create(to)?;
    io::copy(&mut File::open(from)?, &mut copy)?;
    copy.sync_all()
}

fn hash(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buffer = vec![0; HASH_BUFFER];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hex::encode(hasher.finalize())),
            read => hasher.update(&buffer[..read]),
        }
    }
}

#[cfg(test)]
mod tests;
