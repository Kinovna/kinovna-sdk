//! SDK for Kinovna plugins in Rust.
//!
//! A plugin is a standalone program: it implements [`Plugin`] and calls [`run`] in `main`. The server
//! starts it, talks to it over stdin/stdout using the protocol from [`protocol`], and the plugin calls the host API via
//! [`Host`] (the same traits as the built-in extensions: `LibraryHost`, `UserSettings`, `KvStore`).
//!
//! ```ignore
//! struct Hello;
//!
//! #[kinovna_plugin_sdk::async_trait]
//! impl kinovna_plugin_sdk::Plugin for Hello {
//!     fn info(&self) -> PluginInfo { /* id, name, version, capabilities */ }
//! }
//!
//! fn main() {
//!     kinovna_plugin_sdk::run(Hello);
//! }
//! ```

pub mod folders;
pub mod index;
pub mod kit;
pub mod protocol;
pub mod search;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use kinovna_extensions::events::DomainEvent;
pub use kinovna_extensions::files::{
    ExternalTrackFile, FileContent, FileEntry, FileTarget, FilesHost, LibraryLink, MediaInfo,
    MediaStream, StorageRoot, SubtitleText, UploadTicket,
};
use kinovna_extensions::host::{
    IndexedItem, ItemInfo, ItemProgress, KvStore, LibraryHost, UserSettings, WatchedItem,
};
pub use kinovna_extensions::import::{
    ImportOutcome, ImportRequest, ImportStatus, LibraryImport, UserDirectory, UserSummary,
};
use kinovna_extensions::lists::{ListInfo, ListSpec, ListsHost};
pub use kinovna_extensions::metadata::{
    Credit, CreditKind, CreditPerson, EpisodeMetadata, ExternalIdSpec, ImageKind, ImageRef,
    ItemMetadata, MetadataCandidate, MetadataSpec, PersonMetadata, SearchQuery, SeasonMetadata,
};
pub use kinovna_extensions::mirror::{
    LibraryMirror, MirrorEpisode, MirrorFile, MirrorImage, MirrorMeta, MirrorOutcome,
    MirrorRequest, MirrorSeason, MirrorStatus, MirrorStream, MirrorTitle,
};
pub use kinovna_extensions::notify::{Notifier, Notify};
use kinovna_extensions::subtitle::{SubtitleCandidate, SubtitleFile};
use kinovna_extensions::tasks::TaskOutcome;
use kinovna_extensions::types::{ExternalId, FileRef, ItemKind, ItemRef, Lang, UserCtx};
use kinovna_extensions::ui::{ActionResult, UiAction, UiBlock};
pub use kinovna_extensions::ui::{TrackAction, TrackTarget};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use time::OffsetDateTime;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{Mutex, mpsc, oneshot};
use uuid::Uuid;

pub use kinovna_extensions::host::{AccountLinkStart, AccountState, AccountStatus, LibraryFile};
pub use kinovna_extensions::links::{LinkSourceSpec, ResolvedLink};
pub use kinovna_extensions::parser::{ParsedName, ParserSpec};
pub use kinovna_extensions::playback::RemotePosition;
pub use kinovna_extensions::segments::{MediaSegment, SegmentFile, SegmentKind};
pub use kinovna_extensions::{ExtError, ExtResult, async_trait};
pub use protocol::{
    Capabilities, PageArea, PageSpec, PermissionSpec, PluginInfo, SectionSpec, SettingKind,
    SettingSpec, TaskSpec, UiCallParams, VisibleIfSpec,
};

use protocol::{InitializeParams, Message, RpcError, codes, host as h, methods};

/// Running a scheduled job.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct TaskRun {
    pub task_id: String,
    /// Run ID for progress reporting ([`Host::progress`]).
    pub run_id: Uuid,
}

