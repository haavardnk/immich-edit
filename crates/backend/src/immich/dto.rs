use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::asset_key::AssetKey;

mod album;
mod map;
mod media;
mod tag;
mod user;

pub use album::{AlbumMember, AlbumPatch, AlbumRole, AlbumSummary};
pub use map::{MapMarker, PlaceName};
pub use tag::{NewTag, TagPatch, TagSummary};
pub use user::UserName;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetSummary {
    pub id: AssetKey,
    #[serde(rename = "originalFileName", default)]
    pub original_file_name: String,
    #[serde(
        rename = "originalPath",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub original_path: Option<String>,
    #[serde(rename = "type", default)]
    pub asset_type: String,
    #[serde(rename = "ownerId", default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<Uuid>,
    #[serde(rename = "libraryId", default, skip_serializing_if = "Option::is_none")]
    pub library_id: Option<Uuid>,
    #[serde(
        rename = "originalMimeType",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub original_mime_type: Option<String>,
    #[serde(
        default,
        deserialize_with = "media::lenient_millis",
        skip_serializing_if = "Option::is_none"
    )]
    pub duration: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<String>,
    #[serde(rename = "localDateTime", default)]
    pub local_date_time: Option<String>,
    #[serde(rename = "fileCreatedAt", default)]
    pub file_created_at: Option<String>,
    #[serde(rename = "createdAt", default)]
    pub created_at: Option<String>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub checksum: Option<String>,
    #[serde(default)]
    pub thumbhash: Option<String>,
    #[serde(rename = "isFavorite", default)]
    pub is_favorite: bool,
    #[serde(rename = "exifInfo", default)]
    pub exif_info: Option<ExifInfo>,
    #[serde(default)]
    pub tags: Vec<TagSummary>,
    #[serde(rename = "copyOf", default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<Uuid>,
    #[serde(rename = "copyLabel", default, skip_serializing_if = "Option::is_none")]
    pub copy_label: Option<String>,
}

impl AssetSummary {
    pub fn is_image(&self) -> bool {
        self.asset_type == "IMAGE"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetDetail {
    pub id: AssetKey,
    #[serde(rename = "originalFileName", default)]
    pub original_file_name: String,
    #[serde(
        rename = "originalPath",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub original_path: Option<String>,
    #[serde(rename = "type", default)]
    pub asset_type: String,
    #[serde(rename = "ownerId", default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<Uuid>,
    #[serde(rename = "libraryId", default, skip_serializing_if = "Option::is_none")]
    pub library_id: Option<Uuid>,
    #[serde(rename = "originalMimeType", default)]
    pub original_mime_type: Option<String>,
    #[serde(
        default,
        deserialize_with = "media::lenient_millis",
        skip_serializing_if = "Option::is_none"
    )]
    pub duration: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<String>,
    #[serde(rename = "localDateTime", default)]
    pub local_date_time: Option<String>,
    #[serde(rename = "fileCreatedAt", default)]
    pub file_created_at: Option<String>,
    #[serde(rename = "createdAt", default)]
    pub created_at: Option<String>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub checksum: Option<String>,
    #[serde(default)]
    pub thumbhash: Option<String>,
    #[serde(rename = "isFavorite", default)]
    pub is_favorite: bool,
    #[serde(rename = "isTrashed", default)]
    pub is_trashed: bool,
    #[serde(rename = "exifInfo", default)]
    pub exif_info: Option<ExifInfo>,
    #[serde(default)]
    pub tags: Vec<TagSummary>,
    #[serde(rename = "stackId", default)]
    pub stack_id: Option<Uuid>,
    #[serde(default)]
    pub stack: Option<StackSummary>,
    #[serde(rename = "copyOf", default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<Uuid>,
    #[serde(rename = "copyLabel", default, skip_serializing_if = "Option::is_none")]
    pub copy_label: Option<String>,
}

impl AssetDetail {
    pub fn is_image(&self) -> bool {
        self.asset_type == "IMAGE"
    }

    pub fn current_stack_id(&self) -> Option<Uuid> {
        self.stack_id.or(self.stack.as_ref().map(|s| s.id))
    }

