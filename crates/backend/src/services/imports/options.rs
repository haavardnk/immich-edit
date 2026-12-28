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

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ImportLook {
    pub id: Uuid,
    pub amount: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pairs {
    #[default]
    Stack,
    Separate,
    Raw,
    Jpeg,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportOptions {
    pub album_ids: Vec<Uuid>,
    pub tag_ids: Vec<Uuid>,
    pub preset: Option<ImportLook>,
    pub filename_template: Option<String>,
    pub pairs: Pairs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportPreset {
    pub id: Uuid,
    pub name: String,
    pub options: ImportOptions,
}
