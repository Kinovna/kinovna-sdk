//! Services the host (core) provides to extensions.
//! Extensions have no direct access to the database or to the server's secret keys.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::types::{ItemKind, ItemRef};
use crate::{ExtResult, async_trait};

/// View of the current settings snapshot (hot reload: every call sees the latest values).
pub trait SettingsView: Send + Sync {
    /// Setting value. For secret keys the decrypted value.
    fn get(&self, key: &str) -> Option<serde_json::Value>;

    fn get_str(&self, key: &str) -> Option<String> {
        self.get(key).and_then(|v| v.as_str().map(str::to_owned))
    }

    fn get_u64(&self, key: &str) -> Option<u64> {
        self.get(key).and_then(|v| v.as_u64())
    }

    fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(|v| v.as_bool())
    }
}

/// Key-value storage in the extension's namespace (table `plugin_kv`).
#[async_trait]
pub trait KvStore: Send + Sync {
    async fn get(&self, key: &str) -> ExtResult<Option<serde_json::Value>>;
    async fn set(&self, key: &str, value: serde_json::Value) -> ExtResult<()>;
    async fn delete(&self, key: &str) -> ExtResult<()>;
}

/// Host service the extension receives when the registry is built, but which is filled only after
/// the core starts (extensions are created before the server state).
pub struct HostCell<T: ?Sized> {
    inner: std::sync::OnceLock<std::sync::Arc<T>>,
}

impl<T: ?Sized> Default for HostCell<T> {
    fn default() -> Self {
        Self {
            inner: std::sync::OnceLock::new(),
        }
    }
}

impl<T: ?Sized> HostCell<T> {
    /// Fills the cell (only once; further calls are ignored).
    pub fn set(&self, value: std::sync::Arc<T>) {
        let _ = self.inner.set(value);
    }

    /// The service, or an error if the core is not running yet.
    pub fn get(&self) -> ExtResult<&std::sync::Arc<T>> {
        self.inner
            .get()
            .ok_or_else(|| crate::ExtError::Unavailable("host service is not ready".into()))
    }
}

/// Per-user extension settings (`plugin.<id>.*`, secret values decrypted).
#[async_trait]
pub trait UserSettings: Send + Sync {
    async fn get(&self, user_id: Uuid, key: &str) -> ExtResult<Option<serde_json::Value>>;
    /// Users who have the key filled in (e.g. a connected account).
    async fn users_with(&self, key: &str) -> ExtResult<Vec<Uuid>>;

    async fn get_str(&self, user_id: Uuid, key: &str) -> ExtResult<Option<String>> {
        Ok(self
            .get(user_id, key)
            .await?
            .and_then(|v| v.as_str().map(str::to_owned))
            .filter(|s| !s.is_empty()))
    }

    async fn get_bool(&self, user_id: Uuid, key: &str) -> ExtResult<Option<bool>> {
        Ok(self.get(user_id, key).await?.and_then(|v| v.as_bool()))
    }
}

/// Verification of user settings (e.g. login with a token). `values` = saved and unsaved
/// values of the group. Returns a message for the user ("Logged in as …").
#[async_trait]
pub trait UserSettingsCheck: Send + Sync {
    async fn check(
        &self,
        user_id: Uuid,
        values: &std::collections::HashMap<String, serde_json::Value>,
    ) -> ExtResult<String>;
}

/// State of the user's account link with the extension's service.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountState {
    #[default]
    Disconnected,
    /// Waiting for the code to be confirmed at the service.
    Pending,
    Connected,
    /// The code expired (start again).
    Expired,
    /// The user rejected the link at the service.
    Denied,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountStatus {
    pub state: AccountState,
    /// Account name at the service (for a linked one).
    #[serde(default)]
    pub account: Option<String>,
    /// Additional message for the user.
    #[serde(default)]
    pub message: Option<String>,
}