    pub fn owned_by_other(&self, user: Uuid) -> bool {
        self.owner_id.is_some_and(|owner| owner != user)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StackSummary {
    pub id: Uuid,
    #[serde(rename = "primaryAssetId")]
    pub primary_asset_id: Uuid,
    #[serde(rename = "assetCount", default)]
    pub asset_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StackDetail {
    pub id: Uuid,
    #[serde(rename = "primaryAssetId")]
    pub primary_asset_id: Uuid,
    #[serde(default)]
    pub assets: Vec<AssetSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadResponse {
    pub id: Uuid,
    #[serde(default)]
    pub status: String,
    #[serde(rename = "isTrashed", default)]
    pub is_trashed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExifInfo {
    #[serde(default)]
    pub make: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(rename = "lensModel", default)]
    pub lens_model: Option<String>,
    #[serde(rename = "fNumber", default)]
    pub f_number: Option<f64>,
    #[serde(rename = "focalLength", default)]
    pub focal_length: Option<f64>,
    #[serde(default)]
    pub iso: Option<i64>,
    #[serde(rename = "exposureTime", default)]
    pub exposure_time: Option<String>,
    #[serde(rename = "exifImageWidth", default)]
    pub exif_image_width: Option<u32>,
    #[serde(rename = "exifImageHeight", default)]
    pub exif_image_height: Option<u32>,
    #[serde(default)]
    pub orientation: Option<String>,
    #[serde(rename = "dateTimeOriginal", default)]
    pub date_time_original: Option<String>,
    #[serde(rename = "timeZone", default)]
    pub time_zone: Option<String>,
    #[serde(default)]
    pub latitude: Option<f64>,
    #[serde(default)]
    pub longitude: Option<f64>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub rating: Option<i32>,
    #[serde(rename = "fileSizeInByte", default)]
    pub file_size_in_byte: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonSummary {
    pub id: Uuid,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "thumbnailPath", default)]
    pub thumbnail_path: String,
    #[serde(rename = "isHidden", default)]
    pub is_hidden: bool,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: Option<String>,
    #[serde(
        rename = "assetCount",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub asset_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetFace {
    #[serde(rename = "imageWidth", default)]
    pub image_width: u32,
    #[serde(rename = "imageHeight", default)]
    pub image_height: u32,
    #[serde(rename = "boundingBoxX1", default)]
    pub bounding_box_x1: i64,
    #[serde(rename = "boundingBoxY1", default)]
    pub bounding_box_y1: i64,
    #[serde(rename = "boundingBoxX2", default)]
    pub bounding_box_x2: i64,
    #[serde(rename = "boundingBoxY2", default)]
    pub bounding_box_y2: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeopleResponse {
    pub people: Vec<PersonSummary>,
    #[serde(default)]
    pub total: u32,
    #[serde(rename = "hasNextPage", default)]
    pub has_next_page: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkIdResponse {
    pub id: Uuid,
    pub success: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub assets: SearchAssets,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchAssets {
    #[serde(default)]
    pub items: Vec<AssetSummary>,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub total: u32,
    #[serde(rename = "nextPage", default)]
    pub next_page: Option<String>,
    #[serde(rename = "nextCursor", default)]
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TimeBucket {
    #[serde(rename = "timeBucket")]
    pub time_bucket: String,
    pub count: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TimeBucketAssets {
    #[serde(default)]
    pub id: Vec<Uuid>,
    #[serde(rename = "createdAt", default)]
    pub created_at: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchStatistics {
    #[serde(default)]
    pub total: u64,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ServerVersion {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl std::fmt::Display for ServerVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[cfg(test)]
mod tests {
    use super::{AssetDetail, AssetSummary};

    #[test]
    fn asset_summary_defaults_tags_when_absent() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001","originalFileName":"a.jpg","type":"IMAGE"}"#;
        let asset: AssetSummary = serde_json::from_str(json).unwrap();
        assert!(asset.tags.is_empty());
    }

    #[test]
    fn asset_summary_parses_tags() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001","originalFileName":"a.jpg","type":"IMAGE","tags":[{"id":"11111111-1111-1111-1111-111111111111","name":"Reject","value":"Reject"}]}"#;
        let asset: AssetSummary = serde_json::from_str(json).unwrap();
        assert_eq!(asset.tags.len(), 1);
        assert_eq!(asset.tags[0].value, "Reject");
    }

    #[test]
    fn asset_summary_passes_the_thumbhash_through() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001","thumbhash":"1QcSHQRnh493V4dIh4eXh1h4kJUI"}"#;
        let asset: AssetSummary = serde_json::from_str(json).unwrap();
        let out = serde_json::to_value(&asset).unwrap();
        assert_eq!(out["thumbhash"], "1QcSHQRnh493V4dIh4eXh1h4kJUI");
    }

    #[test]
    fn assets_pass_an_external_library_id_through() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001","libraryId":"22222222-2222-4222-8222-222222222222"}"#;
        let summary: AssetSummary = serde_json::from_str(json).unwrap();
        let detail: AssetDetail = serde_json::from_str(json).unwrap();
        for out in [
            serde_json::to_value(&summary).unwrap(),
            serde_json::to_value(&detail).unwrap(),
        ] {
            assert_eq!(out["libraryId"], "22222222-2222-4222-8222-222222222222");
        }
    }

    #[test]
    fn uploaded_assets_carry_no_library_id() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001","libraryId":null}"#;
        let summary: AssetSummary = serde_json::from_str(json).unwrap();
        let out = serde_json::to_value(&summary).unwrap();
        assert!(out.get("libraryId").is_none());
    }

    #[test]
    fn videos_pass_their_duration_visibility_and_mime_type_through() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001","type":"VIDEO","duration":4000,"visibility":"timeline","originalMimeType":"video/quicktime"}"#;
        let summary: AssetSummary = serde_json::from_str(json).unwrap();
        let detail: AssetDetail = serde_json::from_str(json).unwrap();
        for out in [
            serde_json::to_value(&summary).unwrap(),
            serde_json::to_value(&detail).unwrap(),
        ] {
            assert_eq!(out["duration"], 4000);
            assert_eq!(out["visibility"], "timeline");
            assert_eq!(out["originalMimeType"], "video/quicktime");
        }
    }

    #[test]
    fn an_unreadable_duration_drops_only_that_field() {
        for duration in [r#""0:00:04.000000""#, "null", "-1", "true"] {
            let json = format!(
                r#"{{"id":"00000000-0000-0000-0000-000000000001","type":"IMAGE","duration":{duration}}}"#
            );
            let summary: AssetSummary = serde_json::from_str(&json).unwrap();
            let detail: AssetDetail = serde_json::from_str(&json).unwrap();
            assert_eq!(
                (summary.duration, detail.duration),
                (None, None),
                "{duration}"
            );
            assert!(
                serde_json::to_value(&summary)
                    .unwrap()
                    .get("duration")
                    .is_none()
            );
        }
    }

    #[test]
    fn a_locked_visibility_still_parses() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001","visibility":"locked"}"#;
        let summary: AssetSummary = serde_json::from_str(json).unwrap();
        assert_eq!(summary.visibility.as_deref(), Some("locked"));
    }
}
