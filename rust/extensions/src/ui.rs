//! Server-driven UI: home screen blocks and item actions
//! (docs/rozsiritelnost-pluginy.md, ch. 5). A client silently skips an unknown block type.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::types::{ItemRef, JsonSchema, UserCtx};
use crate::{ExtResult, async_trait};

/// UI description format version.
pub const UI_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowStyle {
    Poster,
    Landscape,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockItem {
    pub item_id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiBlockBody {
    /// Row of cards.
    Row {
        title: String,
        style: RowStyle,
        items: Vec<BlockItem>,
        /// Page with all titles of the row ("View all"), path in the client.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<String>,
    },
    /// Highlighted title.
    Banner {
        item_id: Uuid,
        title: Option<String>,
        text: Option<String>,
    },
    /// Text notice.
    Notice { title: Option<String>, text: String },
    /// Grid of cards (multiple rows of posters, not a scrolling row).
    Grid {
        title: String,
        items: Vec<BlockItem>,
    },
    /// Large title card: poster, background, description and labels.
    Feature {
        item_id: Uuid,
        title: Option<String>,
        /// Description (without it the card shows only the title and labels).
        text: Option<String>,
        /// Short labels ("New", "Recommended"…).
        #[serde(default)]
        tags: Vec<String>,
    },
    /// Countdown to an event (premiere, new episode). After its time shows `ended_text`.
    Countdown {
        title: String,
        #[serde(with = "time::serde::rfc3339")]
        at: time::OffsetDateTime,
        text: Option<String>,
        /// Text after the time has elapsed (without it the client hides the block).
        ended_text: Option<String>,
        /// Library title (link and image), `None` = an event outside the library.
        item_id: Option<Uuid>,
        /// Background image (otherwise the title's background).
        image_url: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiBlock {
    /// `core.continue`, `plugin.csfd.top`...
    pub id: String,
    #[serde(flatten)]
    pub body: UiBlockBody,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiAction {
    pub id: String,
    pub label: String,
    /// Icon name (the client maps it to its own set).
    pub icon: Option<String>,
    pub input_schema: Option<JsonSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionResult {
    pub message: Option<String>,
    /// The client should reload the item detail.
    pub refresh: bool,
}

#[async_trait]
pub trait HomeBlockProvider: Send + Sync {
    fn id(&self) -> &str;
    /// Order on the home screen (lower first).
    fn order(&self) -> i32;
    async fn blocks(&self, ctx: &UserCtx) -> ExtResult<Vec<UiBlock>>;
}

#[async_trait]
pub trait ItemActionProvider: Send + Sync {
    fn id(&self) -> &str;
    async fn actions(&self, ctx: &UserCtx, item: &ItemRef) -> ExtResult<Vec<UiAction>>;
    async fn invoke(
        &self,
        ctx: &UserCtx,
        action_id: &str,
        item: &ItemRef,
        input: serde_json::Value,
    ) -> ExtResult<ActionResult>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_block_matches_documented_shape() {
        let block = UiBlock {
            id: "core.continue".into(),
            body: UiBlockBody::Row {
                title: "Pokračovat ve sledování".into(),
                style: RowStyle::Landscape,
                items: vec![],
                link: None,
            },
        };
        let json = serde_json::to_value(&block).unwrap();
        assert_eq!(json["id"], "core.continue");
        assert_eq!(json["type"], "row");
        assert_eq!(json["style"], "landscape");
    }

    #[test]
    fn new_blocks_have_documented_shape() {
        let at = time::OffsetDateTime::from_unix_timestamp(1_798_135_200).unwrap();
        let block = UiBlock {
            id: "plugin.x.premiere".into(),
            body: UiBlockBody::Countdown {
                title: "Premiéra".into(),
                at,
                text: None,
                ended_text: Some("Už je tu".into()),
                item_id: None,
                image_url: None,
            },
        };
        let json = serde_json::to_value(&block).unwrap();
        assert_eq!(json["type"], "countdown");
        assert_eq!(json["at"], "2026-12-24T18:00:00Z");
        let back: UiBlock = serde_json::from_value(json).unwrap();
        assert_eq!(back, block);
        let feature: UiBlock = serde_json::from_value(serde_json::json!({
            "id": "plugin.x.pick", "type": "feature", "item_id": Uuid::nil(), "title": null, "text": null
        }))
        .unwrap();
        assert!(matches!(feature.body, UiBlockBody::Feature { ref tags, .. } if tags.is_empty()));
    }
}
