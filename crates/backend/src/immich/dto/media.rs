use serde::{Deserialize, Deserializer};

pub(super) fn lenient_millis<'de, D: Deserializer<'de>>(de: D) -> Result<Option<u32>, D::Error> {
    let value = serde_json::Value::deserialize(de)?;
    Ok(value
        .as_f64()
        .filter(|ms| ms.is_finite() && *ms >= 0.0 && *ms <= f64::from(u32::MAX))
        .map(|ms| ms.round() as u32))
}
