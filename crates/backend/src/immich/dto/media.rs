use serde::{Deserialize, Deserializer};

use super::AssetDetail;
use crate::immich::{ImmichError, ImmichResult};

pub(super) fn lenient_millis<'de, D: Deserializer<'de>>(de: D) -> Result<Option<u32>, D::Error> {
    let value = serde_json::Value::deserialize(de)?;
    Ok(value
        .as_f64()
        .filter(|ms| ms.is_finite() && *ms >= 0.0 && *ms <= f64::from(u32::MAX))
        .map(|ms| ms.round() as u32))
}

impl AssetDetail {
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