/// Plugin. All methods except [`Plugin::info`] have a default implementation, the plugin overrides only
/// what it announces in [`Capabilities`].
#[async_trait]
pub trait Plugin: Send + Sync + 'static {
    fn info(&self) -> PluginInfo;

    /// The server is ready (after `initialize`).
    async fn started(&self, _host: &Host) -> ExtResult<()> {
        Ok(())
    }

    async fn on_event(&self, _host: &Host, _event: DomainEvent) -> ExtResult<()> {
        Ok(())
    }

    async fn home_blocks(&self, _host: &Host, _ctx: UserCtx) -> ExtResult<Vec<UiBlock>> {
        Ok(Vec::new())
    }

    /// Buttons in the title detail (`capabilities.item_actions`), see docs/pluginy.md
    /// "Item actions". Called on every detail load with a 10 s limit – only in-memory
    /// state, no network. Actions may change according to the state (after `ActionResult.refresh` they are
    /// loaded again). Icons: `bookmark`, `bookmark-plus`, `captions`, `check`, `download`,
    /// `flag`, `heart`, `list-plus`, `refresh`, `share`, `star`. `input_schema` = form
    /// (an enum with `x-enum-labels`); TV shows only actions without it.
    async fn item_actions(
        &self,
        _host: &Host,
        _ctx: UserCtx,
        _item: ItemRef,
    ) -> ExtResult<Vec<UiAction>> {
        Ok(Vec::new())
    }

    /// Click on an action; `input` = form values from `input_schema`. 10 s limit: run longer
    /// work in the background, wait a moment and otherwise return an "still running" message with
    /// `refresh: true` (see `plugins/search/src/streams.rs`). The result cannot open
    /// another page, only show `message` and refresh the detail.
    async fn invoke_action(
        &self,
        _host: &Host,
        _ctx: UserCtx,
        _action_id: String,
        _item: ItemRef,
        _input: Value,
    ) -> ExtResult<ActionResult> {
        Err(ExtError::NotFound)
    }

    /// Actions on the tracks of the title's versions (`capabilities.track_actions`): the web shows them
    /// in the version's track list next to every track of the action's `kinds`. Same rules as
    /// [`Plugin::item_actions`] (10 s, in-memory state only).
    async fn track_actions(
        &self,
        _host: &Host,
        _ctx: UserCtx,
        _item: ItemRef,
    ) -> ExtResult<Vec<TrackAction>> {
        Ok(Vec::new())
    }

    /// Click on a track action; `track` = the version and the track (readable as text through
    /// `host.files.subtitle_text`). 10 s limit like [`Plugin::invoke_action`].
    async fn invoke_track_action(
        &self,
        _host: &Host,
        _ctx: UserCtx,
        _action_id: String,
        _item: ItemRef,
        _track: TrackTarget,
        _input: Value,
    ) -> ExtResult<ActionResult> {
        Err(ExtError::NotFound)
    }

    async fn run_task(&self, _host: &Host, _task: TaskRun) -> ExtResult<TaskOutcome> {
        Err(ExtError::NotFound)
    }

    /// Verification of user settings (values including unsaved changes). Returns a message for the user.
    async fn check_user_settings(
        &self,
        _host: &Host,
        _user_id: Uuid,
        _values: HashMap<String, Value>,
    ) -> ExtResult<String> {
        Err(ExtError::Unsupported("no check".into()))
    }

    /// Title position at the service for resuming (`capabilities.resume`); called when
    /// playback starts, should answer quickly.
    async fn resume_position(
        &self,
        _host: &Host,
        _user_id: Uuid,
        _item: ItemInfo,
    ) -> ExtResult<Option<RemotePosition>> {
        Ok(None)
    }

    /// State of the user's account link (`capabilities.account_link`).
    async fn account_status(&self, _host: &Host, _user_id: Uuid) -> ExtResult<AccountStatus> {
        Err(ExtError::Unsupported("no account link".into()))
    }

    /// Start of account linking (a code for the user).
    async fn account_start(&self, _host: &Host, _user_id: Uuid) -> ExtResult<AccountLinkStart> {
        Err(ExtError::Unsupported("no account link".into()))
    }

    /// Linking result (the client asks repeatedly while it is `pending`).
    async fn account_poll(&self, _host: &Host, _user_id: Uuid) -> ExtResult<AccountStatus> {
        Err(ExtError::Unsupported("no account link".into()))
    }

    /// Unlinking the account (forget the login).
    async fn account_disconnect(&self, _host: &Host, _user_id: Uuid) -> ExtResult<()> {
        Err(ExtError::Unsupported("no account link".into()))
    }

    async fn subtitles_search(
        &self,
        _host: &Host,
        _item: ItemRef,
        _file: FileRef,
        _langs: Vec<Lang>,
    ) -> ExtResult<Vec<SubtitleCandidate>> {
        Ok(Vec::new())
    }

    async fn subtitles_download(
        &self,
        _host: &Host,
        _candidate: SubtitleCandidate,
    ) -> ExtResult<SubtitleFile> {
        Err(ExtError::NotFound)
    }

    /// Metadata source (`capabilities.metadata`): searching titles.
    async fn metadata_search(
        &self,
        _host: &Host,
        _query: SearchQuery,
    ) -> ExtResult<Vec<MetadataCandidate>> {
        Err(ExtError::Unsupported("no metadata".into()))
    }

    /// Title with seasons and episodes in language `lang`.
    async fn metadata_fetch(
        &self,
        _host: &Host,
        _id: ExternalId,
        _lang: Lang,
    ) -> ExtResult<ItemMetadata> {
        Err(ExtError::Unsupported("no metadata".into()))
    }

    async fn metadata_images(&self, _host: &Host, _id: ExternalId) -> ExtResult<Vec<ImageRef>> {
        Ok(Vec::new())
    }

    /// File name recognition (`capabilities.parser`): `None` = pass to the next parser.
    async fn parse_name(&self, _host: &Host, _path: String) -> ExtResult<Option<ParsedName>> {
        Ok(None)
    }

    /// Person details from the cast (`capabilities.metadata.people`).
    async fn metadata_person(
        &self,
        _host: &Host,
        _id: String,
        _lang: Lang,
    ) -> ExtResult<PersonMetadata> {
        Err(ExtError::Unsupported("no people".into()))
    }

    /// Call from the plugin page web UI (`capabilities.pages`). The server has already verified the login
    /// and the permission for the page; `ctx` says who is calling (finer-grained rights are checked by the plugin itself).
    async fn ui_call(&self, _host: &Host, _call: UiCallParams) -> ExtResult<Value> {
        Err(ExtError::Unsupported("plugin has no pages".into()))
    }

    /// Link to a file at a service → direct link (`capabilities.sources`). `input` is the user input
    /// when adding, or a previously returned `reference`; `user_id` = who is playing
    /// (`None` = background job, any account is used).
    async fn resolve_link(
        &self,
        _host: &Host,
        _source: String,
        _user_id: Option<Uuid>,
        _input: Value,
    ) -> ExtResult<ResolvedLink> {
        Err(ExtError::Unsupported("plugin has no sources".into()))
    }
}

