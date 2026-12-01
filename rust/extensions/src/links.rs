//! Sources from services (e.g. Webshare): the library stores only a link to the file at the service
//! (`reference`), the direct download link is valid for a limited time and the extension creates it only on use,
//! with the account of the user who is playing. Otherwise the source behaves like a direct HTTP link (Range, analysis,
//! HLS, delivery via redirect).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{ExtResult, async_trait};

/// Kind of source the extension supports (a tab in adding files).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LinkSourceSpec {
    /// Unique ID (`webshare`).
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Hint for the links field (`https://webshare.cz/#/file/…`).
    #[serde(default)]
    pub placeholder: String,
    /// Files may be password-protected (the form offers a password).
    #[serde(default)]
    pub password: bool,
}

/// Direct link to a file at the service.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResolvedLink {
    /// Link to the file at the service that gets stored (ID, possibly the file password); on the next
    /// resolution it arrives as `input`. The core stores it encrypted.
    pub reference: serde_json::Value,
    /// Direct download link (Range).
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    /// How long the link is valid (seconds), `None` = unknown.
    #[serde(default)]
    pub expires_in: Option<u64>,
    /// File name (name parser, download).
    #[serde(default)]
    pub file_name: Option<String>,
    /// File page at the service (shown on the title version).
    #[serde(default)]
    pub page_url: Option<String>,
}

/// Extension that converts links of its service to direct links.
#[async_trait]
pub trait LinkResolver: Send + Sync {
    fn sources(&self) -> &[LinkSourceSpec];
    /// `input` = user input when adding (`{ "link", "password" }`) or the stored
    /// `reference`. `user_id` = who is playing (their account at the service); `None` = background job
    /// (file check, analysis) – the extension uses any available account.
    async fn resolve(
        &self,
        source: &str,
        user_id: Option<Uuid>,
        input: &serde_json::Value,
    ) -> ExtResult<ResolvedLink>;
}
