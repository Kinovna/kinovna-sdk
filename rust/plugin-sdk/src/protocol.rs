//! Protocol between the Kinovna server and a plugin (version 1), inspired by Terraform plugins:
//! a plugin is a standalone executable program, the server starts it and talks to it over stdin/stdout.
//!
//! - **JSON-RPC 2.0**, one message per line (`\n`), in both directions: the server calls plugin methods,
//!   the plugin calls the server host API (`host.*`). Requests may interleave (responses matched by `id`).
//! - **Handshake:** the server sets `KINOVNA_PLUGIN_MAGIC` (= [`MAGIC`]) and
//!   `KINOVNA_PLUGIN_PROTOCOL` (= [`PROTOCOL_VERSION`]) and calls `initialize`; the plugin returns
//!   [`PluginInfo`]. A plugin started without the magic variable just prints a hint and exits.
//! - **Logs** go to stderr (the server takes them over into its log); stdout belongs only to the protocol.
//! - The types in parameters are the extension interface types (`kinovna-extensions`) in JSON.

use kinovna_extensions::events::EventKind;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROTOCOL_VERSION: u32 = 1;
pub const MAGIC: &str = "kinovna-plugin-7f3c2a9e";
pub const ENV_MAGIC: &str = "KINOVNA_PLUGIN_MAGIC";
pub const ENV_PROTOCOL: &str = "KINOVNA_PLUGIN_PROTOCOL";

/// Plugin methods called by the server.
pub mod methods {
    pub const INITIALIZE: &str = "initialize";
    pub const SHUTDOWN: &str = "shutdown";
    pub const EVENT: &str = "event";
    pub const HOME_BLOCKS: &str = "home_blocks";
    pub const ITEM_ACTIONS: &str = "item_actions";
    pub const INVOKE_ACTION: &str = "invoke_action";
    /// Actions on version tracks (`{ ctx, item }` → `Vec<TrackAction>`), only with `capabilities.track_actions`.
    pub const TRACK_ACTIONS: &str = "track_actions";
    /// Click on a track action (`{ ctx, action_id, item, track: TrackTarget, input }` → `ActionResult`).
    pub const INVOKE_TRACK_ACTION: &str = "invoke_track_action";
    pub const RUN_TASK: &str = "run_task";
    pub const CHECK_USER_SETTINGS: &str = "check_user_settings";
    pub const PLAYBACK_RESUME: &str = "playback.resume";
    pub const ACCOUNT_STATUS: &str = "account.status";
    pub const ACCOUNT_START: &str = "account.start";
    pub const ACCOUNT_POLL: &str = "account.poll";
    pub const ACCOUNT_DISCONNECT: &str = "account.disconnect";
    pub const SUBTITLES_SEARCH: &str = "subtitles.search";
    pub const SUBTITLES_DOWNLOAD: &str = "subtitles.download";
    /// Call from the plugin page web UI (`UiCallParams`), the result goes back to the UI.
    pub const UI_CALL: &str = "ui.call";
    /// Link to a file at a service → direct link (`{ source, user_id, input }` → `ResolvedLink`).
    pub const SOURCE_RESOLVE: &str = "source.resolve";
    /// Metadata source: search (`{ query: SearchQuery }` → `Vec<MetadataCandidate>`).
    pub const METADATA_SEARCH: &str = "metadata.search";
    /// Title with seasons and episodes (`{ id: ExternalId, lang }` → `ItemMetadata`).
    pub const METADATA_FETCH: &str = "metadata.fetch";
    /// Title images (`{ id: ExternalId }` → `Vec<ImageRef>`).
    pub const METADATA_IMAGES: &str = "metadata.images";
    /// Person details (`{ id, lang }` → `PersonMetadata`), only with `metadata.people`.
    pub const METADATA_PERSON: &str = "metadata.person";
    /// File name recognition (`{ path }` → `ParsedName | null`), only with `capabilities.parser`.
    pub const PARSER_PARSE: &str = "parser.parse";
}

