//! Server administration for plugins (`host.system.read`, `host.system.manage`).
//!
//! A plugin acts on behalf of a signed-in user: every operation is checked against that user's
//! own permissions, exactly as if they called the admin REST API themselves. The plugin
//! permission (`system.read` / `system.manage`) only opens the door; it never adds rights the
//! user does not have. Results are the same JSON the admin API returns (secrets stay masked).

use serde_json::Value;
use uuid::Uuid;

use crate::{ExtResult, async_trait};

/// Administrative operations (`op` of `host.system.read` / `host.system.manage`).
pub mod ops {
    /// Latest server log records, newest first (`{ limit? 1–2000, level?, plugin?, contains? }`).
    pub const LOGS: &str = "logs";
    /// Version, database, tools and paths (`/admin/system/info`).
    pub const INFO: &str = "info";
    /// Overview: now playing, library in numbers, failed and running jobs (`/admin/overview`).
    pub const OVERVIEW: &str = "overview";
    /// Details of what needs attention (`{ root? }`, `/admin/overview/attention`).
    pub const ATTENTION: &str = "attention";
    /// Scheduled tasks with their state (`/admin/tasks`).
    pub const TASKS: &str = "tasks";
    /// Run history of a task (`{ id }`).
    pub const TASK_HISTORY: &str = "task_history";
    /// Last 200 jobs (`{ status? }`).
    pub const JOBS: &str = "jobs";
    /// Installed plugins with state and errors.
    pub const PLUGINS: &str = "plugins";
    /// Settings groups with values (secret values only as "is set").
    pub const SETTINGS: &str = "settings";
    /// Settings change history (`{ limit?, cursor? }`).
    pub const SETTINGS_AUDIT: &str = "settings_audit";

    /// Runs a task now (`{ id }`).
    pub const TASK_RUN: &str = "task_run";
    /// Retries a failed job (`{ id }`).
    pub const JOB_RETRY: &str = "job_retry";
    /// Cancels a job (`{ id }`).
    pub const JOB_CANCEL: &str = "job_cancel";
    /// Restarts a plugin (`{ id }`).
    pub const PLUGIN_RESTART: &str = "plugin_restart";

    /// GET on the server REST API as the user (`{ path, query? }`, path from `/api/v1/`):
    /// anything the user can read in the apps. Returns `{ status, body }`.
    pub const API_GET: &str = "api_get";
    /// What an `api` request would delete, without running it (same parameters as `api`):
    /// `{ deletes, from_disk }`, counting what goes with it (episodes of a series, versions in a
    /// storage root). An error means the server would refuse the request.
    pub const API_IMPACT: &str = "api_impact";
    /// Any call of the server REST API as the user (`{ method, path, body? }`): anything the user
    /// can change in the apps (metadata, matches, libraries, users…). Returns `{ status, body }`.
    pub const API: &str = "api";

    /// Read-only operations (`host.system.read`, permission `system.read`).
    pub const READ: &[&str] = &[
        LOGS,
        INFO,
        OVERVIEW,
        ATTENTION,
        TASKS,
        TASK_HISTORY,
        JOBS,
        PLUGINS,
        SETTINGS,
        SETTINGS_AUDIT,
        API_GET,
        API_IMPACT,
    ];
    /// Operations that change state (`host.system.manage`, permission `system.manage`).
    pub const MANAGE: &[&str] = &[TASK_RUN, JOB_RETRY, JOB_CANCEL, PLUGIN_RESTART, API];
}

/// Server administration on behalf of a user.
#[async_trait]
pub trait SystemHost: Send + Sync {
    /// Runs `op` as `user_id`; the user's own permissions decide (otherwise `Unauthorized`).
    async fn call(&self, user_id: Uuid, op: &str, params: Value) -> ExtResult<Value>;
}
