//! Scheduled jobs from extensions (the "Scheduled tasks" page). A job receives its schedule in settings
//! (`tasks.<id>`, cron in the server's local time), can be started manually and reports progress.

use serde::{Deserialize, Serialize};

use crate::jobs::ProgressReporter;
use crate::{ExtResult, async_trait};

/// Run result: a message for the history and structured data (counts) for clients.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TaskOutcome {
    pub message: String,
    pub result: serde_json::Value,
}

#[async_trait]
pub trait ScheduledTask: Send + Sync {
    /// Unique ID in the extension namespace: `plugin.<id>.<job>`.
    fn id(&self) -> &str;
    /// Name and description for the UI (the core shows them if it has no own translation for the ID).
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    /// Group on the tasks page (`library`, `maintenance`, or custom).
    fn category(&self) -> &str {
        "plugins"
    }
    /// Default cron expression (6 fields), empty = manual only.
    fn default_schedule(&self) -> &str {
        ""
    }
    async fn run(&self, progress: &dyn ProgressReporter) -> ExtResult<TaskOutcome>;
}

/// Setting key with an extension job schedule.
pub fn schedule_key(task_id: &str) -> String {
    format!("tasks.{task_id}")
}