/// Server host API called by the plugin (subject to the permissions from [`PluginInfo::permissions`]).
pub mod host {
    pub const LOG: &str = "host.log";
    pub const SETTING: &str = "host.settings.get";
    pub const KV_GET: &str = "host.kv.get";
    pub const KV_SET: &str = "host.kv.set";
    pub const KV_DELETE: &str = "host.kv.delete";
    pub const USER_SETTING: &str = "host.user_settings.get";
    pub const USERS_WITH: &str = "host.user_settings.users_with";
    pub const LIBRARY_ITEM: &str = "host.library.item";
    pub const LIBRARY_FIND: &str = "host.library.find";
    pub const LIBRARY_EPISODE: &str = "host.library.episode";
    pub const LIBRARY_WATCHED: &str = "host.library.watched";
    pub const LIBRARY_UNWATCHED: &str = "host.library.unwatched";
    pub const LIBRARY_IN_PROGRESS: &str = "host.library.in_progress";
    pub const LIBRARY_WITHOUT_EXTERNAL_ID: &str = "host.library.without_external_id";
    pub const LIBRARY_INDEX: &str = "host.library.index";
    pub const LIBRARY_IS_WATCHED: &str = "host.library.is_watched";
    pub const LIBRARY_PROGRESS: &str = "host.library.progress";
    pub const LIBRARY_SET_POSITION: &str = "host.library.set_position";
    pub const LIBRARY_SET_EXTERNAL_ID: &str = "host.library.set_external_id";
    pub const LIBRARY_SET_WATCHED: &str = "host.library.set_watched";
    pub const LIBRARY_IMPORT: &str = "host.library.import";
    pub const LIBRARY_MIRROR: &str = "host.library.mirror";
    /// Library files with a title (`{ root_id, after, limit }` → `LibraryFile[]`, permission
    /// `files.read`): file organization, renaming via `host.files.move`.
    pub const LIBRARY_FILES: &str = "host.library.files";
    /// Files for segment analysis (`{ after, limit }` → `SegmentFile[]`, permission `files.read`).
    pub const LIBRARY_SEGMENT_FILES: &str = "host.library.segment_files";
    /// File segments (`{ file_id, segments }`, permission `library.write`).
    pub const LIBRARY_SET_SEGMENTS: &str = "host.library.set_segments";
    pub const LIBRARY_MIRROR_FINISH: &str = "host.library.mirror_finish";
    pub const USERS_LIST: &str = "host.users.list";
    /// Access until (subscription) of an account and its profiles (`{ user_id, until }`, `until` in RFC 3339
    /// or `null` = unrestricted; permission `users.access`).
    pub const USERS_SET_ACCESS: &str = "host.users.set_access";
    pub const TASK_PROGRESS: &str = "host.task.progress";
    pub const LISTS: &str = "host.lists.list";
    pub const LIST_ITEMS: &str = "host.lists.items";
    pub const LIST_ENSURE: &str = "host.lists.ensure";
    pub const LIST_LINK: &str = "host.lists.link";
    pub const LIST_ADD: &str = "host.lists.add";
    pub const LIST_REMOVE: &str = "host.lists.remove";
    pub const FILES_ROOTS: &str = "host.files.roots";
    pub const FILES_LIST: &str = "host.files.list";
    pub const FILES_STAT: &str = "host.files.stat";
    pub const FILES_MKDIR: &str = "host.files.mkdir";
    pub const FILES_MOVE: &str = "host.files.move";
    pub const FILES_DELETE: &str = "host.files.delete";
    pub const FILES_READ: &str = "host.files.read";
    pub const FILES_WRITE: &str = "host.files.write";
    pub const FILES_MEDIA_INFO: &str = "host.files.media_info";
    /// `{ track_ref }` → `SubtitleText` (permission `files.read`).
    pub const FILES_SUBTITLE_TEXT: &str = "host.files.subtitle_text";
    pub const FILES_UPLOAD: &str = "host.files.upload";
    /// Notifications to users (the bell in Kinovna).
    pub const NOTIFY: &str = "host.notifications.send";
    /// Server administration, read-only (`{ user_id, op, params }` → JSON, permission
    /// `system.read`); operations in `kinovna_extensions::system::ops::READ`.
    pub const SYSTEM_READ: &str = "host.system.read";
    /// Server administration, changes (`{ user_id, op, params }`, permission `system.manage`);
    /// operations in `kinovna_extensions::system::ops::MANAGE`.
    pub const SYSTEM_MANAGE: &str = "host.system.manage";
}

