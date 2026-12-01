//! Plugin package (like a Terraform provider): a zip for one platform with the manifest
//! `kinovna-plugin.json` and an executable.
//!
//! ```text
//! kinovna-plugin-histra_1.0.0_linux_x86_64.zip
//! ├── kinovna-plugin.json   { "id": "histra", "version": "1.0.0", "executable": "kinovna-plugin-histra", ... }
//! └── kinovna-plugin-histra
//! ```

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::PluginError;

pub const MANIFEST: &str = "kinovna-plugin.json";
/// Max. package size.
pub const MAX_PACKAGE_BYTES: usize = 200 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackageManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub homepage: String,
    /// Plugin protocol version.
    pub protocol: u32,
    /// Name of the executable in the package.
    pub executable: String,
    /// `linux`, `windows`, `macos` (empty = any, e.g. a script).
    #[serde(default)]
    pub os: String,
    /// `x86_64`, `aarch64` (empty = any).
    #[serde(default)]
    pub arch: String,
    /// Permissions the plugin requests (`library.read`, `library.write`, `network`).
    #[serde(default)]
    pub permissions: Vec<String>,
}

/// Server platform (`linux`/`x86_64`).
pub fn platform() -> (&'static str, &'static str) {
    (std::env::consts::OS, std::env::consts::ARCH)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Valid plugin ID: lowercase letters, digits and hyphens (2–40 characters).
pub fn valid_id(id: &str) -> bool {
    (2..=40).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
}

/// Reads and verifies the package manifest (without unpacking), including this server's platform.
pub fn read_manifest(bytes: &[u8]) -> Result<PackageManifest, PluginError> {
    let manifest = inspect_manifest(bytes)?;
    let (os, arch) = platform();
    if (!manifest.os.is_empty() && manifest.os != os)
        || (!manifest.arch.is_empty() && manifest.arch != arch)
    {
        return Err(PluginError::Package(format!(
            "package is for {}/{}, server runs on {os}/{arch}",
            manifest.os, manifest.arch
        )));
    }
    Ok(manifest)
}

/// Reads and verifies the package manifest for any platform (checking a cross-compiled
/// package when packing).
pub fn inspect_manifest(bytes: &[u8]) -> Result<PackageManifest, PluginError> {
    if bytes.len() > MAX_PACKAGE_BYTES {
        return Err(PluginError::Package("package is too large".into()));
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| PluginError::Package(format!("not a zip package: {e}")))?;
    let mut raw = String::new();
    zip.by_name(MANIFEST)
        .map_err(|_| PluginError::Package(format!("{MANIFEST} is missing")))?
        .read_to_string(&mut raw)
        .map_err(|e| PluginError::Package(e.to_string()))?;
    let manifest: PackageManifest = serde_json::from_str(&raw)
        .map_err(|e| PluginError::Package(format!("invalid {MANIFEST}: {e}")))?;
    if !valid_id(&manifest.id) {
        return Err(PluginError::Package(format!(
            "invalid plugin id {}",
            manifest.id
        )));
    }
    if manifest.version.trim().is_empty() {
        return Err(PluginError::Package("missing version".into()));
    }
    if manifest.protocol != kinovna_plugin_sdk::protocol::PROTOCOL_VERSION {
        return Err(PluginError::Package(format!(
            "plugin speaks protocol {}, server {}",
            manifest.protocol,
            kinovna_plugin_sdk::protocol::PROTOCOL_VERSION
        )));
    }
    if manifest.executable.contains(['/', '\\']) || zip.by_name(&manifest.executable).is_err() {
        return Err(PluginError::Package(format!(
            "executable {} is missing in the package",
            manifest.executable
        )));
    }
    Ok(manifest)
}

/// Unpacks the package into `dir` (via a temporary folder, paths outside the folder are rejected).
/// Returns the path to the executable.
pub fn unpack(
    bytes: &[u8],
    manifest: &PackageManifest,
    dir: &Path,
) -> Result<PathBuf, PluginError> {
    let parent = dir
        .parent()
        .ok_or_else(|| PluginError::Package("invalid install dir".into()))?;
    std::fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".unpack-{}", uuid::Uuid::now_v7().simple()));
    let result = (|| -> Result<(), PluginError> {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| PluginError::Package(e.to_string()))?;
        for i in 0..zip.len() {
            let mut entry = zip
                .by_index(i)
                .map_err(|e| PluginError::Package(e.to_string()))?;
            let Some(rel) = entry.enclosed_name() else {
                return Err(PluginError::Package(format!(
                    "unsafe path {}",
                    entry.name().unwrap_or_default()
                )));
            };
            let target = tmp.join(rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&target)?;
                continue;
            }
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut out = std::fs::File::create(&target)?;
            std::io::copy(&mut entry, &mut out)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let exe = tmp.join(&manifest.executable);
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755))?;
    }
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::rename(&tmp, dir)?;
    Ok(dir.join(&manifest.executable))
}

