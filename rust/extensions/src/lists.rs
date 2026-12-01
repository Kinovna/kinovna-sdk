//! User lists (favorites, watchlist, custom) for extensions: reading, creating and editing
//! on behalf of the extension (e.g. synchronization with a service that also has lists).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{ExtResult, async_trait};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListKind {
    /// Favorites (one per user).
    Favorites,
    /// Watchlist (one per user).
    Watchlist,
    /// Custom list.
    Custom,
}

impl ListKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Favorites => "favorites",
            Self::Watchlist => "watchlist",
            Self::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "favorites" => Some(Self::Favorites),
            "watchlist" => Some(Self::Watchlist),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListInfo {
    pub id: Uuid,
    pub user_id: Uuid,
    pub kind: ListKind,
    pub name: String,
    pub description: String,
    /// Extension the list is linked to (e.g. `histra`).
    pub source: Option<String>,
    /// List ID at the extension's service.
    pub external_id: Option<String>,
    pub item_count: u64,
}

/// New or linked list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListSpec {
    pub kind: ListKind,
    /// Name of a custom list (ignored for favorites and watchlist).
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// List ID at the extension's service (linking; for custom lists the list is found by it).
    pub external_id: Option<String>,
}

/// User lists for extensions. Changes are made on behalf of the extension `origin` (the event is not returned to it).
#[async_trait]
pub trait ListsHost: Send + Sync {
    /// User's lists.
    async fn lists(&self, user_id: Uuid) -> ExtResult<Vec<ListInfo>>;
    /// List items in order.
    async fn list_items(&self, list_id: Uuid) -> ExtResult<Vec<Uuid>>;
    /// Finds a list (a system one by kind, a custom one by `origin` + `external_id`), otherwise
    /// creates it; for a found list it fills in the link to the extension.
    async fn ensure_list(&self, origin: &str, user_id: Uuid, spec: ListSpec)
    -> ExtResult<ListInfo>;
    /// Links an existing list to the extension's service (`None` = remove the link).
    async fn link_list(
        &self,
        origin: &str,
        list_id: Uuid,
        external_id: Option<&str>,
    ) -> ExtResult<()>;
    /// Adds an item to the end of the list (leaves an already present one).
    async fn add_to_list(&self, origin: &str, list_id: Uuid, item_id: Uuid) -> ExtResult<()>;
    async fn remove_from_list(&self, origin: &str, list_id: Uuid, item_id: Uuid) -> ExtResult<()>;
}
