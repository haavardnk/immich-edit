use std::collections::HashSet;
use std::time::Duration;

use chrono::{TimeDelta, Utc};
use uuid::Uuid;

use super::{Report, Sending, SentFile};
use crate::asset_key::AssetKey;
use crate::immich::ImmichResult;
use crate::services::apply_preset::apply_preset;
use crate::services::export::await_extraction;
use crate::services::imports::{FileKind, ImportLook, ImportOptions, Pairs, Shot};
use crate::services::library_attach::attach_to_library;

const EXTRACTION_POLL: Duration = Duration::from_secs(2);
const EXTRACTION_LIMIT: TimeDelta = TimeDelta::hours(24);

impl Sending<'_> {
    pub(super) async fn follow_up(&self, shot: &Shot, number: i64, report: &mut Report) {
        let sent = &report.sent;
        let attached = |file: &SentFile| {
            shot.files
                .iter()
                .any(|known| known.position == file.position && known.attached)
        };
        if !sent.iter().all(attached) {
            let warnings = self.attach(&shot.options, sent).await;
            if warnings.is_empty() {
                let store = self.state.imports.store();
                if let Err(error) = store.mark_attached(self.import, number).await {
                    tracing::warn!(%error, "record attached import files");
                }
            }
            report.warnings.extend(warnings);
        }
        let Some(preset) = shot.options.preset else {
            return;
        };
        for file in report
            .sent
            .iter()
            .filter(|file| file.added && is_photo(file.kind))
        {
            match self.develop(preset, file).await {
                Ok(read) => report.unread |= !read,
                Err(error) => report.warnings.push(format!("Preset failed: {error}")),
            }
        }
    }

    async fn attach(&self, options: &ImportOptions, sent: &[SentFile]) -> Vec<String> {
        let mut assets: Vec<Uuid> = Vec::new();
        for file in sent {
            if !assets.contains(&file.asset_id) {
                assets.push(file.asset_id);
            }
        }
        let mut warnings = attach_to_library(
            self.state,
            self.identity,
            self.immich,
            &assets,
            &options.album_ids,
            &options.tag_ids,
        )
        .await;
        if options.pairs == Pairs::Stack
            && let Some(pair) = raw_pair(sent)
            && let Err(error) = self.stack(sent, pair).await
        {
            warnings.push(format!("Stacking failed: {}", error.short()));
        }
        warnings
    }

    async fn stack(&self, sent: &[SentFile], pair: Vec<Uuid>) -> ImmichResult<()> {
        let mut ids = pair;
        for file in sent.iter().filter(|file| !file.added) {
            let Some(stack) = self.immich.asset(file.asset_id).await?.current_stack_id() else {
                continue;
            };
            let stack = self.immich.get_stack(stack).await?;
            ids.insert(0, stack.primary_asset_id);
            ids.extend(stack.assets.iter().map(|asset| asset.id.source()));
        }
        let mut seen = HashSet::new();
        ids.retain(|id| seen.insert(*id));
        self.immich.create_stack(&ids).await?;
        Ok(())
    }

    async fn develop(&self, preset: ImportLook, file: &SentFile) -> Result<bool, String> {
        let edits = &self.state.edits;
        let owner = self.identity.owner;
        let key = AssetKey::from(file.asset_id);
        let record = edits
            .get_preset(owner, preset.id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or("the preset was deleted")?;
        if !await_extraction(self.immich, file.asset_id, EXTRACTION_POLL).await {
            let overdue = file
                .since
                .is_some_and(|since| Utc::now() - since > EXTRACTION_LIMIT);
            return if overdue {
                Err("Immich has not read the photo for a day".into())
            } else {
                Ok(false)
            };
        }
        let edited = edits.get(owner, key).await.map_err(|e| e.to_string())?;
        if edited.is_none() {
            apply_preset(
                self.state,
                self.immich,
                self.identity,
                key,
                &record,
                preset.amount,
            )
            .await
            .map_err(|e| e.to_string())?;
        }
        Ok(true)
    }
}

fn is_photo(kind: FileKind) -> bool {
    matches!(kind, FileKind::Raw | FileKind::Image)
}

fn raw_pair(sent: &[SentFile]) -> Option<Vec<Uuid>> {
    let of = |kind| sent.iter().filter(move |file| file.kind == kind);
    let raw = of(FileKind::Raw).next()?;
    let mut pair = vec![raw.asset_id];
    for file in of(FileKind::Raw).skip(1).chain(of(FileKind::Image)) {
        if !pair.contains(&file.asset_id) {
            pair.push(file.asset_id);
        }
    }
    let new = sent.iter().any(|file| file.added && is_photo(file.kind));
    (new && pair.len() > 1).then_some(pair)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(kind: FileKind, id: u128, added: bool) -> SentFile {
        SentFile {
            position: 0,
            asset_id: Uuid::from_u128(id),
            added,
            kind,
            since: None,
        }
    }

    #[test]
    fn a_new_pair_stacks_with_the_raw_first() {
        use FileKind::{Image, Raw, Video};
        let pair = |files: &[SentFile]| raw_pair(files);
        let ids = Some(vec![Uuid::from_u128(1), Uuid::from_u128(2)]);
        assert_eq!(pair(&[file(Image, 2, true), file(Raw, 1, false)]), ids);
        assert_eq!(pair(&[file(Image, 2, false), file(Raw, 1, false)]), None);
        assert_eq!(pair(&[file(Image, 2, true), file(Video, 1, true)]), None);
        assert_eq!(pair(&[file(Raw, 1, true)]), None);
    }
}
