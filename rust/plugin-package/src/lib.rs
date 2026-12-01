//! Packages and catalogs of Kinovna plugins (a model like Terraform): a plugin for one platform is a zip
//! with a manifest, an executable and an optional web UI; the catalog is an `index.json`
//! with versions, platforms and SHA-256. Used by the server (installation) and by the `kinovna-plugin`
//! tool (`pack`, `catalog`) when releasing plugins.
//!
//! - [`package`]: building, checking and unpacking a package;
//! - [`catalog`]: catalog index, version selection for a platform, download with verification.

pub mod catalog;
pub mod package;

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("invalid plugin package: {0}")]
    Package(String),
    #[error("catalog: {0}")]
    Catalog(String),
    #[error("checksum mismatch: expected {expected}, got {actual}")]
    Checksum { expected: String, actual: String },
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
