//! Import into the library on behalf of an extension (e.g. synchronization from another media server):
//! the title is created from TMDB (or an existing one is found), the file from the storage root is analyzed
//! and added as a version of a movie or episode – the same as a manual addition in the administration.
//! The path always goes through the storage root and the core's path check, an extension never gives
//! an absolute path.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::types::ItemKind;
use crate::{ExtResult, async_trait};

/// File to import.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImportRequest {
    /// `movie` or `series` (for a series `season` and `episode` are required).
    pub kind: ItemKind,
    /// TMDB ID of the movie or series.
    pub tmdb_id: u32,
    #[serde(default)]
    pub season: Option<u16>,
    #[serde(default)]
    pub episode: Option<u16>,
    pub root_id: Uuid,
    /// Path to the video file relative to the root (`/` separator).
    pub rel_path: String,
    /// Version label (otherwise suggested from the analysis, e.g. "4K HDR").
    #[serde(default)]
    pub label: Option<String>,
    /// A metadata source other than TMDB (`imdb`…) and the title ID there; `tmdb_id` is then not used.
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub external_id: Option<String>,
    /// Air date of the episode (`YYYY-MM-DD`). When the season and number do not match the metadata
    /// (the source numbers differently, e.g. by TVDB), the episode is found by date.
    #[serde(default)]
    pub air_date: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportStatus {
    /// The file was added as a new version.
    Added,
    /// The file is already in the library (same root and path), nothing changed.
    Exists,
}

/// Import result.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImportOutcome {
    pub status: ImportStatus,
    /// Movie or series.
    pub title_id: Uuid,
    /// Item the file belongs to (movie or episode).
    pub item_id: Uuid,
    pub file_id: Uuid,
    /// The title was newly created by the import.
    pub created_title: bool,
}

/// Import into the library (permission `library.import`).
#[async_trait]
pub trait LibraryImport: Send + Sync {
    async fn import(&self, origin: &str, request: ImportRequest) -> ExtResult<ImportOutcome>;
}

/// Kinovna user (for matching with accounts in another service, permission `users.read`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct UserSummary {
    pub id: Uuid,
    pub username: String,
    pub disabled: bool,
    /// Account the profile belongs to (`None` = the account's main user).
    #[serde(default)]
    pub owner_id: Option<Uuid>,
    /// Access until (subscription); `None` = unrestricted. Profiles take the account's value.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub access_until: Option<OffsetDateTime>,
}

/// List of users for extensions.
#[async_trait]
pub trait UserDirectory: Send + Sync {
    async fn users(&self) -> ExtResult<Vec<UserSummary>>;

    /// Sets the access until (subscription) of an account and its profiles; `None` = unrestricted
    /// (permission `users.access`).
    async fn set_access(&self, user_id: Uuid, until: Option<OffsetDateTime>) -> ExtResult<()>;
}