// ---------- errors over the protocol ----------

/// Extension error → protocol error (`data.kind` preserves the kind).
pub fn to_rpc(err: &ExtError) -> RpcError {
    let kind = match err {
        ExtError::NotFound => "not_found",
        ExtError::Invalid(_) => "invalid",
        ExtError::NotConfigured(_) => "not_configured",
        ExtError::Unauthorized(_) => "unauthorized",
        ExtError::Unavailable(_) => "unavailable",
        ExtError::Unsupported(_) => "unsupported",
        _ => "other",
    };
    RpcError {
        code: codes::EXTENSION,
        message: err.to_string(),
        data: Some(json!({ "kind": kind })),
    }
}

/// Protocol error → extension error.
pub fn from_rpc(err: RpcError) -> ExtError {
    let kind = err
        .data
        .as_ref()
        .and_then(|d| d.get("kind"))
        .and_then(|k| k.as_str())
        .unwrap_or("other");
    match (err.code, kind) {
        (codes::PERMISSION_DENIED, _) => ExtError::Unauthorized(err.message),
        (_, "not_found") => ExtError::NotFound,
        (_, "invalid") => ExtError::Invalid(err.message),
        (_, "not_configured") => ExtError::NotConfigured(err.message),
        (_, "unauthorized") => ExtError::Unauthorized(err.message),
        (_, "unavailable") => ExtError::Unavailable(err.message),
        (_, "unsupported") => ExtError::Unsupported(err.message),
        _ => ExtError::Other(err.message),
    }
}

fn param<T: DeserializeOwned>(params: Value, name: &str) -> Result<T, RpcError> {
    let v = params.get(name).cloned().unwrap_or(Value::Null);
    serde_json::from_value(v).map_err(|e| RpcError {
        code: codes::INVALID_PARAMS,
        message: format!("invalid parameter {name}: {e}"),
        data: None,
    })
}

// ---------- connection ----------

type Pending = Mutex<HashMap<u64, oneshot::Sender<Result<Value, RpcError>>>>;

/// Bidirectional connection over stdin/stdout.
struct Link {
    out: mpsc::UnboundedSender<Message>,
    pending: Pending,
    next_id: AtomicU64,
}

/// Server host API. Cheap to clone.
#[derive(Clone)]
pub struct Host {
    link: Arc<Link>,
}

impl Host {
    /// Generic host API call.
    pub async fn call(&self, method: &str, params: Value) -> ExtResult<Value> {
        let id = self.link.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.link.pending.lock().await.insert(id, tx);
        self.link
            .out
            .send(Message::request(id, method, params))
            .map_err(|_| ExtError::Unavailable("server connection closed".into()))?;
        rx.await
            .map_err(|_| ExtError::Unavailable("server connection closed".into()))?
            .map_err(from_rpc)
    }

    /// Library items in a state (watched, unmarked, partially watched) changed since `since`.
    async fn items_since(
        &self,
        method: &str,
        user_id: Uuid,
        since: Option<OffsetDateTime>,
    ) -> ExtResult<Vec<WatchedItem>> {
        let since = since.and_then(|s| {
            s.format(&time::format_description::well_known::Rfc3339)
                .ok()
        });
        self.call_as(method, json!({ "user_id": user_id, "since": since }))
            .await
    }

