//! Notifications to users from extensions (the bell in the Kinovna header).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{ExtResult, async_trait};

/// Maximum length of a notification title and text (characters); longer ones are truncated.
pub const TITLE_MAX: usize = 200;
pub const BODY_MAX: usize = 1000;

/// A notification and who to send it to: selected users and/or everyone with a permission. Disabled
/// users and those in `except` (typically whoever did the action) do not receive it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Notify {
    #[serde(default)]
    pub users: Vec<Uuid>,
    /// Specific permission (`plugin.<id>.manage`); a plugin may only use its own.
    #[serde(default)]
    pub permission: Option<String>,
    #[serde(default)]
    pub except: Vec<Uuid>,
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    /// Path in Kinovna (`/items/…`, `/plugins/<id>/<page>?…`).
    #[serde(default)]
    pub link: Option<String>,
}

/// Sending a notification; returns the number of recipients.
#[async_trait]
pub trait Notifier: Send + Sync {
    async fn notify(&self, source: &str, notify: Notify) -> ExtResult<u32>;
}

/// The link must lead inside Kinovna (a path from the root, not `//other.server` or `javascript:`).
pub fn valid_link(link: &str) -> bool {
    link.starts_with('/')
        && !link.starts_with("//")
        && !link.contains('\\')
        && link.len() <= 500
        && !link.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_stay_inside() {
        assert!(valid_link("/items/abc"));
        assert!(valid_link("/plugins/requests/requests?id=3"));
        assert!(!valid_link("//evil.example"));
        assert!(!valid_link("/\\evil.example"));
        assert!(!valid_link("https://evil.example"));
        assert!(!valid_link("javascript:alert(1)"));
        assert!(!valid_link("/a\nb"));
    }
}
