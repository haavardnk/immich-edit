use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::services::file_names::{NameRules, Token};

pub const IMPORT_NAMES: NameRules = NameRules {
    default: "{name}",
    tokens: &[
        ("name", Token::Name),
        ("date", Token::Date),
        ("seq", Token::Seq),
    ],
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ImportPreset {
    pub id: Uuid,
    pub amount: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportOptions {
    pub album_ids: Vec<Uuid>,
    pub tag_ids: Vec<Uuid>,
    pub preset: Option<ImportPreset>,
    pub filename_template: Option<String>,
    pub stack_pairs: bool,
}