/// Host API permission.
pub mod permissions {
    /// Reading the library and users' watch state.
    pub const LIBRARY_READ: &str = "library.read";
    /// Marking watched/unwatched.
    pub const LIBRARY_WRITE: &str = "library.write";
    /// User lists (favorites, watchlist, custom): reading and changes.
    pub const LISTS: &str = "lists";
    /// Network access (informational: the process cannot be technically restricted, the UI points it out).
    pub const NETWORK: &str = "network";
    /// Browsing storage roots (`host.files.roots`, `list`, `stat`).
    pub const FILES_READ: &str = "files.read";
    /// Changes in storage roots marked as writable (`mkdir`, `move`, `delete`,
    /// `write`, `upload`).
    pub const FILES_WRITE: &str = "files.write";
    /// Adding titles and files from storage roots to the library (`host.library.import`).
    pub const LIBRARY_IMPORT: &str = "library.import";
    /// List of Kinovna users (`host.users.list`) – matching with accounts in another service.
    pub const USERS_READ: &str = "users.read";
    /// Controlling user access – subscription (`host.users.set_access`); the list of users
    /// with the access date is in `host.users.list` (`users.read`).
    pub const USERS_ACCESS: &str = "users.access";
    /// Notifications to users (`host.notifications.send`).
    pub const NOTIFICATIONS: &str = "notifications";
    /// Reading server state on behalf of a user (logs, overview, tasks, jobs, plugins,
    /// settings without secrets); the user's own permissions apply (`host.system.read`).
    pub const SYSTEM_READ: &str = "system.read";
    /// Running tasks, retrying and cancelling jobs, restarting plugins on behalf of a user;
    /// the user's own permissions apply (`host.system.manage`).
    pub const SYSTEM_MANAGE: &str = "system.manage";
}

/// JSON-RPC 2.0 message (request, response and notification).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Message {
    pub jsonrpc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl Message {
    pub fn request(id: u64, method: &str, params: Value) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            id: Some(id),
            method: Some(method.into()),
            params: Some(params),
            ..Default::default()
        }
    }

    pub fn response(id: u64, result: Result<Value, RpcError>) -> Self {
        let (result, error) = match result {
            Ok(v) => (Some(v), None),
            Err(e) => (None, Some(e)),
        };
        Self {
            jsonrpc: "2.0".into(),
            id: Some(id),
            result,
            error,
            ..Default::default()
        }
    }

    pub fn is_request(&self) -> bool {
        self.method.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    /// Extension error kind (`not_found`, `unauthorized`, `not_configured`, `invalid`,
    /// `unavailable`, `unsupported`, `other`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

pub mod codes {
    pub const METHOD_NOT_FOUND: i64 = -32601;
    pub const INVALID_PARAMS: i64 = -32602;
    pub const INTERNAL: i64 = -32603;
    /// Extension error (`data.kind` specifies).
    pub const EXTENSION: i64 = -32000;
    pub const PERMISSION_DENIED: i64 = -32001;
}

/// Plugin setting description (rendered from the schema on the Settings page / in the profile).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SettingSpec {
    /// Full key `plugin.<id>.<key>`.
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(flatten)]
    pub kind: SettingKind,
    pub default: Value,
    /// Stored encrypted and the API does not return it.
    #[serde(default)]
    pub secret: bool,
    /// Section the field starts (a heading and description above the field in the form).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<SectionSpec>,
    /// Shown only while another setting of the plugin has one of the values (e.g. the fields of
    /// the chosen provider); an older server shows the field always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_if: Option<VisibleIfSpec>,
}

/// Condition of [`SettingSpec::visible_if`]: `key` = full key of another setting.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VisibleIfSpec {
    pub key: String,
    pub values: Vec<String>,
}

/// Custom plugin permission for roles (`key` without the prefix, e.g. `share` → `plugin.<id>.share`).
/// Using the plugin (`plugin.<id>.use`) is created automatically; the plugin checks `UserCtx::can`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PermissionSpec {
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SectionSpec {
    pub title: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingKind {
    String {
        #[serde(default)]
        max_len: Option<usize>,
    },
    Url {
        #[serde(default)]
        allow_empty: bool,
    },
    Integer {
        min: i64,
        max: i64,
    },
    Bool,
    Enum {
        values: Vec<String>,
        /// Value labels for the UI (in the same order), empty = the values are shown.
        #[serde(default)]
        labels: Vec<String>,
    },
}

/// Scheduled plugin job (`plugin.<id>.<job>`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TaskSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Cron with seconds (6 fields), empty = manual only.
    #[serde(default)]
    pub default_schedule: String,
}

