use crate::manifest::{PermissionDescriptor, PluginManifest};
use crate::permissions::{PermissionDiff, PermissionGuard};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

pub const MAX_ARCHIVE_BYTES: usize = 25 * 1024 * 1024;
pub const MAX_UNCOMPRESSED_TOTAL: u64 = 50 * 1024 * 1024;
pub const MAX_SINGLE_FILE_BYTES: u64 = 15 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
pub const MAX_ARCHIVE_FILES: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginPackageInspection {
    pub manifest: PluginManifest,
    pub sha256: String,
    pub archive_bytes: usize,
    pub uncompressed_bytes: u64,
    pub file_count: usize,
    pub permissions: Vec<PermissionDescriptor>,
    pub upgrade_from_version: Option<String>,
    pub upgrade_diff: Option<PermissionDiff>,
    pub is_signed: bool,
}

pub struct PluginInstaller;

impl PluginInstaller {
    pub fn sha256_bytes(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        format!("{:x}", hasher.finalize())
    }

    fn read_limited_string<R: Read>(reader: R, max_bytes: u64, label: &str) -> anyhow::Result<String> {
        let mut buf = Vec::new();
        reader
            .take(max_bytes + 1)
            .read_to_end(&mut buf)?;
        if (buf.len() as u64) > max_bytes {
            anyhow::bail!("{} exceeds max allowed size ({} bytes)", label, max_bytes);
        }
        String::from_utf8(buf).map_err(|e| anyhow::anyhow!("{} is not valid UTF-8: {}", label, e))
    }

    fn find_manifest_in_zip<R: Read + std::io::Seek>(
        zip: &mut ZipArchive<R>,
    ) -> anyhow::Result<PluginManifest> {
        let manifest_name = if zip.by_name("manifest.json").is_ok() {
            "manifest.json"
        } else if zip.by_name("plugin.json").is_ok() {
            "plugin.json"
        } else {
            anyhow::bail!("Archive does not contain manifest.json");
        };

        let file = zip.by_name(manifest_name)?;
        let content = Self::read_limited_string(file, MAX_MANIFEST_BYTES, manifest_name)?;
        PluginManifest::parse_str(&content)
    }

