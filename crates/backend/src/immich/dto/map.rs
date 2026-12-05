use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const NO_LOCATION: (f64, f64) = (0.0, 0.0);

pub(super) fn is_no_location(lat: f64, lon: f64) -> bool {
    lat == NO_LOCATION.0 && lon == NO_LOCATION.1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapMarker {
    pub id: Uuid,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
}

impl MapMarker {
    pub fn is_located(&self) -> bool {
        !is_no_location(self.lat, self.lon)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceName {
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
}
