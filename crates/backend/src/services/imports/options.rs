use raw_pipeline::metadata::Credit;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::Destination;
use crate::services::file_names::{NameRules, Token};

pub const IMPORT_NAMES: NameRules = NameRules {
    default: "{name}",
    tokens: &[
        ("name", Token::Name),
        ("date", Token::Date),
        ("seq", Token::Seq),
    ],
};

const MAX_IDS: usize = 100;
const MAX_CREDIT_CHARS: usize = 200;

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
    pub creator: Option<String>,
    pub copyright: Option<String>,
    pub destination: Option<Destination>,
}

impl ImportOptions {
    pub fn check(&self) -> Result<(), String> {
        if self.album_ids.len() > MAX_IDS || self.tag_ids.len() > MAX_IDS {
            return Err(format!("import options: at most {MAX_IDS} albums or tags"));
        }
        if let Some(destination) = &self.destination {
            destination.check()?;
        }
        let credits = [&self.creator, &self.copyright];
        if credits
            .into_iter()
            .flatten()
            .any(|text| text.chars().count() > MAX_CREDIT_CHARS || text.contains(char::is_control))
        {
            return Err(format!(
                "import options: creator and copyright take one line of at most {MAX_CREDIT_CHARS} characters"
            ));
        }
        IMPORT_NAMES
            .parse(self.filename_template.as_deref())
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    pub fn credit(&self) -> Credit {
        let filled = |text: &Option<String>| {
            let text = text.as_deref()?.trim();
            (!text.is_empty()).then(|| text.to_string())
        };
        Credit {
            creator: filled(&self.creator),
            copyright: filled(&self.copyright),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportPreset {
    pub id: Uuid,
    pub name: String,
    pub options: ImportOptions,
}
