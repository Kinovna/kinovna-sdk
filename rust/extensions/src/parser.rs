//! File name parsing (server specification 5.7). Parsers are chained by priority.

use serde::{Deserialize, Serialize};

use crate::types::ItemKind;
use crate::{ExtResult, async_trait};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedName {
    /// `movie` or `episode`.
    pub kind_hint: Option<ItemKind>,
    pub title: String,
    pub year: Option<u16>,
    pub season: Option<u16>,
    pub episode: Option<u16>,
    pub episode_end: Option<u16>,
    /// Extended, Director's Cut, Remastered...
    pub edition: Option<String>,
    /// 2160p, 1080p...
    pub resolution: Option<String>,
    /// BluRay, WEB-DL, REMUX...
    pub source_tags: Vec<String>,
}

pub trait NameParser: Send + Sync {
    fn id(&self) -> &str;
    /// A higher priority is tried first.
    fn priority(&self) -> i32;
    /// `None` = pass to the next parser.
    fn parse(&self, path: &str) -> Option<ParsedName>;
}

/// Name parser from a plugin (`capabilities.parser`, call `parser.parse`): tried by
/// priority together with the built-in ones (the built-in one has priority 0, a plugin with a higher priority
/// takes precedence). `None` = pass to the next parser.
#[async_trait]
pub trait PluginNameParser: Send + Sync {
    fn id(&self) -> &str;
    fn priority(&self) -> i32;
    async fn parse(&self, path: &str) -> ExtResult<Option<ParsedName>>;
}

/// Name parser supplied by a plugin (`capabilities.parser`). The plugin builds it via
/// [`ParserSpec::new`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ParserSpec {
    /// Order among parsers: a higher one is tried first (the built-in parser has 0).
    #[serde(default)]
    pub priority: i32,
}

impl ParserSpec {
    pub fn new(priority: i32) -> Self {
        Self { priority }
    }
}
