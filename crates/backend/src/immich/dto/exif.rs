use serde::{Deserialize, Deserializer, Serialize};

use super::map::is_no_location;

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

impl ExifInfo {
    fn without_removed_location(mut self) -> Self {
        if let (Some(lat), Some(lon)) = (self.latitude, self.longitude)
            && is_no_location(lat, lon)
        {
            self.latitude = None;
            self.longitude = None;
            self.city = None;
            self.state = None;
            self.country = None;
        }
        self
    }
}

pub(super) fn located<'de, D: Deserializer<'de>>(de: D) -> Result<Option<ExifInfo>, D::Error> {
    Ok(Option::<ExifInfo>::deserialize(de)?.map(ExifInfo::without_removed_location))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::immich::dto::{AssetDetail, AssetSummary};

    fn exif_of(value: serde_json::Value) -> serde_json::Value {
        let summary: AssetSummary = serde_json::from_value(json!({
            "id": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "exifInfo": value
        }))
        .unwrap();
        serde_json::to_value(summary.exif_info).unwrap()
    }

    #[test]
    fn a_removed_location_reads_as_no_location_and_no_place() {
        let exif = exif_of(json!({
            "latitude": 0.0,
            "longitude": 0.0,
            "city": "Bergen",
            "state": "Vestland",
            "country": "Norway",
            "make": "SONY"
        }));
        assert_eq!(exif["latitude"], json!(null));
        assert_eq!(exif["longitude"], json!(null));
        assert_eq!(exif["city"], json!(null));
        assert_eq!(exif["country"], json!(null));
        assert_eq!(exif["make"], json!("SONY"));
    }

    #[test]
    fn a_real_location_on_the_equator_or_the_meridian_is_kept() {
        let equator = exif_of(json!({ "latitude": 0.0, "longitude": 9.7, "country": "Gabon" }));
        assert_eq!(equator["longitude"], json!(9.7));
        assert_eq!(equator["country"], json!("Gabon"));
        let meridian = exif_of(json!({ "latitude": 51.48, "longitude": 0.0 }));
        assert_eq!(meridian["latitude"], json!(51.48));
    }

    #[test]
    fn missing_or_null_exif_stays_absent() {
        assert_eq!(exif_of(json!(null)), json!(null));
        let detail: AssetDetail =
            serde_json::from_value(json!({ "id": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee" }))
                .unwrap();
        assert!(detail.exif_info.is_none());
    }

    #[test]
    fn asset_detail_drops_a_removed_location_too() {
        let detail: AssetDetail = serde_json::from_value(json!({
            "id": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "exifInfo": { "latitude": 0, "longitude": 0, "city": "Bergen" }
        }))
        .unwrap();
        let exif = detail.exif_info.unwrap();
        assert!(exif.latitude.is_none() && exif.city.is_none());
    }
}
