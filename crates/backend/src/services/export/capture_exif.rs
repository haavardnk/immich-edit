use chrono::{DateTime, Datelike, FixedOffset, Timelike};
use raw_pipeline::metadata::{Corrections, Description, Location, Taken, WallTime};

use crate::immich::dto::AssetDetail;

const MAX_OFFSET_MINUTES: i64 = 14 * 60;

fn parsed(value: Option<&str>) -> Option<DateTime<FixedOffset>> {
    value.and_then(|v| DateTime::parse_from_rfc3339(v).ok())
}

fn offset_minutes(wall: DateTime<FixedOffset>, original: DateTime<FixedOffset>) -> Option<i64> {
    let seconds = (wall.naive_utc() - original.naive_utc()).num_seconds();
    let minutes = (seconds as f64 / 60.0).round() as i64;
    (minutes.abs() <= MAX_OFFSET_MINUTES).then_some(minutes)
}

fn taken(asset: &AssetDetail) -> Option<Taken> {
    let exif = asset.exif_info.as_ref();
    let original = parsed(exif.and_then(|e| e.date_time_original.as_deref()));
    let local = parsed(asset.local_date_time.as_deref());
    let wall = local.or(original)?;
    let zoned = exif.is_some_and(|e| e.time_zone.as_deref().is_some_and(|z| !z.is_empty()));
    let offset_minutes = match (zoned, local, original) {
        (true, Some(local), Some(original)) => offset_minutes(local, original),
        _ => None,
    };
    let stamp = wall.naive_utc();
    Some(Taken {
        wall: WallTime {
            year: stamp.year(),
            month: stamp.month(),
            day: stamp.day(),
            hour: stamp.hour(),
            minute: stamp.minute(),
            second: stamp.second(),
        },
        millis: wall.nanosecond() / 1_000_000,
        offset_minutes,
    })
}

fn location(asset: &AssetDetail) -> Location {
    let Some(exif) = asset.exif_info.as_ref() else {
        return Location::Keep;
    };
    match (exif.latitude, exif.longitude) {
        (Some(latitude), Some(longitude)) => Location::Set {
            latitude,
            longitude,
        },
        _ if asset.width.is_some() => Location::Remove,
        _ => Location::Keep,
    }
}

fn description(asset: &AssetDetail) -> Description {
    let Some(exif) = asset.exif_info.as_ref() else {
        return Description::Keep;
    };
    match exif.description.as_deref().map(str::trim) {
        Some(text) if !text.is_empty() => Description::Set(text.to_string()),
        _ => Description::Clear,
    }
}

pub fn corrections(asset: &AssetDetail) -> Corrections {
    Corrections {
        taken: taken(asset),
        location: location(asset),
        description: description(asset),
        ..Corrections::default()
    }
}

#[cfg(test)]
mod tests;
