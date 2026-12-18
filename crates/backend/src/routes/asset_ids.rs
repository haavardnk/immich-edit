use std::collections::HashSet;

use uuid::Uuid;

use crate::asset_key::AssetKey;
use crate::error::AppError;

pub fn unique_sources(keys: &[AssetKey], max: usize) -> Result<Vec<Uuid>, AppError> {
    let mut seen = HashSet::with_capacity(keys.len());
    let sources: Vec<Uuid> = keys
        .iter()
        .map(AssetKey::source)
        .filter(|source| seen.insert(*source))
        .collect();
    match sources.len() {
        0 => Err(AppError::BadRequest("no assets".into())),
        n if n > max => Err(AppError::BadRequest(format!("at most {max} assets"))),
        _ => Ok(sources),
    }
}
