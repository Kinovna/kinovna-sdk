//! Playback positions from extension services: when a user watched part of a title elsewhere (another
//! player connected to the same service), Kinovna asks when playback starts and continues
//! from the newer position.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::host::ItemInfo;
use crate::{ExtResult, async_trait};

/// Title position at the service.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemotePosition {
    pub position_ms: u64,
    /// When the service recorded the position (the newer wins).
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// Extension that knows the user's partially watched positions at its service.
#[async_trait]
pub trait ResumeProvider: Send + Sync {
    /// Extension ID (origin of the stored position).
    fn id(&self) -> &str;
    /// Service name for the user ("Continuing from …").
    fn name(&self) -> &str;
    /// Title position at the service, `None` = the service does not know it (or the user has no account).
    async fn position(&self, user_id: Uuid, item: &ItemInfo) -> ExtResult<Option<RemotePosition>>;
}
