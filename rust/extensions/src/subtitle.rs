//! Subtitle search and download (no built-in implementation yet).

use serde::{Deserialize, Serialize};

use crate::types::{FileRef, ItemRef, Lang};
use crate::{ExtResult, async_trait};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleCandidate {
    pub provider: String,
    /// Identifier within the provider.
    pub id: String,
    pub lang: Lang,
    pub title: String,
    pub format: String,
    pub is_forced: bool,
    pub is_sdh: bool,
    /// Match with a specific release (hash, file name).
    pub release_match: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleFile {
    pub file_name: String,
    pub format: String,
    pub lang: Lang,
    pub data: Vec<u8>,
}

#[async_trait]
pub trait SubtitleProvider: Send + Sync {
    fn id(&self) -> &str;
    async fn search(
        &self,
        item: &ItemRef,
        file: &FileRef,
        langs: &[Lang],
    ) -> ExtResult<Vec<SubtitleCandidate>>;
    async fn download(&self, candidate: &SubtitleCandidate) -> ExtResult<SubtitleFile>;
}