/// Builds a package for the current platform: the manifest and the executable (under the name
/// from `manifest.executable`), optionally further files.
pub fn build(
    manifest: &PackageManifest,
    executable: &Path,
    extra: &[(&str, &Path)],
) -> Result<Vec<u8>, PluginError> {
    use std::io::Write;
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o755);
        let err = |e: zip::result::ZipError| PluginError::Package(e.to_string());
        zip.start_file(MANIFEST, opts).map_err(err)?;
        zip.write_all(
            serde_json::to_string_pretty(manifest)
                .expect("manifest serializes")
                .as_bytes(),
        )?;
        zip.start_file(manifest.executable.as_str(), opts)
            .map_err(err)?;
        zip.write_all(&std::fs::read(executable)?)?;
        for (name, path) in extra {
            zip.start_file(*name, opts).map_err(err)?;
            zip.write_all(&std::fs::read(path)?)?;
        }
        zip.finish().map_err(err)?;
    }
    Ok(buf.into_inner())
}

/// Plugin web UI folder in the package (plugin pages).
pub const UI_DIR: &str = "ui";

/// Web UI files from the folder `dir` as package entries `ui/<path>` (for [`build`]).
/// Hidden files are skipped, a missing folder = no UI.
pub fn ui_files(dir: &Path) -> Result<Vec<(String, PathBuf)>, PluginError> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                walk(base, &path, out)?;
            } else if let Ok(rel) = path.strip_prefix(base) {
                let rel: Vec<String> = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                out.push((format!("{UI_DIR}/{}", rel.join("/")), path));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    if dir.is_dir() {
        walk(dir, dir, &mut out)?;
    }
    out.sort();
    Ok(out)
}

/// Version comparison `1.2.10` > `1.2.9` (non-numeric parts as text).
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |v: &str| -> Vec<(u64, String)> {
        v.trim_start_matches('v')
            .split(['.', '-', '+'])
            .map(|p| (p.parse::<u64>().unwrap_or(0), p.to_owned()))
            .collect()
    };
    parts(a).cmp(&parts(b))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    pub fn package(manifest: &serde_json::Value, files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file(MANIFEST, opts).unwrap();
            zip.write_all(manifest.to_string().as_bytes()).unwrap();
            for (name, data) in files {
                zip.start_file(*name, opts).unwrap();
                zip.write_all(data).unwrap();
            }
            zip.finish().unwrap();
        }
        buf.into_inner()
    }

    fn manifest(id: &str) -> serde_json::Value {
        serde_json::json!({
            "id": id, "name": "Demo", "version": "1.0.0", "protocol": 1, "executable": "demo",
            "permissions": ["library.read"]
        })
    }

    #[test]
    fn reads_and_unpacks_packages() {
        let bytes = package(
            &manifest("demo"),
            &[("demo", b"#!/bin/sh\n"), ("data/x.txt", b"x")],
        );
        let m = read_manifest(&bytes).unwrap();
        assert_eq!(m.id, "demo");
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("demo").join("1.0.0");
        let exe = unpack(&bytes, &m, &target).unwrap();
        assert!(exe.is_file());
        assert!(target.join("data/x.txt").is_file());
        // reinstalling the same version replaces the folder
        unpack(&bytes, &m, &target).unwrap();
    }

    #[test]
    fn rejects_bad_packages() {
        assert!(read_manifest(b"not a zip").is_err());
        assert!(read_manifest(&package(&manifest("Bad_ID"), &[("demo", b"")])).is_err());
        assert!(
            read_manifest(&package(&manifest("demo"), &[])).is_err(),
            "executable missing"
        );
        let mut wrong = manifest("demo");
        wrong["protocol"] = serde_json::json!(99);
        assert!(read_manifest(&package(&wrong, &[("demo", b"")])).is_err());
        let mut other = manifest("demo");
        other["os"] = serde_json::json!("plan9");
        assert!(read_manifest(&package(&other, &[("demo", b"")])).is_err());
        let evil = package(&manifest("demo"), &[("demo", b""), ("../evil", b"x")]);
        let m = read_manifest(&evil).unwrap();
        let dir = tempfile::tempdir().unwrap();
        assert!(unpack(&evil, &m, &dir.path().join("demo").join("1")).is_err());
    }

    #[test]
    fn versions_compare_numerically() {
        use std::cmp::Ordering::*;
        assert_eq!(compare_versions("1.2.10", "1.2.9"), Greater);
        assert_eq!(compare_versions("v2.0.0", "1.9.9"), Greater);
        assert_eq!(compare_versions("1.0.0", "1.0.0"), Equal);
        assert!(valid_id("histra") && valid_id("my-plugin2") && !valid_id("-x") && !valid_id("a"));
    }
}
