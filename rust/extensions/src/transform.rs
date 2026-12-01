//! Stream transformation: decoding the encoded header of a source
//! (docs/rozsiritelnost-pluginy.md, ch. 8). Range, cache and passthrough are handled by the core
//! (`TransformedSource`), the implementation works only with the header and must be deterministic.

use serde::{Deserialize, Serialize};

use crate::source::SourceInfo;
use crate::types::JsonSchema;
use crate::{ExtResult, async_trait};

/// Transformation configuration (keys, IV, parameters) from encrypted storage.
/// The implementation never logs it or returns it in errors, hence `Debug` hides the value.
#[derive(Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TransformConfig(pub serde_json::Value);

impl std::fmt::Debug for TransformConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TransformConfig(<redacted>)")
    }
}

/// Layout: `source[encoded_head_len..] == output[decoded_head_len..]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformLayout {
    pub encoded_head_len: u64,
    pub decoded_head_len: u64,
}

#[async_trait]
pub trait StreamTransform: Send + Sync {
    fn id(&self) -> &str;
    fn config_schema(&self) -> JsonSchema;
    /// Optional automatic detection by the beginning of the file.
    fn detect(&self, _head: &[u8]) -> bool {
        false
    }
    async fn layout(
        &self,
        cfg: &TransformConfig,
        src: &SourceInfo,
        head: &[u8],
    ) -> ExtResult<TransformLayout>;
    /// Input = `encoded_head_len` B, output = `decoded_head_len` B.
    async fn decode_head(&self, cfg: &TransformConfig, encoded: &[u8]) -> ExtResult<Vec<u8>>;
}
