use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserName {
    pub id: Uuid,
    pub name: String,
    #[serde(
        rename = "avatarColor",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub avatar_color: Option<String>,
}