    /// Inspect and validate a `.nocpl` package in memory without extracting any files or executing JS.
    pub fn inspect_bytes(
        bytes: &[u8],
        existing_manifest: Option<&PluginManifest>,
    ) -> anyhow::Result<PluginPackageInspection> {
        if bytes.len() > MAX_ARCHIVE_BYTES {
            anyhow::bail!(
                "Archive size ({} bytes) exceeds maximum allowed ({} bytes)",
                bytes.len(),
                MAX_ARCHIVE_BYTES
            );
        }

        let sha256 = Self::sha256_bytes(bytes);
        let cursor = Cursor::new(bytes);
        let mut zip = ZipArchive::new(cursor)?;

        if zip.len() > MAX_ARCHIVE_FILES {
            anyhow::bail!(
                "Archive contains too many files ({}, max {})",
                zip.len(),
                MAX_ARCHIVE_FILES
            );
        }

        let manifest = Self::find_manifest_in_zip(&mut zip)?;
        let entry_norm = manifest.entry.replace('\\', "/");
        let custom_page_norm = manifest
            .ui
            .custom_page
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.replace('\\', "/"));
        let icon_norm = manifest
            .icon
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.replace('\\', "/"));
        let sidebar_icon_norm = manifest
            .ui
            .sidebar
            .as_ref()
            .and_then(|s| s.icon.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.replace('\\', "/"));

        let mut entry_found = false;
        let mut custom_page_found = custom_page_norm.is_none();
        let mut icon_found = icon_norm.is_none();
        let mut sidebar_icon_found = sidebar_icon_norm.is_none();
        let mut total_uncompressed: u64 = 0;

        for i in 0..zip.len() {
            let entry = zip.by_index(i)?;
            let Some(enclosed) = entry.enclosed_name() else {
                anyhow::bail!("Archive contains unsafe path traversal entry: {}", entry.name());
            };
            if entry.is_dir() {
                continue;
            }
            let declared_size = entry.size();
            if declared_size > MAX_SINGLE_FILE_BYTES {
                anyhow::bail!(
                    "File '{}' exceeds max single file size ({} bytes)",
                    entry.name(),
                    MAX_SINGLE_FILE_BYTES
                );
            }
            total_uncompressed = total_uncompressed.saturating_add(declared_size);
            if total_uncompressed > MAX_UNCOMPRESSED_TOTAL {
                anyhow::bail!(
                    "Archive uncompressed size exceeds limit ({} bytes)",
                    MAX_UNCOMPRESSED_TOTAL
                );
            }
            let rel = enclosed.to_string_lossy().replace('\\', "/");
            if rel == entry_norm {
                entry_found = true;
            }
            if custom_page_norm.as_deref() == Some(rel.as_str()) {
                custom_page_found = true;
            }
            if icon_norm.as_deref() == Some(rel.as_str()) {
                icon_found = true;
            }
            if sidebar_icon_norm.as_deref() == Some(rel.as_str()) {
                sidebar_icon_found = true;
            }
        }

        if !entry_found {
            anyhow::bail!("Declared entry script '{}' not found in archive", manifest.entry);
        }
        if !custom_page_found {
            anyhow::bail!(
                "Declared custom_page '{}' not found in archive",
                manifest.ui.custom_page.as_deref().unwrap_or("")
            );
        }
        if !icon_found {
            anyhow::bail!(
                "Declared plugin icon '{}' not found in archive",
                manifest.icon.as_deref().unwrap_or("")
            );
        }
        if !sidebar_icon_found {
            anyhow::bail!(
                "Declared sidebar icon '{}' not found in archive",
                manifest
                    .ui
                    .sidebar
                    .as_ref()
                    .and_then(|s| s.icon.as_deref())
                    .unwrap_or("")
            );
        }

        let is_signed = zip.by_name("SIGNATURE.ed25519").is_ok();
        let permissions = manifest.describe_permissions();
        let (upgrade_from_version, upgrade_diff) = match existing_manifest {
            Some(old) => (
                Some(old.version.clone()),
                Some(PermissionGuard::diff_upgrade(old, &manifest)),
            ),
            None => (None, None),
        };

        Ok(PluginPackageInspection {
            manifest,
            sha256,
            archive_bytes: bytes.len(),
            uncompressed_bytes: total_uncompressed,
            file_count: zip.len(),
            permissions,
            upgrade_from_version,
            upgrade_diff,
            is_signed,
        })
    }

    /// Inspect and read manifest.json from `.nocpl` archive file without extracting or executing code.
    pub fn read_manifest<P: AsRef<Path>>(archive_path: P) -> anyhow::Result<PluginManifest> {
        let bytes = std::fs::read(archive_path)?;
        Ok(Self::inspect_bytes(&bytes, None)?.manifest)
    }

    /// Safely extract and atomically install a `.nocpl` archive from raw bytes into `dest_dir/<plugin_id>`.
    pub fn install_bytes<D: AsRef<Path>>(
        bytes: &[u8],
        dest_dir: D,
    ) -> anyhow::Result<PluginManifest> {
        let inspection = Self::inspect_bytes(bytes, None)?;
        let manifest = inspection.manifest;

        std::fs::create_dir_all(dest_dir.as_ref())?;
        let final_dir = dest_dir.as_ref().join(&manifest.id);
        let staging_dir = dest_dir
            .as_ref()
            .join(format!(".staging_{}_{}", manifest.id, std::process::id()));

        if staging_dir.exists() {
            let _ = std::fs::remove_dir_all(&staging_dir);
        }
        std::fs::create_dir_all(&staging_dir)?;

        let extract_result: anyhow::Result<()> = (|| {
            let mut zip = ZipArchive::new(Cursor::new(bytes))?;
            let mut actual_total: u64 = 0;

            for i in 0..zip.len() {
                let file = zip.by_index(i)?;
                let Some(enclosed) = file.enclosed_name().map(|p| p.to_path_buf()) else {
                    anyhow::bail!("Unsafe zip path detected");
                };
                let outpath = staging_dir.join(enclosed);

                if file.is_dir() {
                    std::fs::create_dir_all(&outpath)?;
                    continue;
                }

                if let Some(parent) = outpath.parent() {
                    std::fs::create_dir_all(parent)?;
                }

                let mut outfile = File::create(&outpath)?;
                let mut limited = file.take(MAX_SINGLE_FILE_BYTES + 1);
                let copied = std::io::copy(&mut limited, &mut outfile)?;
                if copied > MAX_SINGLE_FILE_BYTES {
                    anyhow::bail!("Decompressed file exceeded single-file limit (Zip bomb guard)");
                }
                actual_total = actual_total.saturating_add(copied);
                if actual_total > MAX_UNCOMPRESSED_TOTAL {
                    anyhow::bail!("Decompressed archive exceeded total size limit (Zip bomb guard)");
                }
            }
            Ok(())
        })();

        if let Err(e) = extract_result {
            let _ = std::fs::remove_dir_all(&staging_dir);
            return Err(e);
        }

        // Atomic swap with rollback safety
        let backup_dir = dest_dir
            .as_ref()
            .join(format!(".backup_{}_{}", manifest.id, std::process::id()));
        if backup_dir.exists() {
            let _ = std::fs::remove_dir_all(&backup_dir);
        }

        let had_existing = final_dir.exists();
        if had_existing {
            std::fs::rename(&final_dir, &backup_dir)?;
        }

        if let Err(e) = std::fs::rename(&staging_dir, &final_dir) {
            if had_existing && backup_dir.exists() {
                let _ = std::fs::rename(&backup_dir, &final_dir);
            }
            let _ = std::fs::remove_dir_all(&staging_dir);
            return Err(e.into());
        }

        if had_existing && backup_dir.exists() {
            let _ = std::fs::remove_dir_all(&backup_dir);
        }

        Ok(manifest)
    }

    /// Extract plugin files into destination directory from disk path.
    pub fn install<P: AsRef<Path>, D: AsRef<Path>>(
        archive_path: P,
        dest_dir: D,
    ) -> anyhow::Result<PluginManifest> {
        let bytes = std::fs::read(archive_path)?;
        Self::install_bytes(&bytes, dest_dir)
    }

    /// Package a plugin directory into a validated `.nocpl` archive.
    pub fn pack_dir<S: AsRef<Path>, O: AsRef<Path>>(
        src_dir: S,
        out_path: O,
    ) -> anyhow::Result<PluginPackageInspection> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        use zip::ZipWriter;

        let src = src_dir.as_ref();
        if !src.is_dir() {
            anyhow::bail!("Source path {:?} is not a directory", src);
        }

        let manifest_path = if src.join("manifest.json").exists() {
            src.join("manifest.json")
        } else if src.join("plugin.json").exists() {
            src.join("plugin.json")
        } else {
            anyhow::bail!("No manifest.json or plugin.json found in {:?}", src);
        };

        let raw_manifest = std::fs::read_to_string(&manifest_path)?;
        let _ = PluginManifest::parse_str(&raw_manifest)?;

        fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> anyhow::Result<()> {
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || name == "node_modules" || name == "target" {
                    continue;
                }
                if path.is_dir() {
                    collect_files(root, &path, out)?;
                } else if path.is_file() {
                    if name.ends_with(".nocpl") {
                        continue;
                    }
                    let rel = path
                        .strip_prefix(root)?
                        .to_string_lossy()
                        .replace('\\', "/");
                    out.push((rel, path));
                }
            }
            Ok(())
        }

        let mut files = Vec::new();
        collect_files(src, src, &mut files)?;
        files.sort_by(|a, b| a.0.cmp(&b.0));

        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            for (rel, path) in &files {
                zip.start_file(rel, opts)?;
                let data = std::fs::read(path)?;
                zip.write_all(&data)?;
            }
            zip.finish()?;
        }

        let bytes = buf.into_inner();
        let inspection = Self::inspect_bytes(&bytes, None)?;
        if let Some(parent) = out_path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(out_path, &bytes)?;
        Ok(inspection)
    }

    /// Locate all installed plugins in directory.
    pub fn list_installed<P: AsRef<Path>>(plugins_dir: P) -> Vec<(PluginManifest, PathBuf)> {
        let mut list = Vec::new();
        if let Ok(entries) = std::fs::read_dir(plugins_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    if name.starts_with('.') {
                        continue;
                    }
                    let manifest_path = if path.join("manifest.json").exists() {
                        path.join("manifest.json")
                    } else if path.join("plugin.json").exists() {
                        path.join("plugin.json")
                    } else {
                        continue;
                    };

                    if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                        if let Ok(manifest) = PluginManifest::parse_str(&content) {
                            list.push((manifest, path));
                        }
                    }
                }
            }
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn build_zip(files: Vec<(&str, &[u8])>) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            for (name, data) in files {
                zip.start_file(name, opts).unwrap();
                zip.write_all(data).unwrap();
            }
            zip.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn test_inspect_and_install_bytes() {
        let manifest = r#"{
            "manifest_version": 2,
            "id": "com.test.installer",
            "name": "Installer Test",
            "version": "1.0.0",
            "description": "Tests install pipeline",
            "author": "QA",
            "api_version": "2.0",
            "min_app_version": "0.1.0",
            "entry": "main.js",
            "permissions": {
                "required": ["storage", "chat.send"],
                "optional": ["notifications"],
                "network": ["https://api.anilibria.tv/*"]
            }
        }"#;

        let zip_bytes = build_zip(vec![
            ("manifest.json", manifest.as_bytes()),
            ("main.js", b"noc.log('installed');"),
        ]);

        let info = PluginInstaller::inspect_bytes(&zip_bytes, None).unwrap();
        assert_eq!(info.manifest.id, "com.test.installer");
        assert!(!info.sha256.is_empty());
        assert!(!info.is_signed);
        assert!(info.permissions.iter().any(|p| p.code == "chat.send"));

        let dest = std::env::temp_dir().join(format!("noc_inst_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dest);
        let installed = PluginInstaller::install_bytes(&zip_bytes, &dest).unwrap();
        assert_eq!(installed.id, "com.test.installer");
        assert!(dest.join("com.test.installer").join("main.js").exists());
        let _ = std::fs::remove_dir_all(&dest);
    }

    #[test]
    fn test_rejects_zip_slip_and_missing_entry() {
        let manifest = r#"{
            "id": "com.test.bad",
            "name": "Bad",
            "version": "1.0.0",
            "description": "Bad",
            "author": "Bad",
            "api_version": "2.0",
            "min_app_version": "0.1.0",
            "entry": "main.js"
        }"#;

        let zip_slip = build_zip(vec![
            ("manifest.json", manifest.as_bytes()),
            ("main.js", b""),
            ("../../evil.txt", b"pwned"),
        ]);
        assert!(PluginInstaller::inspect_bytes(&zip_slip, None).is_err());

        let missing_entry = build_zip(vec![("manifest.json", manifest.as_bytes())]);
        assert!(PluginInstaller::inspect_bytes(&missing_entry, None).is_err());
    }
}