/// Start of linking (OAuth device flow): the user opens `verification_url`, enters `user_code`
/// and the client asks for the result every `interval` seconds (`poll`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountLinkStart {
    pub verification_url: String,
    pub user_code: String,
    /// Code validity in seconds.
    pub expires_in: u64,
    /// How often to ask for the result (seconds).
    pub interval: u64,
}

/// Linking the user's account with a service (login at the service instead of pasting a token).
#[async_trait]
pub trait AccountLink: Send + Sync {
    async fn status(&self, user_id: Uuid) -> ExtResult<AccountStatus>;
    async fn start(&self, user_id: Uuid) -> ExtResult<AccountLinkStart>;
    async fn poll(&self, user_id: Uuid) -> ExtResult<AccountStatus>;
    async fn disconnect(&self, user_id: Uuid) -> ExtResult<()>;
}

/// Title in the library index (movies, series and episodes with external IDs) – for bulk matching
/// in memory instead of a query for every title.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexedItem {
    pub id: Uuid,
    pub kind: crate::types::ItemKind,
    /// For an episode, the series.
    #[serde(default)]
    pub series_id: Option<Uuid>,
    #[serde(default)]
    pub season: Option<u16>,
    #[serde(default)]
    pub episode: Option<u16>,
    /// Last episode of a multi-episode file (`episode`–`episode_end`).
    #[serde(default)]
    pub episode_end: Option<u16>,
    /// Provider → ID (`tmdb`, `imdb`, `tvdb`, `trakt`…).
    #[serde(default)]
    pub external_ids: std::collections::BTreeMap<String, String>,
}

/// Library item with context for integrations: for an episode also the series.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemInfo {
    pub item: ItemRef,
    /// Series of the episode or season.
    pub series: Option<ItemRef>,
    pub duration_ms: Option<u64>,
}

/// Library file in a storage root with its title (`LibraryHost::library_files`): a plugin can
/// rename or move it via `host.files.move` (library paths are updated automatically).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryFile {
    pub file_id: Uuid,
    pub root_id: Uuid,
    /// Path relative to the root (`/` separator).
    pub rel_path: String,
    /// Version label (`4K HDR`, `1080p`…).
    pub label: Option<String>,
    /// Movie or episode (for an episode also the series with season and episode numbers).
    pub info: ItemInfo,
}

/// Item watched by the user.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchedItem {
    pub info: ItemInfo,
    #[serde(with = "time::serde::rfc3339")]
    pub watched_at: time::OffsetDateTime,
}

/// Watch state of an item for a user.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemProgress {
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub watched: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: time::OffsetDateTime,
}

