use chrono::{DateTime, NaiveDate};

use crate::immich::ImmichClient;
use crate::immich::dto::AssetDetail;
use crate::services::file_names::{NameRules, Token, clean_name};

pub const EXPORT_NAMES: NameRules = NameRules {
    default: "{name}_edit",
    tokens: &[
        ("name", Token::Name),
        ("date", Token::Date),
        ("seq", Token::Seq),
        ("preset", Token::Preset),
    ],
};

pub(super) fn preset_key(preset: &str) -> String {
    clean_name(preset).to_lowercase()
}

pub fn capture_date(asset: &AssetDetail) -> Option<NaiveDate> {
    [
        asset.local_date_time.as_deref(),
        asset
            .exif_info
            .as_ref()
            .and_then(|e| e.date_time_original.as_deref()),
        asset.file_created_at.as_deref(),
    ]
    .into_iter()
    .flatten()
    .find_map(|s| DateTime::parse_from_rfc3339(s).ok().map(|d| d.date_naive()))
}

pub async fn collect_existing_filenames(
    immich: &ImmichClient,
    original: &AssetDetail,
) -> Vec<String> {
    let mut names = vec![original.original_file_name.clone()];
    let Some(stack_id) = original.current_stack_id() else {
        return names;
    };
    match immich.get_stack(stack_id).await {
        Ok(stack) => {
            for asset in stack.assets {
                names.push(asset.original_file_name);
            }
        }
        Err(e) => {
            tracing::warn!(error = %e, "fetch stack for filename collision");
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_date_prefers_local_then_exif_then_file() {
        let asset: AssetDetail = serde_json::from_value(serde_json::json!({
            "id": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "localDateTime": "2025-12-31T23:30:00.000Z",
            "fileCreatedAt": "2026-01-02T00:00:00.000Z",
            "exifInfo": { "dateTimeOriginal": "2026-01-01T00:30:00+01:00" }
        }))
        .unwrap();
        assert_eq!(capture_date(&asset), NaiveDate::from_ymd_opt(2025, 12, 31));
        let exif_only = AssetDetail {
            local_date_time: None,
            ..asset.clone()
        };
        assert_eq!(
            capture_date(&exif_only),
            NaiveDate::from_ymd_opt(2026, 1, 1)
        );
        let file_only = AssetDetail {
            exif_info: None,
            ..exif_only
        };
        assert_eq!(
            capture_date(&file_only),
            NaiveDate::from_ymd_opt(2026, 1, 2)
        );
    }
}
