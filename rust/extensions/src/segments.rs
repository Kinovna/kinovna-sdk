//! Segments in media (intro, recap, end credits…): a plugin detects them (file analysis,
//! a segment database by title) and stores them via `LibraryHost::set_segments`, the client then offers
//! skipping. A segment belongs to a file (versions differ in times).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::host::ItemInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SegmentKind {
    /// Opening theme.
    Intro,
    /// "Previously on".
    Recap,
    /// End credits.
    Credits,
    /// Preview of the next episode.
    Preview,
    /// Advertisement.
    Commercial,
}

impl SegmentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Intro => "intro",
            Self::Recap => "recap",
            Self::Credits => "credits",
            Self::Preview => "preview",
            Self::Commercial => "commercial",
        }
    }
}

/// Segment in file time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaSegment {
    pub kind: SegmentKind,
    pub start_ms: u64,
    pub end_ms: u64,
}

/// Library file for segment analysis (`LibraryHost::segment_files`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentFile {
    pub file_id: Uuid,
    /// Movie or episode (for an episode also the series with external IDs, season and episode numbers).
    pub info: ItemInfo,
    /// Absolute path of the file on the server (the plugin runs on the same machine).
    pub path: String,
    pub duration_ms: Option<u64>,
}
