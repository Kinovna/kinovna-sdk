//! Files in storage roots for extensions (e.g. the file manager). Every path goes through
//! the core's path check (`resolve_in_root`), writing only to roots marked as writable.
//! The core propagates moves of library files into the title versions.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{ExtResult, async_trait};

/// Storage root visible to the extension.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StorageRoot {
    pub id: Uuid,
    pub name: String,
    /// Writing is allowed (otherwise read-only).
    pub writable: bool,
    /// Storage folder on the server (`/data/media`): the file manager uses it to recognize
    /// a pasted full path.
    #[serde(default)]
    pub path: String,
}

/// Library title the file belongs to (title version).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LibraryLink {
    pub item_id: Uuid,
    pub file_id: Uuid,
    pub title: String,
}

/// Folder item.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileEntry {
    pub name: String,
    /// Relative path in the root with the `/` separator.
    pub path: String,
    pub dir: bool,
    pub size: Option<u64>,
    #[serde(with = "time::serde::rfc3339::option", default)]
    pub modified: Option<OffsetDateTime>,
    /// The file is a version of a title in the library (`None` for folders).
    #[serde(default)]
    pub library: Option<LibraryLink>,
}

/// Where to move a file or folder (same or another root).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileTarget {
    pub root_id: Uuid,
    pub path: String,
}

/// Open file upload: the data is sent by the user's browser in parts directly to the server
/// (`PUT /api/v1/uploads/{id}`), the plugin does not relay it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UploadTicket {
    pub id: Uuid,
    /// Resulting relative path in the root.
    pub path: String,
    pub size: u64,
}

/// File content (the beginning, at most `max_bytes`), base64 for transfer in JSON.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileContent {
    /// Full file size.
    pub size: u64,
    pub data_base64: String,
    /// The file is larger than the limit, the content is only its beginning.
    pub truncated: bool,
}

/// Media track (video, audio, subtitles…).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct MediaStream {
    pub index: i32,
    /// `video`, `audio`, `subtitle`, `attachment`
    pub kind: String,
    pub codec: String,
    /// Commercial codec name (`Dolby TrueHD with Dolby Atmos`).
    #[serde(default)]
    pub codec_name: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub bitrate: Option<i64>,
    #[serde(default)]
    pub width: Option<i32>,
    #[serde(default)]
    pub height: Option<i32>,
    #[serde(default)]
    pub frame_rate: Option<f64>,
    #[serde(default)]
    pub bit_depth: Option<i16>,
    /// `HDR10`, `Dolby Vision`…
    #[serde(default)]
    pub hdr: Vec<String>,
    #[serde(default)]
    pub channels: Option<i16>,
    #[serde(default)]
    pub channel_layout: Option<String>,
    #[serde(default)]
    pub sample_rate: Option<i32>,
    pub default: bool,
    pub forced: bool,
    /// Subtitles for the deaf and hard of hearing.
    pub sdh: bool,
    pub commentary: bool,
}

/// External subtitles or audio next to the video (same base name).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExternalTrackFile {
    pub path: String,
    /// `subtitle` or `audio`
    pub kind: String,
    pub codec: String,
    #[serde(default)]
    pub language: Option<String>,
    pub forced: bool,
    pub sdh: bool,
}

/// Media analysis (ffprobe and MediaInfo).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct MediaInfo {
    #[serde(default)]
    pub container: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<i64>,
    #[serde(default)]
    pub bitrate: Option<i64>,
    pub chapters: i16,
    pub streams: Vec<MediaStream>,
    pub external: Vec<ExternalTrackFile>,
}

/// Text of a subtitle track (`host.files.subtitle_text`): WebVTT, or ASS for ASS/SSA tracks.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubtitleText {
    /// `vtt` or `ass`.
    pub format: String,
    pub text: String,
}

#[async_trait]
pub trait FilesHost: Send + Sync {
    /// Active storage roots.
    async fn roots(&self) -> ExtResult<Vec<StorageRoot>>;
    /// Folder content (`path` empty = root), folders first, then by name.
    async fn list(&self, root_id: Uuid, path: &str) -> ExtResult<Vec<FileEntry>>;
    async fn stat(&self, root_id: Uuid, path: &str) -> ExtResult<FileEntry>;
    /// New folder (the parent must exist).
    async fn mkdir(&self, origin: &str, root_id: Uuid, path: &str) -> ExtResult<FileEntry>;
    /// Move or rename; across disks copy and delete the original. The target must not exist.
    async fn move_to(&self, origin: &str, from: FileTarget, to: FileTarget)
    -> ExtResult<FileEntry>;
    /// Delete a file or folder (`recursive` = with its content). Title versions at that path are
    /// removed from the library (the title remains).
    async fn delete(
        &self,
        origin: &str,
        root_id: Uuid,
        path: &str,
        recursive: bool,
    ) -> ExtResult<()>;
    /// Beginning of a file (at most `max_bytes`).
    async fn read(&self, _root_id: Uuid, _path: &str, _max_bytes: u64) -> ExtResult<FileContent> {
        Err(crate::ExtError::Unsupported("files.read".into()))
    }
    /// Write a file (new or overwrite) in a writable root; not library files.
    async fn write(
        &self,
        _origin: &str,
        _root_id: Uuid,
        _path: &str,
        _data: Vec<u8>,
    ) -> ExtResult<FileEntry> {
        Err(crate::ExtError::Unsupported("files.write".into()))
    }
    /// Opens an upload of a new file `target` (missing path folders are created) for
    /// user `user_id`; the data is sent by their browser. The target must not exist.
    async fn upload(
        &self,
        _origin: &str,
        _user_id: Uuid,
        _target: FileTarget,
        _size: u64,
    ) -> ExtResult<UploadTicket> {
        Err(crate::ExtError::Unsupported("files.upload".into()))
    }
    /// Media analysis: container, tracks (language, codec, subtitles) and external tracks next to the file.
    async fn media_info(&self, _root_id: Uuid, _path: &str) -> ExtResult<MediaInfo> {
        Err(crate::ExtError::Unsupported("files.media_info".into()))
    }
    /// Text of a subtitle track of a version (embedded or external, `track_ref` from
    /// [`crate::ui::TrackTarget`]), converted by the server; picture subtitles are `Invalid`.
    async fn subtitle_text(&self, _track_ref: &str) -> ExtResult<SubtitleText> {
        Err(crate::ExtError::Unsupported("files.subtitle_text".into()))
    }
}
