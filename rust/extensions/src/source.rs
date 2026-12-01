//! Media source type (built-in: `local`, `http`).

use std::pin::Pin;

use bytes::Bytes;
use futures_core::Stream;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::types::JsonSchema;
use crate::{ExtResult, async_trait};

/// Byte stream (without loading the whole file into memory).
pub type ByteStream = Pin<Box<dyn Stream<Item = std::io::Result<Bytes>> + Send>>;

/// Byte range `start..=end` (`end = None` means to the end).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByteRange {
    pub start: u64,
    pub end: Option<u64>,
}

/// Source description entered by the user when adding it (configuration per `config_schema`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceSpec {
    pub kind: String,
    pub config: serde_json::Value,
}

/// Stored source. Secret values in `config` are decrypted by the core.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredSource {
    pub media_file_id: Uuid,
    pub kind: String,
    pub config: serde_json::Value,
    pub size: Option<u64>,
    pub etag: Option<String>,
}

/// Source verification result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceInfo {
    pub size: Option<u64>,
    pub supports_range: bool,
    pub content_type: Option<String>,
    pub etag: Option<String>,
    /// Unix timestamp of the last change.
    pub modified_at: Option<i64>,
    /// File name for the name parser (last segment of the path or URL).
    pub file_name: Option<String>,
    pub warnings: Vec<String>,
}

/// Input for ffmpeg/ffprobe/MediaInfo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FfmpegInput {
    /// File path or URL.
    pub input: String,
    /// Options before `-i` (e.g. `-headers`, `-reconnect`).
    pub pre_input_args: Vec<String>,
    /// The input is a network one (for timeouts and seek warnings).
    pub is_network: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceStatus {
    Ok,
    Missing,
    Unreachable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceHealth {
    pub status: SourceStatus,
    /// Changed size, mtime or ETag: it needs to be analyzed again.
    pub changed: bool,
    pub info: Option<SourceInfo>,
}

#[async_trait]
pub trait SourceProvider: Send + Sync {
    /// Source type identifier stored in `media_files.source_kind`.
    fn kind(&self) -> &str;
    /// Form in the UI when adding a source.
    fn config_schema(&self) -> JsonSchema;
    async fn validate(&self, spec: &SourceSpec) -> ExtResult<SourceInfo>;
    async fn open(&self, src: &StoredSource, range: Option<ByteRange>) -> ExtResult<ByteStream>;
    fn ffmpeg_input(&self, src: &StoredSource) -> ExtResult<FfmpegInput>;
    /// Public URL for delivery by redirect (`delivery_mode = redirect`). `None` = the source
    /// must be delivered through the server (local file, source with headers).
    fn redirect_url(&self, _src: &StoredSource) -> Option<String> {
        None
    }
    async fn health(&self, src: &StoredSource) -> ExtResult<SourceHealth>;
}
