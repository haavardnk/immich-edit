use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::DateTime;

use super::credits::CreditFile;
use super::send::SendError;
use super::{Sending, file_name, new_name, taken_on};
use crate::error::AppError;
use crate::safe_path;
use crate::services::cleanup::warn_unless_missing;
use crate::services::imports::{
    Destination, FileKind, FileState, ImportFile, Shot, sidecar_target,
};
use crate::services::libraries::place::{Spot, look, make_folder, place};

const COPIES: u32 = 1000;
const SIDECAR_KEPT: &str = "The library already has another sidecar for this photo. It was kept.";

struct Move<'a> {
    file: &'a ImportFile,
    target: String,
    path: PathBuf,
    spot: Spot,
    credit: Option<CreditFile>,
}

pub(super) struct Written {
    pub added: bool,
    pub warnings: Vec<String>,
}

struct Named<'a> {
    file: &'a ImportFile,
    name: String,
    fixed: bool,
    has_sidecar: bool,
}

impl Sending<'_> {
    pub(super) async fn write_shot(
        &self,
        shot: &Shot,
        to: &Destination,
        number: i64,
    ) -> Result<Written, SendError> {
        let libraries = &self.state.libraries;
        let root = libraries.local(&to.root).ok_or(SendError::Discarded)?;
        let card_folder = shot.files.first().map_or("", |file| folder_of(&file.path));
        let parts = to
            .folder_for(card_folder, taken_on(shot))
            .map_err(AppError::BadRequest)?;
        let below = parts.clone();
        let folder = blocking(move || make_folder(&root, &below)).await?;
        let _writing = libraries.lock_folder(folder.clone()).await;
        for copy in used_copy(shot, number)?.into_iter().chain(0..COPIES) {
            let Some(moves) = self
                .moves(shot, to, (&parts, &folder), number, copy)
                .await?
            else {
                continue;
            };
            let mut added = shot
                .files
                .iter()
                .any(|file| file.state == FileState::Sent && file.added);
            let kept = moves.iter().any(|step| step.spot == Spot::Taken);
            for step in moves {
                added |= self.write(step).await?;
            }
            let warnings = kept.then(|| SIDECAR_KEPT.to_string());
            return Ok(Written {
                added,
                warnings: warnings.into_iter().collect(),
            });
        }
        Err(SendError::NameTaken)
    }

    async fn moves<'a>(
        &self,
        shot: &'a Shot,
        to: &Destination,
        (parts, folder): (&[String], &Path),
        number: i64,
        copy: u32,
    ) -> Result<Option<Vec<Move<'a>>>, SendError> {
        let mut moves = Vec::new();
        let mut fixed_taken = false;
        let credit = shot.options.credit();
        for named in names(shot, number, copy)? {
            let Named {
                file, name, fixed, ..
            } = named;
            if file.state == FileState::Sent {
                continue;
            }
            let target = to.immich_path(parts, &name);
            let ours = file.target.as_deref() == Some(target.as_str());
            let path = safe_path::join(folder, &[&name])?;
            let sha1 = file.sha1.clone().ok_or(SendError::NoChecksum)?;
            let (size, looked) = (file.size.max(0) as u64, path.clone());
            let spot = blocking(move || look(&looked, size, &sha1, ours)).await?;
            fixed_taken |= fixed && spot == Spot::Taken;
            let credit = if spot == Spot::Free && !named.has_sidecar && takes_credit(file) {
                let (credit, folder) = (credit.clone(), folder.to_path_buf());
                let staged = self.staged_path(file).await?;
                blocking(move || CreditFile::find(&credit, &staged, &folder, &name, ours)).await?
            } else {
                None
            };
            moves.push(Move {
                file,
                target,
                path,
                spot,
                credit,
            });
        }
        let ours = |file: &&ImportFile| file.state == FileState::Sent && file.added;
        let photos_there = !shot.files.iter().any(|file| ours(&file))
            && moves
                .iter()
                .all(|step| is_sidecar(step.file) || step.spot == Spot::Same);
        if fixed_taken && !photos_there {
            return Err(SendError::SidecarTaken);
        }
        let blocked = |step: &Move| {
            let uncredited = step.credit.as_ref().is_some_and(CreditFile::is_blocked);
            uncredited || (step.spot == Spot::Taken && !is_sidecar(step.file))
        };
        let sidecar_blocked = moves.iter().any(|step| step.spot == Spot::Taken) && !photos_there;
        if sidecar_blocked || moves.iter().any(blocked) {
            return Ok(None);
        }
        Ok(Some(moves))
    }

    async fn write(&self, step: Move<'_>) -> Result<bool, SendError> {
        let Move {
            file,
            target,
            path,
            spot,
            credit,
        } = step;
        let ours = file.target.as_ref() == Some(&target);
        let added = spot == Spot::Free || (ours && file.added);
        let store = self.state.imports.store();
        if !store
            .aim(self.import, file.position, &target, added)
            .await?
        {
            return Err(SendError::Discarded);
        }
        let staged = self.staged_path(file).await?;
        let modified = modified_at(file);
        blocking(move || {
            if spot != Spot::Free {
                warn_unless_missing(std::fs::remove_file(&staged), &staged);
                return Ok(());
            }
            let photo = || place(&staged, &path, modified);
            match credit {
                Some(credit) => credit.place_with(&staged, photo),
                None => photo(),
            }
        })
        .await?;
        store.record_written(self.import, file.position).await?;
        Ok(added)
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T, SendError> {
    let done = tokio::task::spawn_blocking(work)
        .await
        .map_err(std::io::Error::other)?;
    done.map_err(|error| match error.kind() {
        std::io::ErrorKind::AlreadyExists => SendError::NameTaken,
        std::io::ErrorKind::StorageFull => SendError::LibraryFull,
        _ => SendError::Library(error),
    })
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn modified_at(file: &ImportFile) -> Option<SystemTime> {
    let time = DateTime::parse_from_rfc3339(file.modified_at.as_deref()?).ok()?;
    Some(time.into())
}

pub(super) fn is_sidecar(file: &ImportFile) -> bool {
    FileKind::of(&file.path) == FileKind::Sidecar
}

fn takes_credit(file: &ImportFile) -> bool {
    matches!(FileKind::of(&file.path), FileKind::Raw | FileKind::Image)
}

fn sent_name(file: &ImportFile) -> Option<&str> {
    let target = file.target.as_deref()?;
    let (_, name) = target.rsplit_once('/')?;
    (file.state == FileState::Sent).then_some(name)
}

fn plain_name(shot: &Shot, file: &ImportFile, number: i64) -> Result<String, AppError> {
    Ok(new_name(shot, file, number)?.replace("..", "_"))
}

fn used_copy(shot: &Shot, number: i64) -> Result<Option<u32>, AppError> {
    let photos = shot.files.iter().filter(|file| !is_sidecar(file));
    let sent: Vec<(String, &str)> = photos
        .filter_map(|file| Some((plain_name(shot, file, number), sent_name(file)?)))
        .map(|(name, sent)| Ok((name?, sent)))
        .collect::<Result<_, AppError>>()?;
    let fits = |copy: &u32| {
        sent.iter()
            .all(|(name, sent)| numbered(name, *copy) == *sent)
    };
    Ok((0..COPIES).find(fits).filter(|_| !sent.is_empty()))
}

fn names(shot: &Shot, number: i64, copy: u32) -> Result<Vec<Named<'_>>, AppError> {
    let kept: Vec<&ImportFile> = shot
        .files
        .iter()
        .filter(|file| file.state != FileState::Skipped)
        .collect();
    let photos: Vec<&str> = kept
        .iter()
        .filter(|file| !is_sidecar(file))
        .map(|file| file.path.as_str())
        .collect();
    let own_name = |file: &ImportFile| -> Result<String, AppError> {
        match sent_name(file) {
            Some(name) => Ok(name.to_string()),
            None => Ok(numbered(&plain_name(shot, file, number)?, copy)),
        }
    };
    let photo_of = |sidecar: &ImportFile| {
        let path = sidecar_target(&sidecar.path, &photos).filter(|_| is_sidecar(sidecar))?;
        kept.iter().find(|photo| photo.path == path)
    };
    kept.iter()
        .map(|file| {
            let photo = photo_of(file);
            let name = match photo {
                Some(photo) => sidecar_name(file, photo, &own_name(photo)?),
                None => own_name(file)?,
            };
            let fixed = photo.is_some_and(|photo| photo.state == FileState::Sent);
            let is_photo = |photo: &&ImportFile| photo.position == file.position;
            let has_sidecar = kept
                .iter()
                .any(|other| photo_of(other).is_some_and(is_photo));
            Ok(Named {
                file,
                name,
                fixed,
                has_sidecar,
            })
        })
        .collect()
}

fn sidecar_name(sidecar: &ImportFile, photo: &ImportFile, photo_name: &str) -> String {
    let names_whole_file = file_name(sidecar).len() > file_name(photo).len();
    let base = match photo_name.rsplit_once('.') {
        Some((stem, _)) if !names_whole_file => stem,
        _ => photo_name,
    };
    format!("{base}.xmp")
}

fn numbered(name: &str, copy: u32) -> String {
    match (copy, name.rsplit_once('.')) {
        (0, _) => name.to_string(),
        (_, Some((stem, extension))) => format!("{stem}-{copy}.{extension}"),
        (_, None) => format!("{name}-{copy}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::imports::ImportOptions;

    fn shot(paths: &[&str], template: Option<&str>) -> Shot {
        let file = |(position, path): (usize, &&str)| ImportFile {
            position: position as i64,
            shot: 1,
            path: path.to_string(),
            size: 1,
            modified_at: None,
            captured_at: Some("2026-03-07T10:00:00".into()),
            received: 1,
            state: FileState::Staged,
            asset_id: None,
            added: false,
            restore: false,
            attached: false,
            updated_at: String::new(),
            sha1: None,
            target: None,
        };
        Shot {
            options: ImportOptions {
                filename_template: template.map(String::from),
                ..ImportOptions::default()
            },
            total: 1,
            files: paths.iter().enumerate().map(file).collect(),
        }
    }

    fn named(shot: &Shot, copy: u32) -> Vec<String> {
        let names = names(shot, 1, copy).unwrap();
        names.into_iter().map(|named| named.name).collect()
    }

    #[test]
    fn a_shot_keeps_one_name_for_all_its_files() {
        let card = ["D/IMG_1.CR3", "D/IMG_1.JPG", "D/IMG_1.CR3.xmp"];
        let plain = shot(&card, None);
        assert_eq!(
            named(&plain, 0),
            ["IMG_1.CR3", "IMG_1.JPG", "IMG_1.CR3.xmp"]
        );
        assert_eq!(
            named(&plain, 2),
            ["IMG_1-2.CR3", "IMG_1-2.JPG", "IMG_1-2.CR3.xmp"]
        );
        let renamed = shot(&card, Some("{date}_{name}"));
        assert_eq!(
            named(&renamed, 0),
            [
                "2026-03-07_IMG_1.CR3",
                "2026-03-07_IMG_1.JPG",
                "2026-03-07_IMG_1.CR3.xmp"
            ]
        );
        assert_eq!(
            named(&shot(&["D/IMG_1.CR3", "D/IMG_1.xmp"], None), 1),
            ["IMG_1-1.CR3", "IMG_1-1.xmp"]
        );
        assert_eq!(
            named(&shot(&["D/a..b.CR3", "D/a..b.xmp"], None), 0),
            ["a_b.CR3", "a_b.xmp"]
        );
    }
}
