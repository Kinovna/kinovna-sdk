//! Plugin catalog (like the Terraform Registry): a JSON index at a URL with a list of plugins, their
//! versions and packages for individual platforms with a SHA-256 checksum.
//!
//! ```json
//! { "name": "Kinovna plugins",
//!   "plugins": [ { "id": "histra", "name": "Histra.net", "description": "...", "author": "...",
//!     "permissions": ["library.read", "library.write", "network"],
//!     "versions": [ { "version": "1.0.0", "protocol": 1,
//!       "platforms": [ { "os": "linux", "arch": "x86_64", "url": "histra/1.0.0/linux_x86_64.zip",
//!                        "sha256": "…" } ] } ] } ] }
//! ```
//! A relative `url` is resolved against the index address.

use serde::{Deserialize, Serialize};

use crate::PluginError;
use crate::package::{compare_versions, platform};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogIndex {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub plugins: Vec<CatalogPlugin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogPlugin {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub versions: Vec<CatalogVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogVersion {
    pub version: String,
    pub protocol: u32,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub platforms: Vec<CatalogPackage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogPackage {
    pub os: String,
    pub arch: String,
    pub url: String,
    pub sha256: String,
}

/// Latest version of a plugin for the server's platform and its protocol.
pub fn latest_for_platform(plugin: &CatalogPlugin) -> Option<(&CatalogVersion, &CatalogPackage)> {
    let (os, arch) = platform();
    plugin
        .versions
        .iter()
        .filter(|v| v.protocol == kinovna_plugin_sdk::protocol::PROTOCOL_VERSION)
        .filter_map(|v| {
            v.platforms
                .iter()
                .find(|p| p.os == os && p.arch == arch)
                .map(|p| (v, p))
        })
        .max_by(|a, b| compare_versions(&a.0.version, &b.0.version))
}

/// Writes a package to the catalog index (publishing): plugin data from the manifest, the version is
/// created or extended with the platform (the same platform is overwritten). Plugins and versions are sorted.
pub fn add_package(
    index: &mut CatalogIndex,
    manifest: &crate::package::PackageManifest,
    url: &str,
    sha256: &str,
    notes: Option<&str>,
) {
    let pos = match index.plugins.iter().position(|p| p.id == manifest.id) {
        Some(i) => i,
        None => {
            index.plugins.push(CatalogPlugin {
                id: manifest.id.clone(),
                name: String::new(),
                description: String::new(),
                author: String::new(),
                homepage: String::new(),
                permissions: Vec::new(),
                versions: Vec::new(),
            });
            index.plugins.len() - 1
        }
    };
    let plugin = &mut index.plugins[pos];
    // description from the latest version
    let newest = plugin
        .versions
        .iter()
        .all(|v| compare_versions(&manifest.version, &v.version).is_ge());
    if newest {
        plugin.name = manifest.name.clone();
        plugin.description = manifest.description.clone();
        plugin.author = manifest.author.clone();
        plugin.homepage = manifest.homepage.clone();
        plugin.permissions = manifest.permissions.clone();
    }
    let version = match plugin
        .versions
        .iter()
        .position(|v| v.version == manifest.version)
    {
        Some(i) => &mut plugin.versions[i],
        None => {
            plugin.versions.push(CatalogVersion {
                version: manifest.version.clone(),
                protocol: manifest.protocol,
                notes: String::new(),
                platforms: Vec::new(),
            });
            plugin.versions.last_mut().expect("just pushed")
        }
    };
    version.protocol = manifest.protocol;
    if let Some(notes) = notes {
        version.notes = notes.to_owned();
    }
    version
        .platforms
        .retain(|p| !(p.os == manifest.os && p.arch == manifest.arch));
    version.platforms.push(CatalogPackage {
        os: manifest.os.clone(),
        arch: manifest.arch.clone(),
        url: url.to_owned(),
        sha256: sha256.to_owned(),
    });
    version
        .platforms
        .sort_by(|a, b| (&a.os, &a.arch).cmp(&(&b.os, &b.arch)));
    plugin
        .versions
        .sort_by(|a, b| compare_versions(&b.version, &a.version));
    index.plugins.sort_by(|a, b| a.id.cmp(&b.id));
}

/// Absolute package URL (relative to the index).
pub fn resolve(index_url: &str, url: &str) -> Result<String, PluginError> {
    let base = url::Url::parse(index_url)
        .map_err(|e| PluginError::Catalog(format!("invalid catalog URL: {e}")))?;
    base.join(url)
        .map(|u| u.to_string())
        .map_err(|e| PluginError::Catalog(format!("invalid package URL: {e}")))
}

/// URL for messages and logs: without the user name and password (a private catalog carries
/// its access token in the URL, `https://x:<token>@raw.githubusercontent.com/...`).
pub fn redact(url: &str) -> String {
    match url::Url::parse(url) {
        Ok(mut u) if !u.username().is_empty() || u.password().is_some() => {
            let _ = u.set_username("");
            let _ = u.set_password(None);
            u.to_string()
        }
        Ok(u) => u.to_string(),
        Err(_) => "invalid URL".to_owned(),
    }
}

/// Downloads the catalog index.
#[cfg(feature = "fetch")]
pub async fn fetch(http: &reqwest::Client, url: &str) -> Result<CatalogIndex, PluginError> {
    let shown = redact(url);
    let res = http
        .get(url)
        .send()
        .await
        .map_err(|e| PluginError::Catalog(format!("{shown}: {}", e.without_url())))?;
    if !res.status().is_success() {
        return Err(PluginError::Catalog(format!("{shown}: {}", res.status())));
    }
    res.json()
        .await
        .map_err(|e| PluginError::Catalog(format!("{shown}: invalid index: {}", e.without_url())))
}

/// Downloads a package and verifies SHA-256.
#[cfg(feature = "fetch")]
pub async fn download(
    http: &reqwest::Client,
    url: &str,
    sha256: &str,
) -> Result<Vec<u8>, PluginError> {
    let shown = redact(url);
    let res = http
        .get(url)
        .send()
        .await
        .map_err(|e| PluginError::Catalog(format!("{shown}: {}", e.without_url())))?;
    if !res.status().is_success() {
        return Err(PluginError::Catalog(format!("{shown}: {}", res.status())));
    }
    let bytes = res
        .bytes()
        .await
        .map_err(|e| PluginError::Catalog(format!("{shown}: {}", e.without_url())))?;
    if bytes.len() > crate::package::MAX_PACKAGE_BYTES {
        return Err(PluginError::Package("package is too large".into()));
    }
    let actual = crate::package::sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(sha256.trim()) {
        return Err(PluginError::Checksum {
            expected: sha256.to_owned(),
            actual,
        });
    }
    Ok(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_credentials_and_keeps_them_for_packages() {
        let index = "https://x:secret@raw.githubusercontent.com/o/r/catalog/index.json";
        assert_eq!(
            redact(index),
            "https://raw.githubusercontent.com/o/r/catalog/index.json"
        );
        let pkg = resolve(index, "webshare/1.1.1/linux_x86_64.zip").unwrap();
        assert!(
            pkg.starts_with("https://x:secret@raw.githubusercontent.com/o/r/catalog/webshare/")
        );
    }

    #[test]
    fn adds_packages_to_index() {
        let manifest = |version: &str, os: &str| crate::package::PackageManifest {
            id: "demo".into(),
            name: format!("Demo {version}"),
            version: version.into(),
            description: String::new(),
            author: String::new(),
            homepage: String::new(),
            protocol: 1,
            executable: "demo".into(),
            os: os.into(),
            arch: "x86_64".into(),
            permissions: vec!["network".into()],
        };
        let mut index = CatalogIndex {
            name: "Test".into(),
            plugins: Vec::new(),
        };
        add_package(&mut index, &manifest("1.0.0", "linux"), "a", "1", None);
        add_package(
            &mut index,
            &manifest("1.0.0", "windows"),
            "b",
            "2",
            Some("first"),
        );
        add_package(&mut index, &manifest("1.0.0", "linux"), "c", "3", None);
        add_package(&mut index, &manifest("0.9.0", "linux"), "d", "4", None);
        let p = &index.plugins[0];
        assert_eq!(p.name, "Demo 1.0.0");
        assert_eq!(p.versions.len(), 2);
        assert_eq!(p.versions[0].version, "1.0.0");
        assert_eq!(p.versions[0].notes, "first");
        let urls: Vec<&str> = p.versions[0]
            .platforms
            .iter()
            .map(|x| x.url.as_str())
            .collect();
        assert_eq!(urls, vec!["c", "b"]);
    }

    #[test]
    fn picks_latest_version_for_this_platform() {
        let (os, arch) = platform();
        let plugin: CatalogPlugin = serde_json::from_value(serde_json::json!({
            "id": "demo", "name": "Demo",
            "versions": [
                { "version": "1.2.0", "protocol": 1, "platforms": [ { "os": os, "arch": arch, "url": "a.zip", "sha256": "1" } ] },
                { "version": "1.10.0", "protocol": 1, "platforms": [ { "os": os, "arch": arch, "url": "b.zip", "sha256": "2" } ] },
                { "version": "2.0.0", "protocol": 99, "platforms": [ { "os": os, "arch": arch, "url": "c.zip", "sha256": "3" } ] },
                { "version": "3.0.0", "protocol": 1, "platforms": [ { "os": "plan9", "arch": arch, "url": "d.zip", "sha256": "4" } ] }
            ]
        }))
        .unwrap();
        let (v, p) = latest_for_platform(&plugin).unwrap();
        assert_eq!(v.version, "1.10.0");
        assert_eq!(p.url, "b.zip");
        assert_eq!(
            resolve("https://x.example/plugins/index.json", "demo/b.zip").unwrap(),
            "https://x.example/plugins/demo/b.zip"
        );
    }
}