    async fn call_as<T: DeserializeOwned>(&self, method: &str, params: Value) -> ExtResult<T> {
        let v = self.call(method, params).await?;
        serde_json::from_value(v)
            .map_err(|e| ExtError::Other(format!("unexpected host response: {e}")))
    }

    /// Plugin settings for the whole server (`plugin.<id>.*`).
    pub async fn setting(&self, key: &str) -> ExtResult<Option<Value>> {
        self.call_as(h::SETTING, json!({ "key": key })).await
    }

    pub async fn setting_str(&self, key: &str) -> ExtResult<Option<String>> {
        Ok(self
            .setting(key)
            .await?
            .and_then(|v| v.as_str().map(str::to_owned))
            .filter(|s| !s.is_empty()))
    }

    /// Progress of a scheduled job (0–1).
    pub async fn progress(&self, run_id: Uuid, progress: f64) {
        let _ = self
            .call(
                h::TASK_PROGRESS,
                json!({ "run_id": run_id, "progress": progress }),
            )
            .await;
    }

    /// Message to the server log (`error`, `warn`, `info`, `debug`).
    pub async fn log(&self, level: &str, message: &str) {
        let _ = self
            .call(h::LOG, json!({ "level": level, "message": message }))
            .await;
    }
}

#[async_trait]
impl kinovna_extensions::system::SystemHost for Host {
    /// Read operations go through `host.system.read`, the others through `host.system.manage`
    /// (`kinovna_extensions::system::ops`); the user's own permissions apply.
    async fn call(&self, user_id: Uuid, op: &str, params: Value) -> ExtResult<Value> {
        let method = if kinovna_extensions::system::ops::READ.contains(&op) {
            h::SYSTEM_READ
        } else {
            h::SYSTEM_MANAGE
        };
        Host::call(
            self,
            method,
            json!({ "user_id": user_id, "op": op, "params": params }),
        )
        .await
    }
}

#[async_trait]
impl FilesHost for Host {
    async fn roots(&self) -> ExtResult<Vec<StorageRoot>> {
        self.call_as(h::FILES_ROOTS, json!({})).await
    }
    async fn list(&self, root_id: Uuid, path: &str) -> ExtResult<Vec<FileEntry>> {
        self.call_as(h::FILES_LIST, json!({ "root_id": root_id, "path": path }))
            .await
    }
    async fn stat(&self, root_id: Uuid, path: &str) -> ExtResult<FileEntry> {
        self.call_as(h::FILES_STAT, json!({ "root_id": root_id, "path": path }))
            .await
    }
    /// The server fills in `origin` itself (the plugin ID).
    async fn mkdir(&self, _origin: &str, root_id: Uuid, path: &str) -> ExtResult<FileEntry> {
        self.call_as(h::FILES_MKDIR, json!({ "root_id": root_id, "path": path }))
            .await
    }
    async fn move_to(
        &self,
        _origin: &str,
        from: FileTarget,
        to: FileTarget,
    ) -> ExtResult<FileEntry> {
        self.call_as(h::FILES_MOVE, json!({ "from": from, "to": to }))
            .await
    }
    async fn delete(
        &self,
        _origin: &str,
        root_id: Uuid,
        path: &str,
        recursive: bool,
    ) -> ExtResult<()> {
        self.call(
            h::FILES_DELETE,
            json!({ "root_id": root_id, "path": path, "recursive": recursive }),
        )
        .await
        .map(|_| ())
    }
    async fn read(&self, root_id: Uuid, path: &str, max_bytes: u64) -> ExtResult<FileContent> {
        self.call_as(
            h::FILES_READ,
            json!({ "root_id": root_id, "path": path, "max_bytes": max_bytes }),
        )
        .await
    }
    /// The server fills in `origin` itself (the plugin ID).
    async fn write(
        &self,
        _origin: &str,
        root_id: Uuid,
        path: &str,
        data: Vec<u8>,
    ) -> ExtResult<FileEntry> {
        let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, data);
        self.call_as(
            h::FILES_WRITE,
            json!({ "root_id": root_id, "path": path, "data_base64": data }),
        )
        .await
    }
    /// The server fills in `origin` itself (the plugin ID).
    async fn upload(
        &self,
        _origin: &str,
        user_id: Uuid,
        target: FileTarget,
        size: u64,
    ) -> ExtResult<UploadTicket> {
        self.call_as(
            h::FILES_UPLOAD,
            json!({ "user_id": user_id, "target": target, "size": size }),
        )
        .await
    }
    async fn media_info(&self, root_id: Uuid, path: &str) -> ExtResult<MediaInfo> {
        self.call_as(
            h::FILES_MEDIA_INFO,
            json!({ "root_id": root_id, "path": path }),
        )
        .await
    }
    async fn subtitle_text(&self, track_ref: &str) -> ExtResult<SubtitleText> {
        self.call_as(h::FILES_SUBTITLE_TEXT, json!({ "track_ref": track_ref }))
            .await
    }
}

