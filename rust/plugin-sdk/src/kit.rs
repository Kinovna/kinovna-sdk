//! Plugin helpers: setting definitions, direction of synchronization with a service, job progress
//! and reading user options. Shared by the plugins of synchronization services (Histra, Trakt…).

use kinovna_extensions::host::UserSettings;
use kinovna_extensions::jobs::ProgressReporter;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::protocol::{SectionSpec, SettingKind, SettingSpec};
use crate::{ExtResult, Host};

/// Setting field.
pub fn spec(
    key: &str,
    title: &str,
    description: &str,
    kind: SettingKind,
    default: Value,
    secret: bool,
) -> SettingSpec {
    SettingSpec {
        key: key.into(),
        title: title.into(),
        description: description.into(),
        kind,
        default,
        secret,
        section: None,
        visible_if: None,
    }
}

/// The field is shown only while the setting `key` has one of `values`.
pub fn visible_if(mut spec: SettingSpec, key: &str, values: &[&str]) -> SettingSpec {
    spec.visible_if = Some(crate::protocol::VisibleIfSpec {
        key: key.into(),
        values: values.iter().map(|v| (*v).to_owned()).collect(),
    });
    spec
}

/// Checkbox field.
pub fn flag(key: &str, title: &str, description: &str, default: bool) -> SettingSpec {
    spec(
        key,
        title,
        description,
        SettingKind::Bool,
        json!(default),
        false,
    )
}

/// The field starts a new form section.
pub fn section(mut spec: SettingSpec, title: &str, description: &str) -> SettingSpec {
    spec.section = Some(SectionSpec {
        title: title.into(),
        description: description.into(),
    });
    spec
}

/// Direction of synchronization of one area with a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Both,
    /// Only from the service to Kinovna.
    FromService,
    /// Only from Kinovna to the service.
    ToService,
    Off,
}

impl Direction {
    pub const VALUES: [&'static str; 4] = ["both", "from_service", "to_service", "off"];

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "both" => Self::Both,
            // earlier values of the Histra plugin
            "from_service" | "from_histra" => Self::FromService,
            "to_service" | "to_histra" => Self::ToService,
            "off" => Self::Off,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::FromService => "from_service",
            Self::ToService => "to_service",
            Self::Off => "off",
        }
    }

    /// Option labels for the form (`service` = service name).
    pub fn labels(service: &str) -> Vec<String> {
        vec![
            "Both ways".into(),
            format!("Only from {service} to Kinovna"),
            format!("Only from Kinovna to {service}"),
            "Off".into(),
        ]
    }

    /// Service → Kinovna.
    pub fn import(self) -> bool {
        matches!(self, Self::Both | Self::FromService)
    }

    /// Kinovna → service.
    pub fn export(self) -> bool {
        matches!(self, Self::Both | Self::ToService)
    }
}

/// Playback progress in percent (0–100, two decimal places); 0 without a duration.
pub fn percent(position_ms: u64, duration_ms: Option<u64>) -> f64 {
    match duration_ms {
        Some(d) if d > 0 => {
            ((position_ms as f64 / d as f64 * 100.0).min(100.0) * 100.0).round() / 100.0
        }
        _ => 0.0,
    }
}

/// Choice of synchronization direction of an area.
pub fn direction(
    key: &str,
    title: &str,
    description: &str,
    default: Direction,
    service: &str,
) -> SettingSpec {
    spec(
        key,
        title,
        description,
        SettingKind::Enum {
            values: Direction::VALUES.iter().map(|v| (*v).to_owned()).collect(),
            labels: Direction::labels(service),
        },
        json!(default.as_str()),
        false,
    )
}

impl Host {
    /// User checkbox option.
    pub async fn user_flag(&self, user_id: Uuid, key: &str, default: bool) -> ExtResult<bool> {
        Ok(self.get_bool(user_id, key).await?.unwrap_or(default))
    }

    /// User numeric option.
    pub async fn user_number(&self, user_id: Uuid, key: &str, default: i64) -> ExtResult<i64> {
        Ok(UserSettings::get(self, user_id, key)
            .await?
            .and_then(|v| v.as_i64())
            .unwrap_or(default))
    }

    /// Synchronization direction of an area according to the user's settings.
    pub async fn user_direction(
        &self,
        user_id: Uuid,
        key: &str,
        default: Direction,
    ) -> ExtResult<Direction> {
        Ok(self
            .get_str(user_id, key)
            .await?
            .and_then(|v| Direction::parse(&v))
            .unwrap_or(default))
    }

    /// Progress report of a running job (without blocking the job).
    pub fn task_progress(&self, run_id: Uuid) -> TaskProgress {
        TaskProgress {
            host: self.clone(),
            run_id,
        }
    }
}

/// Job progress via the host API.
pub struct TaskProgress {
    host: Host,
    run_id: Uuid,
}

impl ProgressReporter for TaskProgress {
    fn report(&self, progress: f64) {
        let (host, run_id) = (self.host.clone(), self.run_id);
        tokio::spawn(async move { host.progress(run_id, progress).await });
    }
}

#[cfg(test)]
mod tests {
    use super::Direction;

    #[test]
    fn directions() {
        for value in Direction::VALUES {
            assert_eq!(Direction::parse(value).unwrap().as_str(), value);
        }
        assert_eq!(Direction::parse("to_histra"), Some(Direction::ToService));
        assert!(Direction::Both.import() && Direction::Both.export());
        assert!(Direction::FromService.import() && !Direction::FromService.export());
        assert!(!Direction::ToService.import() && Direction::ToService.export());
        assert!(!Direction::Off.import() && !Direction::Off.export());
        assert_eq!(Direction::parse("sideways"), None);
        assert_eq!(Direction::labels("Trakt")[1], "Only from Trakt to Kinovna");
    }

    #[test]
    fn progress_in_percent() {
        use super::percent;
        assert_eq!(percent(45_000, Some(100_000)), 45.0);
        assert_eq!(percent(1, Some(3)), 33.33);
        assert_eq!(percent(200, Some(100)), 100.0);
        assert_eq!(percent(10, None), 0.0);
    }
}
