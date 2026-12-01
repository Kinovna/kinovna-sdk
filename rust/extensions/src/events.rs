//! Domain events (docs/rozsiritelnost-pluginy.md, ch. 3).

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::lists::ListKind;
use crate::source::SourceStatus;
use crate::{ExtResult, async_trait};

/// Event format version.
pub const EVENT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    ItemAdded,
    ItemUpdated,
    ItemRemoved,
    FileAdded,
    FileStatusChanged,
    PlaybackStarted,
    PlaybackProgress,
    PlaybackStopped,
    ItemWatched,
    ItemUnwatched,
    JobFinished,
    JobFailed,
    UserCreated,
    SettingsChanged,
    ScanFinished,
    PendingAdded,
    JobStarted,
    JobProgress,
    TaskStarted,
    TaskFinished,
    ListCreated,
    ListUpdated,
    ListDeleted,
    ListItemAdded,
    ListItemRemoved,
    NotificationCreated,
}

/// Event content with the IDs of the affected objects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventPayload {
    ItemAdded {
        item_id: Uuid,
    },
    ItemUpdated {
        item_id: Uuid,
    },
    ItemRemoved {
        item_id: Uuid,
    },
    FileAdded {
        item_id: Uuid,
        file_id: Uuid,
    },
    FileStatusChanged {
        file_id: Uuid,
        status: SourceStatus,
    },
    PlaybackStarted {
        item_id: Uuid,
        file_id: Uuid,
        session_id: Option<Uuid>,
    },
    /// At most once per 60 s per session (always on pause).
    PlaybackProgress {
        item_id: Uuid,
        file_id: Uuid,
        position_ms: u64,
        /// The player is paused.
        #[serde(default)]
        paused: bool,
        /// The user seeked (integrations send the new position immediately, without the interval).
        #[serde(default)]
        seeked: bool,
    },
    PlaybackStopped {
        item_id: Uuid,
        file_id: Uuid,
        position_ms: u64,
    },
    ItemWatched {
        item_id: Uuid,
        /// Manual marking (`false` = finished while playing).
        #[serde(default)]
        manual: bool,
    },
    ItemUnwatched {
        item_id: Uuid,
    },
    JobFinished {
        job_id: Uuid,
        job_kind: String,
    },
    JobFailed {
        job_id: Uuid,
        job_kind: String,
        error: String,
    },
    UserCreated {
        created_user_id: Uuid,
    },
    /// Only keys, never values (they may be secret).
    SettingsChanged {
        keys: Vec<String>,
    },
    /// Root scan finished; `added` new findings in the queue awaiting approval.
    ScanFinished {
        root_id: Uuid,
        added: u32,
    },
    /// New finding in the queue (watcher); `moved_file_id` = probably moved library file.
    PendingAdded {
        pending_id: Uuid,
        root_id: Uuid,
        moved_file_id: Option<Uuid>,
    },
    JobStarted {
        job_id: Uuid,
        job_kind: String,
    },
    /// Progress 0–1, at most once per second per task.
    JobProgress {
        job_id: Uuid,
        job_kind: String,
        progress: f64,
    },
    /// A scheduled task (`/admin/tasks`) started.
    TaskStarted {
        task_id: String,
    },
    TaskFinished {
        task_id: String,
        success: bool,
    },
    /// User list (the event's `user_id` = owner).
    ListCreated {
        list_id: Uuid,
        list_kind: ListKind,
    },
    ListUpdated {
        list_id: Uuid,
        list_kind: ListKind,
    },
    /// Deleted list; link to the extension's service, so it can be deleted there too.
    ListDeleted {
        list_id: Uuid,
        list_kind: ListKind,
        source: Option<String>,
        external_id: Option<String>,
    },
    ListItemAdded {
        list_id: Uuid,
        list_kind: ListKind,
        item_id: Uuid,
    },
    ListItemRemoved {
        list_id: Uuid,
        list_kind: ListKind,
        item_id: Uuid,
    },
    /// New notification for a user (the event's `user_id` = recipient; only they see it).
    NotificationCreated {
        notification_id: Uuid,
    },
}