#[async_trait]
impl LibraryImport for Host {
    /// The server fills in `origin` itself (the plugin ID).
    async fn import(&self, _origin: &str, request: ImportRequest) -> ExtResult<ImportOutcome> {
        self.call_as(h::LIBRARY_IMPORT, json!({ "request": request }))
            .await
    }
}

#[async_trait]
impl LibraryMirror for Host {
    /// The server fills in `origin` itself (the plugin ID).
    async fn mirror(&self, _origin: &str, request: MirrorRequest) -> ExtResult<MirrorOutcome> {
        self.call_as(h::LIBRARY_MIRROR, json!({ "request": request }))
            .await
    }
    async fn finish_title(&self, _origin: &str, title_id: Uuid) -> ExtResult<u32> {
        self.call_as(h::LIBRARY_MIRROR_FINISH, json!({ "title_id": title_id }))
            .await
    }
}

#[async_trait]
impl UserDirectory for Host {
    async fn users(&self) -> ExtResult<Vec<UserSummary>> {
        self.call_as(h::USERS_LIST, json!({})).await
    }
    async fn set_access(
        &self,
        user_id: Uuid,
        until: Option<time::OffsetDateTime>,
    ) -> ExtResult<()> {
        let until = until
            .map(|t| t.format(&time::format_description::well_known::Rfc3339))
            .transpose()
            .map_err(|e| ExtError::Invalid(e.to_string()))?;
        self.call(
            h::USERS_SET_ACCESS,
            json!({ "user_id": user_id, "until": until }),
        )
        .await
        .map(|_| ())
    }
}

/// Notifications to users (permission `notifications`); `source` is filled in by the server according to the plugin.
#[async_trait]
impl Notifier for Host {
    async fn notify(&self, _source: &str, notify: Notify) -> ExtResult<u32> {
        self.call_as(h::NOTIFY, serde_json::to_value(notify).unwrap_or_default())
            .await
    }
}

#[async_trait]
impl KvStore for Host {
    async fn get(&self, key: &str) -> ExtResult<Option<Value>> {
        self.call_as(h::KV_GET, json!({ "key": key })).await
    }
    async fn set(&self, key: &str, value: Value) -> ExtResult<()> {
        self.call(h::KV_SET, json!({ "key": key, "value": value }))
            .await
            .map(|_| ())
    }
    async fn delete(&self, key: &str) -> ExtResult<()> {
        self.call(h::KV_DELETE, json!({ "key": key }))
            .await
            .map(|_| ())
    }
}

#[async_trait]
impl UserSettings for Host {
    async fn get(&self, user_id: Uuid, key: &str) -> ExtResult<Option<Value>> {
        self.call_as(h::USER_SETTING, json!({ "user_id": user_id, "key": key }))
            .await
    }
    async fn users_with(&self, key: &str) -> ExtResult<Vec<Uuid>> {
        self.call_as(h::USERS_WITH, json!({ "key": key })).await
    }
}

#[async_trait]
impl ListsHost for Host {
    async fn lists(&self, user_id: Uuid) -> ExtResult<Vec<ListInfo>> {
        self.call_as(h::LISTS, json!({ "user_id": user_id })).await
    }
    async fn list_items(&self, list_id: Uuid) -> ExtResult<Vec<Uuid>> {
        self.call_as(h::LIST_ITEMS, json!({ "list_id": list_id }))
            .await
    }
    async fn ensure_list(
        &self,
        _origin: &str,
        user_id: Uuid,
        spec: ListSpec,
    ) -> ExtResult<ListInfo> {
        self.call_as(h::LIST_ENSURE, json!({ "user_id": user_id, "spec": spec }))
            .await
    }
    async fn link_list(
        &self,
        _origin: &str,
        list_id: Uuid,
        external_id: Option<&str>,
    ) -> ExtResult<()> {
        self.call(
            h::LIST_LINK,
            json!({ "list_id": list_id, "external_id": external_id }),
        )
        .await
        .map(|_| ())
    }
    async fn add_to_list(&self, _origin: &str, list_id: Uuid, item_id: Uuid) -> ExtResult<()> {
        self.call(
            h::LIST_ADD,
            json!({ "list_id": list_id, "item_id": item_id }),
        )
        .await
        .map(|_| ())
    }
    async fn remove_from_list(&self, _origin: &str, list_id: Uuid, item_id: Uuid) -> ExtResult<()> {
        self.call(
            h::LIST_REMOVE,
            json!({ "list_id": list_id, "item_id": item_id }),
        )
        .await
        .map(|_| ())
    }
}

