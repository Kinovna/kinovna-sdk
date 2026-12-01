//! Plugin pages: a plugin's web UI that the web and desktop show in an isolated frame.
//! Login and permissions for the page are enforced by the server, data goes only through [`PageHandler`].

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ExtResult;
use crate::types::UserCtx;

/// Where a plugin page appears in the web and desktop menu.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PageArea {
    /// Extensions section (plugin pages).
    #[default]
    Extensions,
    /// Main menu (under Library and Lists).
    User,
    /// Administration menu (after the Kinovna pages).
    Admin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageDef {
    pub id: String,
    pub title: String,
    /// Lucide icon name, empty = the plugin's default icon.
    pub icon: String,
    pub area: PageArea,
    /// Order in the section (smaller first, then by name).
    pub order: i32,
    /// Full key of the permission required for the page (`plugin.<id>.<permission>`).
    pub permission: String,
    /// Entry file in the plugin's `ui/` folder.
    pub entry: String,
}

/// Handler of calls from plugin page UIs.
#[async_trait::async_trait]
pub trait PageHandler: Send + Sync {
    async fn call(
        &self,
        ctx: &UserCtx,
        page: &str,
        method: &str,
        params: Value,
    ) -> ExtResult<Value>;
}

/// Pages of one plugin.
#[derive(Clone)]
pub struct PluginPages {
    pub plugin_name: String,
    pub pages: Vec<PageDef>,
    pub handler: Arc<dyn PageHandler>,
}

impl PluginPages {
    pub fn page(&self, id: &str) -> Option<&PageDef> {
        self.pages.iter().find(|p| p.id == id)
    }
}
