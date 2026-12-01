//! Shared extension interface types.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Library item kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Movie,
    Series,
    Season,
    Episode,
}

/// Language in the form BCP 47 (`cs-CZ`, `en-US`) or ISO 639-2 (`cze`) depending on the context.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Lang(pub String);

impl Lang {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Identifier in an external metadata source, e.g. `{provider: "tmdb", kind: movie, id: "438631"}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExternalId {
    pub provider: String,
    pub kind: ItemKind,
    pub id: String,
}

/// JSON schema (draft 2020-12) for forms generated in the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct JsonSchema(pub serde_json::Value);

/// Reference to a library item passed to extensions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemRef {
    pub id: Uuid,
    pub kind: ItemKind,
    pub title: String,
    pub year: Option<u16>,
    pub season_number: Option<u16>,
    pub episode_number: Option<u16>,
    pub external_ids: Vec<ExternalId>,
}

/// Reference to a file (version) of an item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileRef {
    pub id: Uuid,
    pub item_id: Uuid,
    /// File name without a path (for searching subtitles by release name).
    pub file_name: Option<String>,
    pub size: Option<u64>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Admin,
    User,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::User => "user",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "admin" => Some(Self::Admin),
            "user" => Some(Self::User),
            _ => None,
        }
    }
}

/// Context of the logged-in user.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserCtx {
    pub user_id: Uuid,
    pub role: Role,
    pub device_id: Option<Uuid>,
    /// Preferred UI language.
    pub lang: Option<Lang>,
    /// User permissions (specific keys, e.g. `plugin.trakt.use`, `library.manage`).
    #[serde(default)]
    pub permissions: Vec<String>,
}

impl UserCtx {
    pub fn can(&self, permission: &str) -> bool {
        self.role == Role::Admin || self.permissions.iter().any(|p| p == permission)
    }
}
