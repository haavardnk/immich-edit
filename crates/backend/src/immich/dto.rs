use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::asset_key::AssetKey;

mod album;
mod exif;
mod library;
mod map;
mod media;
mod tag;
mod text;
mod user;

pub use album::{AlbumMember, AlbumPatch, AlbumRole, AlbumSummary};
pub use exif::ExifInfo;
pub use library::Library;
pub use map::{MapMarker, NO_LOCATION, PlaceName};
pub use tag::{NewTag, TagAssets, TagPatch, TagSummary};
pub use text::or_empty;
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
    #[serde(rename = "isTrashed", default, skip_serializing)]
    pub is_trashed: bool,
    #[serde(rename = "exifInfo", default, deserialize_with = "exif::located")]
    pub exif_info: Option<ExifInfo>,
    #[serde(default)]
    pub tags: Vec<TagSummary>,
    #[serde(rename = "copyOf", default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<Uuid>,
    #[serde(rename = "copyLabel", default, skip_serializing_if = "Option::is_none")]
    pub copy_label: Option<String>,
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
    #[serde(rename = "livePhotoVideoId", default, skip_serializing)]
    pub live_photo_video_id: Option<Uuid>,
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
    #[serde(rename = "exifInfo", default, deserialize_with = "exif::located")]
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
    pub fn current_stack_id(&self) -> Option<Uuid> {
        self.stack_id.or(self.stack.as_ref().map(|s| s.id))
    }

    pub fn owned_by(&self, user: Uuid) -> bool {
        self.owner_id == Some(user)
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
pub struct PersonSummary {
    pub id: Uuid,
    #[serde(default, deserialize_with = "or_empty")]
    pub name: String,
    #[serde(rename = "thumbnailPath", default, deserialize_with = "or_empty")]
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
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub person: Option<PersonSummary>,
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

#[derive(Debug, Clone, Deserialize)]
pub struct UploadCheckResponse {
    pub results: Vec<UploadCheck>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UploadCheck {
    pub id: String,
    pub action: String,
    #[serde(rename = "assetId", default)]
    pub asset_id: Option<Uuid>,
    #[serde(rename = "isTrashed", default)]
    pub is_trashed: Option<bool>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Quota {
    #[serde(rename = "quotaSizeInBytes", default)]
    pub size: Option<u64>,
    #[serde(rename = "quotaUsageInBytes", default)]
    pub used: Option<u64>,
}

impl Quota {
    pub fn room(self) -> Option<u64> {
        self.size
            .map(|size| size.saturating_sub(self.used.unwrap_or(0)))
    }

    pub fn has_room_for(self, bytes: u64) -> bool {
        self.room().is_none_or(|room| bytes <= room)
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct MediaTypes {
    pub image: Vec<String>,
    pub video: Vec<String>,
    pub sidecar: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AcceptedFiles {
    pub extensions: Vec<String>,
    pub cloudflare: bool,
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
