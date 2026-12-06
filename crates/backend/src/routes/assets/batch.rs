use axum::Json;
use axum::http::StatusCode;
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::asset_key::AssetKey;
use crate::error::AppError;
use crate::immich::ImmichError;
use crate::immich::dto::{AssetSummary, NO_LOCATION};
use crate::routes::assets::capture_time::{checked_shift, checked_zone};
use crate::routes::auth::AuthCtx;
use crate::routes::map::checked_point;

const MAX_LOCATION_ASSETS: usize = 1000;
const MAX_SUMMARIES: usize = 100;
const SUMMARY_CONCURRENCY: usize = 8;
const LOCATION_CONCURRENCY: usize = 4;

fn sources(ids: &[AssetKey], max: usize) -> Result<Vec<Uuid>, AppError> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("no assets".into()));
    }
    if ids.len() > max {
        return Err(AppError::BadRequest("too many assets".into()));
    }
    let mut sources: Vec<Uuid> = Vec::with_capacity(ids.len());
    for id in ids {
        if !sources.contains(&id.source()) {
            sources.push(id.source());
        }
    }
    Ok(sources)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdsBody {
    ids: Vec<AssetKey>,
}

pub async fn remove_location(
    ctx: AuthCtx,
    Json(body): Json<IdsBody>,
) -> Result<StatusCode, AppError> {
    let ids = sources(&body.ids, MAX_LOCATION_ASSETS)?;
    let (latitude, longitude) = NO_LOCATION;
    let update = serde_json::json!({ "ids": ids, "latitude": latitude, "longitude": longitude });
    ctx.immich.update_assets(&update).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LocatedAsset {
    id: AssetKey,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    minutes: Option<i64>,
    #[serde(default)]
    time_zone: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocationsBody {
    items: Vec<LocatedAsset>,
}

#[derive(Serialize)]
pub struct LocationsResult {
    failed: Vec<Uuid>,
}

#[derive(PartialEq)]
struct TimePin {
    minutes: i64,
    time_zone: String,
}

struct PointGroup {
    latitude: f64,
    longitude: f64,
    pin: Option<TimePin>,
    ids: Vec<Uuid>,
}

impl PointGroup {
    fn update(&self) -> serde_json::Value {
        let mut update = serde_json::json!({
            "ids": self.ids,
            "latitude": self.latitude,
            "longitude": self.longitude
        });
        if let Some(pin) = &self.pin {
            update["dateTimeRelative"] = serde_json::json!(pin.minutes);
            update["timeZone"] = serde_json::json!(pin.time_zone);
        }
        update
    }
}

fn checked_pin(
    minutes: Option<i64>,
    time_zone: Option<String>,
) -> Result<Option<TimePin>, AppError> {
    match (minutes, checked_zone(time_zone)?) {
        (None, None) => Ok(None),
        (Some(minutes), Some(time_zone)) => Ok(Some(TimePin {
            minutes: checked_shift(minutes)?,
            time_zone,
        })),
        _ => Err(AppError::BadRequest(
            "a kept time needs both minutes and its time zone".into(),
        )),
    }
}

fn point_groups(items: Vec<LocatedAsset>) -> Result<Vec<PointGroup>, AppError> {
    if items.is_empty() {
        return Err(AppError::BadRequest("no assets".into()));
    }
    if items.len() > MAX_LOCATION_ASSETS {
        return Err(AppError::BadRequest("too many assets".into()));
    }
    let mut seen: Vec<Uuid> = Vec::with_capacity(items.len());
    let mut groups: Vec<PointGroup> = Vec::new();
    for item in items {
        let (latitude, longitude) = checked_point(item.latitude, item.longitude)?;
        let pin = checked_pin(item.minutes, item.time_zone)?;
        let source = item.id.source();
        if seen.contains(&source) {
            continue;
        }
        seen.push(source);
        let same = |group: &&mut PointGroup| {
            group.latitude.to_bits() == latitude.to_bits()
                && group.longitude.to_bits() == longitude.to_bits()
                && group.pin == pin
        };
        match groups.iter_mut().find(same) {
            Some(group) => group.ids.push(source),
            None => groups.push(PointGroup {
                latitude,
                longitude,
                pin,
                ids: vec![source],
            }),
        }
    }
    Ok(groups)
}

pub async fn locations(
    ctx: AuthCtx,
    Json(body): Json<LocationsBody>,
) -> Result<Json<LocationsResult>, AppError> {
    let groups = point_groups(body.items)?;
    let mut failed: Vec<Uuid> = Vec::new();
    let mut first_error: Option<ImmichError> = None;
    let mut written = 0usize;
    for chunk in groups.chunks(LOCATION_CONCURRENCY) {
        let results = join_all(chunk.iter().map(|group| {
            let update = group.update();
            let immich = ctx.immich.clone();
            async move { immich.update_assets(&update).await }
        }))
        .await;
        for (group, result) in chunk.iter().zip(results) {
            match result {
                Ok(()) => written += group.ids.len(),
                Err(err) => {
                    failed.extend(&group.ids);
                    first_error.get_or_insert(err);
                }
            }
        }
    }
    match first_error {
        Some(err) if written == 0 => Err(err.into()),
        _ => Ok(Json(LocationsResult { failed })),
    }
}

pub async fn summaries(
    ctx: AuthCtx,
    Json(body): Json<IdsBody>,
) -> Result<Json<Vec<AssetSummary>>, AppError> {
    let ids = sources(&body.ids, MAX_SUMMARIES)?;
    let mut found: Vec<AssetSummary> = Vec::with_capacity(ids.len());
    for chunk in ids.chunks(SUMMARY_CONCURRENCY) {
        let results = join_all(chunk.iter().map(|id| ctx.immich.asset_summary(*id))).await;
        for result in results {
            match result {
                Ok(asset) if asset.is_browsable() => found.push(asset),
                Ok(_) | Err(ImmichError::NotFound) => {}
                Err(err) => return Err(err.into()),
            }
        }
    }
    Ok(Json(found))
}