impl EventPayload {
    pub fn kind(&self) -> EventKind {
        match self {
            Self::ItemAdded { .. } => EventKind::ItemAdded,
            Self::ItemUpdated { .. } => EventKind::ItemUpdated,
            Self::ItemRemoved { .. } => EventKind::ItemRemoved,
            Self::FileAdded { .. } => EventKind::FileAdded,
            Self::FileStatusChanged { .. } => EventKind::FileStatusChanged,
            Self::PlaybackStarted { .. } => EventKind::PlaybackStarted,
            Self::PlaybackProgress { .. } => EventKind::PlaybackProgress,
            Self::PlaybackStopped { .. } => EventKind::PlaybackStopped,
            Self::ItemWatched { .. } => EventKind::ItemWatched,
            Self::ItemUnwatched { .. } => EventKind::ItemUnwatched,
            Self::JobFinished { .. } => EventKind::JobFinished,
            Self::JobFailed { .. } => EventKind::JobFailed,
            Self::UserCreated { .. } => EventKind::UserCreated,
            Self::SettingsChanged { .. } => EventKind::SettingsChanged,
            Self::ScanFinished { .. } => EventKind::ScanFinished,
            Self::PendingAdded { .. } => EventKind::PendingAdded,
            Self::JobStarted { .. } => EventKind::JobStarted,
            Self::JobProgress { .. } => EventKind::JobProgress,
            Self::TaskStarted { .. } => EventKind::TaskStarted,
            Self::TaskFinished { .. } => EventKind::TaskFinished,
            Self::ListCreated { .. } => EventKind::ListCreated,
            Self::ListUpdated { .. } => EventKind::ListUpdated,
            Self::ListDeleted { .. } => EventKind::ListDeleted,
            Self::ListItemAdded { .. } => EventKind::ListItemAdded,
            Self::ListItemRemoved { .. } => EventKind::ListItemRemoved,
            Self::NotificationCreated { .. } => EventKind::NotificationCreated,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DomainEvent {
    pub version: u32,
    pub id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub occurred_at: OffsetDateTime,
    /// User who caused the event (if it makes sense).
    pub user_id: Option<Uuid>,
    /// Extension that caused the event (e.g. an import from a tracking service). The event
    /// is not delivered to this extension, so it does not send the change back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(flatten)]
    pub payload: EventPayload,
}

impl DomainEvent {
    pub fn new(user_id: Option<Uuid>, payload: EventPayload) -> Self {
        Self {
            version: EVENT_VERSION,
            id: Uuid::now_v7(),
            occurred_at: OffsetDateTime::now_utc(),
            user_id,
            origin: None,
            payload,
        }
    }

    /// Event caused by the extension `origin`.
    pub fn from_extension(origin: &str, user_id: Option<Uuid>, payload: EventPayload) -> Self {
        Self {
            origin: Some(origin.to_owned()),
            ..Self::new(user_id, payload)
        }
    }

    pub fn kind(&self) -> EventKind {
        self.payload.kind()
    }
}

#[async_trait]
pub trait EventSink: Send + Sync {
    fn id(&self) -> &str;
    /// Empty list = all events.
    fn subscribes(&self) -> &[EventKind];
    async fn on_event(&self, event: &DomainEvent) -> ExtResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_serializes_flat_with_kind() {
        let event = DomainEvent::new(
            None,
            EventPayload::SettingsChanged {
                keys: vec!["a".into()],
            },
        );
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["kind"], "settings_changed");
        assert_eq!(json["version"], EVENT_VERSION);
        assert_eq!(json["keys"][0], "a");
        let back: DomainEvent = serde_json::from_value(json).unwrap();
        assert_eq!(back, event);
    }
}