#[async_trait]
impl LibraryHost for Host {
    async fn item(&self, id: Uuid) -> ExtResult<Option<ItemInfo>> {
        self.call_as(h::LIBRARY_ITEM, json!({ "id": id })).await
    }
    async fn find(&self, kind: ItemKind, provider: &str, id: &str) -> ExtResult<Option<Uuid>> {
        self.call_as(
            h::LIBRARY_FIND,
            json!({ "kind": kind, "provider": provider, "id": id }),
        )
        .await
    }
    async fn episode(&self, series_id: Uuid, season: u16, episode: u16) -> ExtResult<Option<Uuid>> {
        self.call_as(
            h::LIBRARY_EPISODE,
            json!({ "series_id": series_id, "season": season, "episode": episode }),
        )
        .await
    }
    async fn watched(
        &self,
        user_id: Uuid,
        since: Option<OffsetDateTime>,
    ) -> ExtResult<Vec<WatchedItem>> {
        self.items_since(h::LIBRARY_WATCHED, user_id, since).await
    }
    async fn unwatched(
        &self,
        user_id: Uuid,
        since: Option<OffsetDateTime>,
    ) -> ExtResult<Vec<WatchedItem>> {
        self.items_since(h::LIBRARY_UNWATCHED, user_id, since).await
    }
    async fn in_progress(
        &self,
        user_id: Uuid,
        since: Option<OffsetDateTime>,
    ) -> ExtResult<Vec<WatchedItem>> {
        self.items_since(h::LIBRARY_IN_PROGRESS, user_id, since)
            .await
    }
    async fn index(&self) -> ExtResult<Vec<IndexedItem>> {
        self.call_as(h::LIBRARY_INDEX, json!({})).await
    }
    async fn without_external_id(
        &self,
        provider: &str,
        after: Option<Uuid>,
        limit: u32,
    ) -> ExtResult<Vec<ItemRef>> {
        self.call_as(
            h::LIBRARY_WITHOUT_EXTERNAL_ID,
            json!({ "provider": provider, "after": after, "limit": limit }),
        )
        .await
    }
    async fn progress(&self, user_id: Uuid, item_id: Uuid) -> ExtResult<Option<ItemProgress>> {
        self.call_as(
            h::LIBRARY_PROGRESS,
            json!({ "user_id": user_id, "item_id": item_id }),
        )
        .await
    }
    async fn set_position(
        &self,
        _origin: &str,
        user_id: Uuid,
        item_id: Uuid,
        position_ms: u64,
    ) -> ExtResult<()> {
        self.call(
            h::LIBRARY_SET_POSITION,
            json!({ "user_id": user_id, "item_id": item_id, "position_ms": position_ms }),
        )
        .await
        .map(|_| ())
    }
    async fn set_external_id(
        &self,
        _origin: &str,
        item_id: Uuid,
        provider: &str,
        id: Option<&str>,
    ) -> ExtResult<()> {
        self.call(
            h::LIBRARY_SET_EXTERNAL_ID,
            json!({ "item_id": item_id, "provider": provider, "id": id }),
        )
        .await
        .map(|_| ())
    }
    async fn is_watched(&self, user_id: Uuid, item_id: Uuid) -> ExtResult<bool> {
        self.call_as(
            h::LIBRARY_IS_WATCHED,
            json!({ "user_id": user_id, "item_id": item_id }),
        )
        .await
    }
    async fn set_watched(
        &self,
        _origin: &str,
        user_id: Uuid,
        item_id: Uuid,
        watched: bool,
    ) -> ExtResult<()> {
        // the origin is filled in by the server (the plugin ID), the plugin cannot forge it
        self.call(
            h::LIBRARY_SET_WATCHED,
            json!({ "user_id": user_id, "item_id": item_id, "watched": watched }),
        )
        .await
        .map(|_| ())
    }
    async fn library_files(
        &self,
        root_id: Option<Uuid>,
        after: Option<Uuid>,
        limit: u32,
    ) -> ExtResult<Vec<LibraryFile>> {
        self.call_as(
            h::LIBRARY_FILES,
            json!({ "root_id": root_id, "after": after, "limit": limit }),
        )
        .await
    }
    async fn segment_files(
        &self,
        _origin: &str,
        after: Option<Uuid>,
        limit: u32,
    ) -> ExtResult<Vec<SegmentFile>> {
        self.call_as(
            h::LIBRARY_SEGMENT_FILES,
            json!({ "after": after, "limit": limit }),
        )
        .await
    }
    async fn set_segments(
        &self,
        _origin: &str,
        file_id: Uuid,
        segments: Vec<MediaSegment>,
    ) -> ExtResult<()> {
        self.call(
            h::LIBRARY_SET_SEGMENTS,
            json!({ "file_id": file_id, "segments": segments }),
        )
        .await
        .map(|_| ())
    }
    async fn set_position_at(
        &self,
        _origin: &str,
        user_id: Uuid,
        item_id: Uuid,
        position_ms: u64,
        at: Option<time::OffsetDateTime>,
    ) -> ExtResult<()> {
        self.call(
            h::LIBRARY_SET_POSITION,
            json!({ "user_id": user_id, "item_id": item_id, "position_ms": position_ms, "at": rfc3339(at) }),
        )
        .await
        .map(|_| ())
    }
    async fn set_watched_at(
        &self,
        _origin: &str,
        user_id: Uuid,
        item_id: Uuid,
        watched: bool,
        at: Option<time::OffsetDateTime>,
    ) -> ExtResult<()> {
        self.call(
            h::LIBRARY_SET_WATCHED,
            json!({ "user_id": user_id, "item_id": item_id, "watched": watched, "at": rfc3339(at) }),
        )
        .await
        .map(|_| ())
    }
}

