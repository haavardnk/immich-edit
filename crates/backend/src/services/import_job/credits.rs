use std::io::Write;
use std::path::{Path, PathBuf};

use raw_pipeline::metadata::{Credit, read};
use sha1::{Digest, Sha1};

use crate::safe_path;
use crate::services::cleanup::warn_unless_missing;
use crate::services::libraries::place::{Spot, look, place};

pub(super) struct CreditFile {
    path: PathBuf,
    xmp: String,
    spot: Spot,
}

impl CreditFile {
    pub(super) fn find(
        credit: &Credit,
        staged: &Path,
        folder: &Path,
        photo: &str,
        ours: bool,
    ) -> std::io::Result<Option<Self>> {
        if *credit == Credit::default() {
            return Ok(None);
        }
        let exif = read(&std::fs::read(staged)?).unwrap_or_default();
        let Some(xmp) = credit.missing_in(&exif).xmp() else {
            return Ok(None);
        };
        let path = safe_path::join(folder, &[&format!("{photo}.xmp")])?;
        let sha1 = hex::encode(Sha1::digest(&xmp));
        let spot = look(&path, xmp.len() as u64, &sha1, ours)?;
        Ok(Some(Self { path, xmp, spot }))
    }

    pub(super) fn is_blocked(&self) -> bool {
        self.spot == Spot::Taken
    }

    pub(super) fn place_with(
        &self,
        staged: &Path,
        photo: impl FnOnce() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        if self.spot == Spot::Same {
            return photo();
        }
        let part = staged.with_extension("xmp");
        let mut file = std::fs::File::create(&part)?;
        file.write_all(self.xmp.as_bytes())?;
        file.sync_all()?;
        place(&part, &self.path, None)?;
        photo().inspect_err(|_| {
            warn_unless_missing(std::fs::remove_file(&self.path), &self.path);
        })
    }
}