/// What the plugin can do (response to `initialize`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Capabilities {
    /// Subscribed events (empty = none).
    #[serde(default)]
    pub events: Vec<EventKind>,
    /// Rows on the home screen: order (`None` = the plugin supplies none).
    #[serde(default)]
    pub home_blocks: Option<i32>,
    #[serde(default)]
    pub item_actions: bool,
    /// Actions on the tracks of title versions (`track_actions`, `invoke_track_action`).
    #[serde(default)]
    pub track_actions: bool,
    #[serde(default)]
    pub tasks: Vec<TaskSpec>,
    /// Verification of user settings (the "Verify" button in the profile).
    #[serde(default)]
    pub user_settings_check: bool,
    /// Searching and downloading subtitles.
    #[serde(default)]
    pub subtitles: bool,
    /// Linking the user's account with a service (`account.*`, login by code).
    #[serde(default)]
    pub account_link: bool,
    /// Knows partially watched positions at the service (`playback.resume`, resuming from another device).
    #[serde(default)]
    pub resume: bool,
    /// The plugin's own pages (web UI from the package's `ui/` folder, calls via `ui.call`).
    #[serde(default)]
    pub pages: Vec<PageSpec>,
    /// Sources from services (`source.resolve`): link to a file at a service → direct link.
    #[serde(default)]
    pub sources: Vec<kinovna_extensions::links::LinkSourceSpec>,
    /// Metadata source (`metadata.*`): searching titles, creating and refreshing from it.
    #[serde(default)]
    pub metadata: Option<kinovna_extensions::metadata::MetadataSpec>,
    /// External ID providers known to the plugin (name and links to the title at the provider).
    #[serde(default)]
    pub external_ids: Vec<kinovna_extensions::metadata::ExternalIdSpec>,
    /// File name parser (`parser.parse`) with a priority among parsers.
    #[serde(default)]
    pub parser: Option<kinovna_extensions::parser::ParserSpec>,
}

/// Where the plugin page appears in the menu: `extensions` (default, the Extensions section),
/// `user` (main menu) or `admin` (Administration).
pub use kinovna_extensions::pages::PageArea;

/// Plugin page: a web app from the package's `ui/` folder, which the web and desktop show
/// in an isolated frame. It takes data only via the Kinovna bridge (`ui.call`), login
/// and permissions are checked by the server on every call.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PageSpec {
    /// `[a-z0-9-]`, unique within the plugin.
    pub id: String,
    pub title: String,
    /// Lucide icon name (`folder-open`, `chart-bar`…), empty = the plugin icon.
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub area: PageArea,
    /// Order in the menu section (smaller first, ties by name).
    #[serde(default)]
    pub order: i32,
    /// Custom plugin permission (a key from `user_permissions`) required for the page,
    /// `None` = `plugin.<id>.use`.
    #[serde(default)]
    pub permission: Option<String>,
    /// Entry file in the `ui/` folder (default `index.html`).
    #[serde(default = "default_entry")]
    pub entry: String,
}

fn default_entry() -> String {
    "index.html".into()
}

/// `ui.call` parameters: a call from the plugin web UI (via the Kinovna bridge).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiCallParams {
    /// Who is calling (role and permissions verified by the server).
    pub ctx: kinovna_extensions::types::UserCtx,
    pub page: String,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PluginInfo {
    /// Unique ID (`[a-z0-9-]`), the same as the ID in the package.
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub homepage: String,
    /// Protocol version the plugin speaks.
    pub protocol: u32,
    /// Host API permissions (`library.read`, …), approved by the administrator on installation.
    #[serde(default)]
    pub permissions: Vec<String>,
    /// Permissions for user roles that the plugin offers (besides the automatic `use`).
    #[serde(default)]
    pub user_permissions: Vec<PermissionSpec>,
    #[serde(default)]
    pub capabilities: Capabilities,
    /// Settings for the whole server (the Settings page).
    #[serde(default)]
    pub settings: Vec<SettingSpec>,
    /// Per-user settings (Profile → Linked services).
    #[serde(default)]
    pub user_settings: Vec<SettingSpec>,
}

/// `initialize` parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitializeParams {
    pub protocol: u32,
    pub server_version: String,
    /// Directory for plugin data (cache etc.).
    pub data_dir: String,
}