/// Time for the host (RFC 3339), `None` = now.
fn rfc3339(at: Option<time::OffsetDateTime>) -> Option<String> {
    at.and_then(|t| {
        t.format(&time::format_description::well_known::Rfc3339)
            .ok()
    })
}

fn ok<T: Serialize>(value: ExtResult<T>) -> Result<Value, RpcError> {
    value
        .map(|v| serde_json::to_value(v).unwrap_or(Value::Null))
        .map_err(|e| to_rpc(&e))
}

async fn dispatch<P: Plugin>(
    plugin: &P,
    host: &Host,
    method: &str,
    params: Value,
) -> Result<Value, RpcError> {
    match method {
        methods::INITIALIZE => {
            let init: InitializeParams = serde_json::from_value(params).map_err(|e| RpcError {
                code: codes::INVALID_PARAMS,
                message: e.to_string(),
                data: None,
            })?;
            let mut info = plugin.info();
            info.protocol = protocol::PROTOCOL_VERSION;
            if init.protocol != protocol::PROTOCOL_VERSION {
                eprintln!(
                    "warning: server speaks protocol {}, plugin {}",
                    init.protocol,
                    protocol::PROTOCOL_VERSION
                );
            }
            Ok(serde_json::to_value(info).expect("plugin info serializes"))
        }
        methods::EVENT => ok(plugin.on_event(host, param(params, "event")?).await),
        methods::HOME_BLOCKS => ok(plugin.home_blocks(host, param(params, "ctx")?).await),
        methods::ITEM_ACTIONS => {
            let ctx = param(params.clone(), "ctx")?;
            ok(plugin.item_actions(host, ctx, param(params, "item")?).await)
        }
        methods::INVOKE_ACTION => {
            let ctx = param(params.clone(), "ctx")?;
            let action = param(params.clone(), "action_id")?;
            let item = param(params.clone(), "item")?;
            let input = params.get("input").cloned().unwrap_or(Value::Null);
            ok(plugin.invoke_action(host, ctx, action, item, input).await)
        }
        methods::TRACK_ACTIONS => {
            let ctx = param(params.clone(), "ctx")?;
            ok(plugin
                .track_actions(host, ctx, param(params, "item")?)
                .await)
        }
        methods::INVOKE_TRACK_ACTION => {
            let ctx = param(params.clone(), "ctx")?;
            let action = param(params.clone(), "action_id")?;
            let item = param(params.clone(), "item")?;
            let track = param(params.clone(), "track")?;
            let input = params.get("input").cloned().unwrap_or(Value::Null);
            ok(plugin
                .invoke_track_action(host, ctx, action, item, track, input)
                .await)
        }
        methods::RUN_TASK => ok(plugin.run_task(host, param(params, "task")?).await),
        methods::CHECK_USER_SETTINGS => {
            let user = param(params.clone(), "user_id")?;
            ok(plugin
                .check_user_settings(host, user, param(params, "values")?)
                .await)
        }
        methods::PLAYBACK_RESUME => {
            let user = param(params.clone(), "user_id")?;
            ok(plugin
                .resume_position(host, user, param(params, "item")?)
                .await)
        }
        methods::ACCOUNT_STATUS => ok(plugin.account_status(host, param(params, "user_id")?).await),
        methods::ACCOUNT_START => ok(plugin.account_start(host, param(params, "user_id")?).await),
        methods::ACCOUNT_POLL => ok(plugin.account_poll(host, param(params, "user_id")?).await),
        methods::ACCOUNT_DISCONNECT => ok(plugin
            .account_disconnect(host, param(params, "user_id")?)
            .await),
        methods::SUBTITLES_SEARCH => {
            let item = param(params.clone(), "item")?;
            let file = param(params.clone(), "file")?;
            ok(plugin
                .subtitles_search(host, item, file, param(params, "langs")?)
                .await)
        }
        methods::SUBTITLES_DOWNLOAD => ok(plugin
            .subtitles_download(host, param(params, "candidate")?)
            .await),
        methods::METADATA_SEARCH => ok(plugin.metadata_search(host, param(params, "query")?).await),
        methods::METADATA_FETCH => {
            let id = param(params.clone(), "id")?;
            ok(plugin
                .metadata_fetch(host, id, param(params, "lang")?)
                .await)
        }
        methods::METADATA_IMAGES => ok(plugin.metadata_images(host, param(params, "id")?).await),
        methods::PARSER_PARSE => ok(plugin.parse_name(host, param(params, "path")?).await),
        methods::METADATA_PERSON => {
            let id = param(params.clone(), "id")?;
            ok(plugin
                .metadata_person(host, id, param(params, "lang")?)
                .await)
        }
        methods::UI_CALL => {
            let call: UiCallParams = serde_json::from_value(params).map_err(|e| RpcError {
                code: codes::INVALID_PARAMS,
                message: e.to_string(),
                data: None,
            })?;
            ok(plugin.ui_call(host, call).await)
        }
        methods::SOURCE_RESOLVE => {
            let source = param(params.clone(), "source")?;
            let user = param(params.clone(), "user_id")?;
            let input = params.get("input").cloned().unwrap_or(Value::Null);
            ok(plugin.resolve_link(host, source, user, input).await)
        }
        methods::SHUTDOWN => Ok(Value::Null),
        other => Err(RpcError {
            code: codes::METHOD_NOT_FOUND,
            message: format!("unknown method {other}"),
            data: None,
        }),
    }
}

