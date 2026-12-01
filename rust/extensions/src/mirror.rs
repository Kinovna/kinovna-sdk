//! 1:1 copy of a library from another media server (Jellyfin): title, season, episode and file
//! exactly as the source has them — numbering, names, descriptions, dates, images and file tracks.
//! Nothing is matched again via TMDB and the file is not analyzed again; refreshing metadata from TMDB
//! does not change the adopted titles (the title's metadata source is that server).
//!
//! The path to the file always goes through the storage root and the core's path check.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::types::ItemKind;
use crate::{ExtResult, async_trait};

/// Image from the source (downloaded by the core, a change is detected by the address).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MirrorImage {
    /// `poster`, `backdrop`, `logo`, `still`.
    pub kind: String,
    pub url: String,
}

/// Texts and data of an item from the source (title, season, episode).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MirrorMeta {
    /// Item ID at the source (e.g. Jellyfin), used to find the item next time.
    pub source_id: String,
    pub title: String,
    #[serde(default)]
    pub original_title: Option<String>,
    #[serde(default)]
    pub overview: Option<String>,
    #[serde(default)]
    pub year: Option<u16>,
    /// Date of first premiere or airing (`YYYY-MM-DD`).
    #[serde(default)]
    pub air_date: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    /// Rating 0–10.
    #[serde(default)]
    pub rating: Option<f32>,
    #[serde(default)]
    pub runtime_minutes: Option<u16>,
    #[serde(default)]
    pub images: Vec<MirrorImage>,
}

/// Movie or series.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MirrorTitle {
    /// `movie` or `series`.
    pub kind: ItemKind,
    pub meta: MirrorMeta,
    /// External IDs (`tmdb`, `imdb`, `tvdb`…): links and connection to a title already in the library
    /// (it is adopted), nothing is matched again by them.
    #[serde(default)]
    pub external_ids: BTreeMap<String, String>,
}

/// Season of a series in the source numbering.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MirrorSeason {
    pub number: u16,
    pub meta: MirrorMeta,
}

/// Episode in the source numbering (`number_end` = multi-episode file).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MirrorEpisode {
    pub number: u16,
    #[serde(default)]
    pub number_end: Option<u16>,
    pub meta: MirrorMeta,
}

/// File track according to the source (instead of ffprobe analysis).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MirrorStream {
    pub index: i32,
    /// `video`, `audio`, `subtitle`.
    pub kind: String,
    /// Codec in ffprobe nomenclature (`h264`, `hevc`, `eac3`, `subrip`, `hdmv_pgs_subtitle`…).
    pub codec: String,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub bitrate: Option<i64>,
    /// ISO 639-2 (`cze`, `eng`).
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub default: bool,
    #[serde(default)]
    pub forced: bool,
    #[serde(default)]
    pub sdh: bool,
    // video
    #[serde(default)]
    pub width: Option<i32>,
    #[serde(default)]
    pub height: Option<i32>,
    #[serde(default)]
    pub frame_rate: Option<f64>,
    #[serde(default)]
    pub bit_depth: Option<i16>,
    /// `yuv420p10le`…
    #[serde(default)]
    pub pixel_format: Option<String>,
    #[serde(default)]
    pub interlaced: bool,
    #[serde(default)]
    pub color_primaries: Option<String>,
    #[serde(default)]
    pub color_transfer: Option<String>,
    #[serde(default)]
    pub color_matrix: Option<String>,
    /// `hdr10`, `hdr10plus`, `hlg`, `dv`.
    #[serde(default)]
    pub hdr: Vec<String>,
    #[serde(default)]
    pub dv_profile: Option<i16>,
    #[serde(default)]
    pub dv_level: Option<i16>,
    #[serde(default)]
    pub dv_bl_compat: Option<i16>,
    // audio
    #[serde(default)]
    pub channels: Option<i16>,
    #[serde(default)]
    pub channel_layout: Option<String>,
    #[serde(default)]
    pub sample_rate: Option<i32>,
    /// `atmos`, `dtsx`, `auro3d` (empty = no spatial format).
    #[serde(default)]
    pub spatial: Option<String>,
    #[serde(default)]
    pub lossless: Option<bool>,
}

/// File (version of a title or episode) with data from the source.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MirrorFile {
    pub root_id: Uuid,
    /// Path relative to the root (`/` separator).
    pub rel_path: String,
    #[serde(default)]
    pub size: Option<u64>,
    /// `mkv`, `mp4`…
    #[serde(default)]
    pub container: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<i64>,
    #[serde(default)]
    pub bitrate: Option<i64>,
    #[serde(default)]
    pub chapters: i16,
    #[serde(default)]
    pub streams: Vec<MirrorStream>,
    /// When the file appeared at the source (ordering "Recently added"), `None` = now.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub added_at: Option<time::OffsetDateTime>,
}

/// One source file with its title (and season and episode for a series).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MirrorRequest {
    pub title: MirrorTitle,
    #[serde(default)]
    pub season: Option<MirrorSeason>,
    #[serde(default)]
    pub episode: Option<MirrorEpisode>,
    pub file: MirrorFile,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MirrorStatus {
    /// The file was added to the library.
    Added,
    /// The file was in the library, items were updated (possibly the file was moved
    /// to another item according to the source).
    Updated,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MirrorOutcome {
    pub status: MirrorStatus,
    /// Movie or series.
    pub title_id: Uuid,
    /// Season (for a series).
    #[serde(default)]
    pub season_id: Option<Uuid>,
    /// Movie or episode the file belongs to.
    pub item_id: Uuid,
    pub file_id: Uuid,
}

/// Library copy from the source (permission `library.import`).
#[async_trait]
pub trait LibraryMirror: Send + Sync {
    /// Adopts the file with its title (season, episode) from the source.
    async fn mirror(&self, origin: &str, request: MirrorRequest) -> ExtResult<MirrorOutcome>;
    /// Finished title: seasons and episodes that the source does not have and that have no file (a remnant of the earlier
    /// structure from TMDB) are deleted. Returns the number of deleted items.
    async fn finish_title(&self, origin: &str, title_id: Uuid) -> ExtResult<u32>;
}
