//! Server extension points (docs/rozsiritelnost-pluginy.md).
//!
//! The core works exclusively with the traits and [`ExtensionRegistry`] from this crate. Built-in features
//! (TMDB, local and HTTP sources, the default parser) are their first implementations in the `builtin-*`
//! crates. The types passing through the interfaces are serializable, because in Phase 7
//! plugins will receive them too, via WASM or JSON-RPC.

mod error;
pub mod events;
pub mod files;
pub mod host;
pub mod import;
pub mod jobs;
pub mod links;
pub mod lists;
pub mod metadata;
pub mod mirror;
pub mod notify;
pub mod pages;
pub mod parser;
pub mod playback;
mod registry;
pub mod segments;
pub mod settings;
pub mod source;
pub mod subtitle;
pub mod system;
pub mod tasks;
pub mod transform;
pub mod types;
pub mod ui;

pub use async_trait::async_trait;
pub use error::{ExtError, ExtResult};
pub use registry::{
    DEFAULT_CALL_TIMEOUT, ExtensionRegistry, ExtensionRegistryBuilder, PluginExtensions,
    PluginPermission, UserSettingGroup, collect_home_blocks, with_timeout,
};

/// Extension interface version (semver major). Increased on an incompatible change.
pub const EXTENSION_API_VERSION: u32 = 1;