/// Starts the plugin (its own tokio runtime). Without a handshake from the server it prints a hint and exits.
pub fn run<P: Plugin>(plugin: P) {
    if std::env::var(protocol::ENV_MAGIC).as_deref() != Ok(protocol::MAGIC) {
        let info = plugin.info();
        eprintln!(
            "{} {} is a Kinovna plugin. Install it in Kinovna (Administration → Plugins); it is not meant to be run directly.",
            info.name, info.version
        );
        std::process::exit(1);
    }
    // the plugin's `tracing` goes to stderr, the server takes it over into its log (stdout belongs to the protocol)
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .without_time()
        .with_target(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("KINOVNA_PLUGIN_LOG")
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    runtime.block_on(serve(plugin));
}

/// Protocol loop over stdin/stdout (for your own runtime or tests use [`run`]).
pub async fn serve<P: Plugin>(plugin: P) {
    let plugin = Arc::new(plugin);
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Message>();
    let host = Host {
        link: Arc::new(Link {
            out: out_tx.clone(),
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        }),
    };
    let writer = tokio::spawn(async move {
        let mut stdout = tokio::io::stdout();
        while let Some(msg) = out_rx.recv().await {
            let mut line = serde_json::to_string(&msg).expect("message serializes");
            line.push('\n');
            if stdout.write_all(line.as_bytes()).await.is_err() || stdout.flush().await.is_err() {
                break;
            }
        }
    });

    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        let msg: Message = match serde_json::from_str(&line) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("invalid message from server: {e}");
                continue;
            }
        };
        if msg.is_request() {
            let method = msg.method.clone().unwrap_or_default();
            let params = msg.params.unwrap_or(Value::Null);
            let shutdown = method == methods::SHUTDOWN;
            let initialize = method == methods::INITIALIZE;
            let (plugin, host, out) = (Arc::clone(&plugin), host.clone(), out_tx.clone());
            let task = tokio::spawn(async move {
                let result = dispatch(plugin.as_ref(), &host, &method, params).await;
                if let Some(id) = msg.id {
                    let _ = out.send(Message::response(id, result));
                }
                if initialize && let Err(err) = plugin.started(&host).await {
                    eprintln!("plugin start failed: {err}");
                }
            });
            if shutdown {
                let _ = task.await;
                break;
            }
        } else if let Some(id) = msg.id {
            let result = match msg.error {
                Some(e) => Err(e),
                None => Ok(msg.result.unwrap_or(Value::Null)),
            };
            if let Some(tx) = host.link.pending.lock().await.remove(&id) {
                let _ = tx.send(result);
            }
        }
    }
    drop(out_tx);
    drop(host);
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), writer).await;
}
