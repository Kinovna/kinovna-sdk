//! Custom job types in the queue (server specification 5.18).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{ExtResult, async_trait};

/// Concurrency group: workers have a limit per group (setting `jobs.concurrency.*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConcurrencyGroup {
    Probe,
    Ffmpeg,
    Metadata,
    Maintenance,
}

/// Job progress report (0.0–1.0).
pub trait ProgressReporter: Send + Sync {
    fn report(&self, progress: f64);
}

pub struct JobContext<'a> {
    pub job_id: Uuid,
    pub attempt: u32,
    pub progress: &'a dyn ProgressReporter,
}

#[async_trait]
pub trait JobHandler: Send + Sync {
    /// Job kind stored in `jobs.kind` (`probe`, `gen_audio`...).
    fn kind(&self) -> &str;
    fn group(&self) -> ConcurrencyGroup;
    async fn run(&self, ctx: &JobContext<'_>, payload: serde_json::Value) -> ExtResult<()>;
}