/// Reading the library and watch state for extensions (without direct database access).
#[async_trait]
pub trait LibraryHost: Send + Sync {
    async fn item(&self, id: Uuid) -> ExtResult<Option<ItemInfo>>;
    /// Movie or series by external ID (`tmdb`, `imdb`, ...).
    async fn find(&self, kind: ItemKind, provider: &str, id: &str) -> ExtResult<Option<Uuid>>;
    /// Episode of a series by season and episode number.
    async fn episode(&self, series_id: Uuid, season: u16, episode: u16) -> ExtResult<Option<Uuid>>;
    /// Movies and episodes watched by the user, optionally only since a given moment.
    async fn watched(
        &self,
        user_id: Uuid,
        since: Option<time::OffsetDateTime>,
    ) -> ExtResult<Vec<WatchedItem>>;
    /// Movies and episodes the user marked as unwatched (`watched_at` = moment of the change).
    async fn unwatched(
        &self,
        user_id: Uuid,
        since: Option<time::OffsetDateTime>,
    ) -> ExtResult<Vec<WatchedItem>>;
    /// Partially watched movies and episodes (`watched_at` = last position change), optionally only since the given
    /// moment. The position is returned by `progress`.
    async fn in_progress(
        &self,
        _user_id: Uuid,
        _since: Option<time::OffsetDateTime>,
    ) -> ExtResult<Vec<WatchedItem>> {
        Ok(Vec::new())
    }
    /// Movies and series without an external provider ID, paged by ID (`after` = last
    /// ID of the previous page). For filling in the service's own IDs.
    async fn without_external_id(
        &self,
        _provider: &str,
        _after: Option<Uuid>,
        _limit: u32,
    ) -> ExtResult<Vec<ItemRef>> {
        Ok(Vec::new())
    }
    /// The whole library (movies, series, episodes with a file) with external IDs in one call.
    async fn index(&self) -> ExtResult<Vec<IndexedItem>> {
        Err(crate::ExtError::Unsupported("library index".into()))
    }
    /// Is the item watched by the user?
    async fn is_watched(&self, user_id: Uuid, item_id: Uuid) -> ExtResult<bool>;
    /// Watch state of an item (`None` = the user never started it).
    async fn progress(&self, user_id: Uuid, item_id: Uuid) -> ExtResult<Option<ItemProgress>>;
    /// Saves (`Some`) or deletes (`None`) an item's external ID at a provider (e.g. the service's own ID
    /// after matching). TMDB cannot be changed this way.
    async fn set_external_id(
        &self,
        origin: &str,
        item_id: Uuid,
        provider: &str,
        id: Option<&str>,
    ) -> ExtResult<()>;
    /// Playback position from another device or service (does not change watched).
    async fn set_position(
        &self,
        origin: &str,
        user_id: Uuid,
        item_id: Uuid,
        position_ms: u64,
    ) -> ExtResult<()>;
    /// Marks watched/unwatched on behalf of the extension `origin` (the event is not returned to it).
    async fn set_watched(
        &self,
        origin: &str,
        user_id: Uuid,
        item_id: Uuid,
        watched: bool,
    ) -> ExtResult<()>;
    /// Position from a service with the time the user had it at the service (`at`): it is used to order
    /// "Continue watching". `None` = now. The default implementation does not pass the time.
    async fn set_position_at(
        &self,
        origin: &str,
        user_id: Uuid,
        item_id: Uuid,
        position_ms: u64,
        _at: Option<time::OffsetDateTime>,
    ) -> ExtResult<()> {
        self.set_position(origin, user_id, item_id, position_ms)
            .await
    }
    /// Local library files with a title, paged by file ID (`after` = last ID
    /// of the previous page); `root_id` = only files in this root.
    async fn library_files(
        &self,
        _root_id: Option<Uuid>,
        _after: Option<Uuid>,
        _limit: u32,
    ) -> ExtResult<Vec<LibraryFile>> {
        Err(crate::ExtError::Unsupported(
            "library files are not supported".into(),
        ))
    }
    /// Local library files that the plugin `origin` has not yet processed for segments (intro,
    /// subtitles…), paged by file ID (`after` = last ID of the previous page).
    async fn segment_files(
        &self,
        _origin: &str,
        _after: Option<Uuid>,
        _limit: u32,
    ) -> ExtResult<Vec<crate::segments::SegmentFile>> {
        Err(crate::ExtError::Unsupported(
            "segments are not supported".into(),
        ))
    }
    /// Segments of a file from the plugin `origin` (replace its earlier ones; empty list = the file
    /// was processed without segments and will not be offered again).
    async fn set_segments(
        &self,
        _origin: &str,
        _file_id: Uuid,
        _segments: Vec<crate::segments::MediaSegment>,
    ) -> ExtResult<()> {
        Err(crate::ExtError::Unsupported(
            "segments are not supported".into(),
        ))
    }
    /// Watched from a service with the watch time at the service (`at`, orders "Next episode").
    /// `None` = now. The default implementation does not pass the time.
    async fn set_watched_at(
        &self,
        origin: &str,
        user_id: Uuid,
        item_id: Uuid,
        watched: bool,
        _at: Option<time::OffsetDateTime>,
    ) -> ExtResult<()> {
        self.set_watched(origin, user_id, item_id, watched).await
    }
}
