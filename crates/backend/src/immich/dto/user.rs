use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::text::or_empty;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserName {
    pub id: Uuid,
    #[serde(default, deserialize_with = "or_empty")]
    pub name: String,
    #[serde(
        rename = "avatarColor",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub avatar_color: Option<String>,
}
