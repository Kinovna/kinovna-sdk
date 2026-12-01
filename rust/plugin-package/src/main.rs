//! `kinovna-plugin` – a tool for releasing Kinovna plugins.
//!
//! ```text
//! kinovna-plugin pack [--target <os>/<arch>] <kinovna-plugin.json> <executable> [out-dir]
//! kinovna-plugin catalog <index.json> <package.zip> <url> [--notes <text>]
//! ```

use anyhow::Context;

fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("pack") => plugin_pack(),
        Some("catalog") => plugin_catalog(),
        _ => anyhow::bail!(
            "usage: kinovna-plugin pack [--target <os>/<arch>] <kinovna-plugin.json> <executable> [out-dir]
       kinovna-plugin catalog <index.json> <package.zip> <url> [--notes <text>]"
        ),
    }
}

/// Writes a package to the catalog's `index.json` (creating it if it does not exist): version and platform
/// from the package manifest, SHA-256 from the file, `url` absolute or relative to the index.
fn plugin_catalog() -> anyhow::Result<()> {
    use kinovna_plugin_package::catalog::{self, CatalogIndex};
    use kinovna_plugin_package::package;
    const USAGE: &str =
        "usage: kinovna-plugin catalog <index.json> <package.zip> <url> [--notes <text>]";
    let mut args: Vec<String> = std::env::args().skip(2).collect();
    let notes = match args.iter().position(|a| a == "--notes") {
        Some(i) => {
            let value = args.get(i + 1).cloned().context(USAGE)?;
            args.drain(i..=i + 1);
            Some(value)
        }
        None => None,
    };
    let (Some(index_path), Some(zip), Some(url)) = (args.first(), args.get(1), args.get(2)) else {
        anyhow::bail!(USAGE);
    };
    let bytes = std::fs::read(zip)?;
    let manifest = package::inspect_manifest(&bytes)?;
    let mut index: CatalogIndex = match std::fs::read_to_string(index_path) {
        Ok(text) => serde_json::from_str(&text)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => CatalogIndex {
            name: "Kinovna plugins".into(),
            plugins: Vec::new(),
        },
        Err(e) => return Err(e.into()),
    };
    let sha256 = package::sha256_hex(&bytes);
    catalog::add_package(&mut index, &manifest, url, &sha256, notes.as_deref());
    std::fs::write(
        index_path,
        serde_json::to_string_pretty(&index)?
            + "
",
    )?;
    println!(
        "{} {} {}/{} → {index_path}",
        manifest.id, manifest.version, manifest.os, manifest.arch
    );
    Ok(())
}

/// Packs a plugin (like a Terraform provider): `kinovna-plugin-<id>_<version>_<os>_<arch>.zip`
/// and prints the SHA-256 for the catalog. The platform is filled in from this machine, or from
/// `--target <os>/<arch>` for a cross-compiled binary.
fn plugin_pack() -> anyhow::Result<()> {
    use kinovna_plugin_package::package::{self, PackageManifest};
    const USAGE: &str = "usage: kinovna-plugin pack [--target <os>/<arch>] <kinovna-plugin.json> <executable> [out-dir]";
    let mut args: Vec<String> = std::env::args().skip(2).collect();
    // cross-compilation: the platform of the binary instead of the platform of this machine
    let target = match args.iter().position(|a| a == "--target") {
        Some(i) => {
            let value = args.get(i + 1).cloned().context(USAGE)?;
            args.drain(i..=i + 1);
            let (os, arch) = value.split_once('/').context(USAGE)?;
            Some((os.to_owned(), arch.to_owned()))
        }
        None => None,
    };
    let (Some(manifest), Some(executable)) = (args.first(), args.get(1)) else {
        anyhow::bail!(USAGE);
    };
    let out_dir = std::path::PathBuf::from(args.get(2).map_or("dist", String::as_str));
    let mut m: PackageManifest = serde_json::from_str(&std::fs::read_to_string(manifest)?)?;
    let (os, arch) = target.unwrap_or_else(|| {
        let (os, arch) = package::platform();
        (os.to_owned(), arch.to_owned())
    });
    m.os = os.clone();
    m.arch = arch.clone();
    if os == "windows" && !m.executable.ends_with(".exe") {
        m.executable.push_str(".exe");
    }
    // plugin page web UI: the `ui/` folder next to the manifest (a finished build)
    let ui_dir = std::path::Path::new(manifest)
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .join(package::UI_DIR);
    let ui = package::ui_files(&ui_dir)?;
    let extra: Vec<(&str, &std::path::Path)> = ui
        .iter()
        .map(|(name, path)| (name.as_str(), path.as_path()))
        .collect();
    let bytes = package::build(&m, std::path::Path::new(executable), &extra)?;
    // verification the same way as on installation (the platform may differ from this machine's)
    package::inspect_manifest(&bytes)?;
    std::fs::create_dir_all(&out_dir)?;
    let name = format!("kinovna-plugin-{}_{}_{os}_{arch}.zip", m.id, m.version);
    let path = out_dir.join(&name);
    std::fs::write(&path, &bytes)?;
    println!("{}", path.display());
    println!("sha256 {}", package::sha256_hex(&bytes));
    Ok(())
}
