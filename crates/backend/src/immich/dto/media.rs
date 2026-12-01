use serde::{Deserialize, Deserializer};

use super::{AssetDetail, AssetSummary};
use crate::immich::{ImmichError, ImmichResult};

pub(super) fn lenient_millis<'de, D: Deserializer<'de>>(de: D) -> Result<Option<u32>, D::Error> {
    let value = serde_json::Value::deserialize(de)?;
    Ok(value
        .as_f64()
        .filter(|ms| ms.is_finite() && *ms >= 0.0 && *ms <= f64::from(u32::MAX))
        .map(|ms| ms.round() as u32))
}

fn browsable(asset_type: &str, visibility: Option<&str>) -> bool {
    match asset_type {
        "IMAGE" => true,
        "VIDEO" => visibility != Some("hidden"),
        _ => false,
    }
}

impl AssetSummary {
    pub fn is_browsable(&self) -> bool {
        browsable(&self.asset_type, self.visibility.as_deref())
    }
}

impl AssetDetail {
    pub fn is_browsable(&self) -> bool {
        browsable(&self.asset_type, self.visibility.as_deref())
    }

    pub fn ensure_developable(&self) -> ImmichResult<()> {
        let refusal = match self.asset_type.as_str() {
            "VIDEO" => "Videos cannot be edited",
            "AUDIO" => "Audio files cannot be edited",
            _ => return Ok(()),
        };
        Err(ImmichError::UnsupportedMedia(refusal.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detail(asset_type: &str) -> AssetDetail {
        serde_json::from_value(serde_json::json!({
            "id": "00000000-0000-0000-0000-000000000001",
            "type": asset_type,
        }))
        .unwrap()
    }

    #[test]
    fn images_and_visible_videos_are_browsable_but_motion_parts_are_not() {
        for (asset_type, visibility, expected) in [
            ("IMAGE", None, true),
            ("IMAGE", Some("hidden"), true),
            ("VIDEO", None, true),
            ("VIDEO", Some("timeline"), true),
            ("VIDEO", Some("archive"), true),
            ("VIDEO", Some("hidden"), false),
            ("AUDIO", None, false),
            ("OTHER", None, false),
        ] {
            let json = serde_json::json!({
                "id": "00000000-0000-0000-0000-000000000001",
                "type": asset_type,
                "visibility": visibility,
            });
            let summary: AssetSummary = serde_json::from_value(json.clone()).unwrap();
            let detail: AssetDetail = serde_json::from_value(json).unwrap();
            assert_eq!(
                (summary.is_browsable(), detail.is_browsable()),
                (expected, expected),
                "{asset_type} {visibility:?}"
            );
        }
    }

    #[test]
    fn only_images_and_untyped_assets_are_developable() {
        for asset_type in ["IMAGE", "OTHER", ""] {
            assert!(
                detail(asset_type).ensure_developable().is_ok(),
                "{asset_type}"
            );
        }
        for (asset_type, message) in [
            ("VIDEO", "Videos cannot be edited"),
            ("AUDIO", "Audio files cannot be edited"),
        ] {
            match detail(asset_type).ensure_developable() {
                Err(ImmichError::UnsupportedMedia(m)) => assert_eq!(m, message),
                other => panic!("{asset_type}: {other:?}"),
            }
        }
    }
}
