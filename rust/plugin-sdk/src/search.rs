//! Searching files by part of the name in storages (`host.files.list` breadth-first) – for plugins
//! with file selection (Files, Media editing…), so each does not have its own copy.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use kinovna_extensions::files::{FileEntry, FilesHost};
use kinovna_extensions::{ExtError, ExtResult};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Search parameters from the UI: `root_id` + `path` = only this folder and subfolders,
/// without `root_id` all storages.
#[derive(Debug, Clone, Deserialize)]
pub struct SearchParams {
    #[serde(default)]
    pub root_id: Option<Uuid>,
    /// Folder to search from (empty = the whole storage).
    #[serde(default)]
    pub path: String,
    pub query: String,
}

/// Hit: an item and the storage it is in.
#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub root_id: Uuid,
    #[serde(flatten)]
    pub entry: FileEntry,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub entries: Vec<SearchHit>,
    /// The search ended at the limit (of results, folders or time); these are not all hits.
    pub truncated: bool,
}

/// At most this many hits and searched folders; the search fits into the limit of a call from the UI.
const MAX_RESULTS: usize = 200;
const MAX_DIRS: usize = 5000;
const MAX_TIME: Duration = Duration::from_secs(40);

/// Search by part of the name (case-insensitive) in a folder and subfolders,
/// or in all storages; breadth-first, so closer hits come first.
pub async fn search_files<H: FilesHost + ?Sized>(
    host: &H,
    p: SearchParams,
) -> ExtResult<SearchResult> {
    let needle = p.query.trim().to_lowercase();
    if needle.chars().count() < 2 {
        return Err(ExtError::Invalid("enter at least 2 characters".into()));
    }
    let mut queue: VecDeque<(Uuid, String)> = match p.root_id {
        Some(root) => VecDeque::from([(root, p.path)]),
        None => host
            .roots()
            .await?
            .into_iter()
            .map(|r| (r.id, String::new()))
            .collect(),
    };
    let started = Instant::now();
    let mut entries = Vec::new();
    let mut visited = 0;
    while let Some((root_id, dir)) = queue.pop_front() {
        if visited >= MAX_DIRS || started.elapsed() > MAX_TIME {
            return Ok(SearchResult {
                entries,
                truncated: true,
            });
        }
        visited += 1;
        // an unreadable subfolder (or an unavailable storage) does not stop the search
        let Ok(list) = host.list(root_id, &dir).await else {
            continue;
        };
        for entry in list {
            if entry.dir {
                queue.push_back((root_id, entry.path.clone()));
            }
            if entry.name.to_lowercase().contains(&needle) {
                entries.push(SearchHit { root_id, entry });
                if entries.len() >= MAX_RESULTS {
                    return Ok(SearchResult {
                        entries,
                        truncated: true,
                    });
                }
            }
        }
    }
    Ok(SearchResult {
        entries,
        truncated: false,
    })
}
