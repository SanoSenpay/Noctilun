use anyhow::{anyhow, Result};
use base64::Engine;
use futures_util::StreamExt;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const DEFAULT_ENDPOINTS: &[&str] = &[
    "https://noctilun-updater-worker.sanosenpay.workers.dev/noctilun/latest.json",
    "https://api.foxen.site/noctilun/latest.json",
    "https://github.com/SanoSenpay/Noctilun/releases/latest/download/latest.json",
];

pub const NOCTILUN_MINISIGN_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEYxMzkwMkUxRUFFRTRCNDAKUldSQVMrN3E0UUk1OFZ5OE5CSW5QYjJaR3NKcE53TVZQcFhhYWMxUlVjbFYvdmNmL3pZc1YzZzYK";

const MAX_ARCHIVE_BYTES: usize = 300 * 1024 * 1024;
const MAX_SINGLE_FILE_BYTES: u64 = 250 * 1024 * 1024;
const MAX_TOTAL_EXTRACTED_BYTES: u64 = 500 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformAsset {
    pub url: String,
    pub signature: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub fallback_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub pub_date: Option<String>,
    #[serde(default)]
    pub platforms: HashMap<String, PlatformAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
    pub speed_bps: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckInfo {
    pub version: String,
    pub notes: Option<String>,
    pub url: String,
    pub fallback_url: Option<String>,
    pub signature: String,
    pub sha256: Option<String>,
}

/// Parse SemVer (`1.2.3`) into numeric tuple for strict ordering.
fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn current_platform_key() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "windows-aarch64-zip"
    } else {
        "windows-x86_64-zip"
    }
}

fn is_zip_url(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.to_ascii_lowercase().ends_with(".zip")
}

pub fn pick_windows_zip_asset(manifest: &UpdateManifest) -> Option<&PlatformAsset> {
    manifest
        .platforms
        .get(current_platform_key())
        .or_else(|| manifest.platforms.get("windows-x86_64-zip"))
        .or_else(|| {
            manifest
                .platforms
                .get("windows-x86_64")
                .filter(|a| is_zip_url(&a.url))
        })
}

pub async fn fetch_latest_manifest(endpoints: &[&str]) -> Result<UpdateManifest> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Noctilun-Updater/2.0")
        .build()?;

    let mut errors = Vec::new();
    for &ep in endpoints {
        match client.get(ep).send().await {
            Ok(resp) if resp.status().is_success() => {
                match resp.json::<UpdateManifest>().await {
                    Ok(manifest) => return Ok(manifest),
                    Err(e) => errors.push(format!("{}: invalid JSON ({})", ep, e)),
                }
            }
            Ok(resp) => errors.push(format!("{}: HTTP {}", ep, resp.status())),
            Err(e) => errors.push(format!("{}: {}", ep, e)),
        }
    }
    Err(anyhow!(
        "Failed to fetch update manifest from all endpoints: {}",
        errors.join(" | ")
    ))
}

fn decode_maybe_base64_minisign_text(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.starts_with("untrusted comment:") {
        return Ok(trimmed.to_string());
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .map_err(|e| anyhow!("Failed to base64-decode minisign payload: {}", e))?;
    String::from_utf8(decoded).map_err(|e| anyhow!("Minisign payload is not UTF-8: {}", e))
}

/// Verify an Ed25519 minisign signature (compatible with `tauri signer sign` output).
pub fn verify_minisign_signature(
    data: &[u8],
    signature_raw_or_b64: &str,
    pubkey_raw_or_b64: &str,
) -> Result<()> {
    let pub_text = decode_maybe_base64_minisign_text(pubkey_raw_or_b64)?;
    let pub_key_line = pub_text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("untrusted comment:"))
        .ok_or_else(|| anyhow!("Missing public key line in minisign key"))?;

    let pk = PublicKey::from_base64(pub_key_line)
        .map_err(|e| anyhow!("Invalid minisign public key: {:?}", e))?;

    let sig_text = decode_maybe_base64_minisign_text(signature_raw_or_b64)?;
    let sig = Signature::decode(&sig_text)
        .map_err(|e| anyhow!("Invalid minisign signature: {:?}", e))?;

    pk.verify(data, &sig, false)
        .map_err(|e| anyhow!("Signature verification failed: {:?}", e))?;
    Ok(())
}

pub fn verify_sha256(data: &[u8], expected_hex: &str) -> Result<()> {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let actual = format!("{:x}", hasher.finalize());
    if actual.eq_ignore_ascii_case(expected_hex.trim()) {
        Ok(())
    } else {
        Err(anyhow!(
            "SHA-256 mismatch: expected {}, got {}",
            expected_hex.trim(),
            actual
        ))
    }
}

pub async fn download_with_progress<F>(
    url: &str,
    fallback_url: Option<&str>,
    mut on_progress: F,
) -> Result<Vec<u8>>
where
    F: FnMut(DownloadProgress),
{
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(300))
        .user_agent("Noctilun-Updater/2.0")
        .build()?;

    let mut urls = vec![url];
    if let Some(fb) = fallback_url {
        if fb != url && !fb.trim().is_empty() {
            urls.push(fb);
        }
    }

    let mut last_err = String::new();
    for target in urls {
        let resp = match client.get(target).send().await {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                last_err = format!("{} -> HTTP {}", target, r.status());
                continue;
            }
            Err(e) => {
                last_err = format!("{} -> {}", target, e);
                continue;
            }
        };

        let total_bytes = resp.content_length().unwrap_or(0);
        if total_bytes > MAX_ARCHIVE_BYTES as u64 {
            return Err(anyhow!("Update archive exceeds maximum size limit"));
        }

        let mut buf = Vec::with_capacity(total_bytes.min(32 * 1024 * 1024) as usize);
        let mut stream = resp.bytes_stream();
        let started = Instant::now();
        let mut last_emit = Instant::now() - Duration::from_millis(200);

        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| anyhow!("Download interrupted: {}", e))?;
            if buf.len().saturating_add(chunk.len()) > MAX_ARCHIVE_BYTES {
                return Err(anyhow!("Update archive exceeded maximum size limit"));
            }
            buf.extend_from_slice(&chunk);

            let downloaded = buf.len() as u64;
            if last_emit.elapsed() >= Duration::from_millis(80) || (total_bytes > 0 && downloaded >= total_bytes) {
                last_emit = Instant::now();
                let secs = started.elapsed().as_secs_f64().max(0.05);
                let speed_bps = (downloaded as f64 / secs) as u64;
                let percent = if total_bytes > 0 {
                    ((downloaded * 100) / total_bytes).min(100) as u8
                } else {
                    0
                };
                on_progress(DownloadProgress {
                    downloaded_bytes: downloaded,
                    total_bytes,
                    percent,
                    speed_bps,
                });
            }
        }

        on_progress(DownloadProgress {
            downloaded_bytes: buf.len() as u64,
            total_bytes: if total_bytes > 0 { total_bytes } else { buf.len() as u64 },
            percent: 100,
            speed_bps: 0,
        });
        return Ok(buf);
    }

    Err(anyhow!("Download failed: {}", last_err))
}

/// Extract a verified `.zip` update archive safely into `staging_dir` (Zip Slip & symlink protected).
pub fn extract_zip_safely(bytes: &[u8], staging_dir: &Path) -> Result<()> {
    if staging_dir.exists() {
        let _ = std::fs::remove_dir_all(staging_dir);
    }
    std::fs::create_dir_all(staging_dir)?;

    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut total_extracted: u64 = 0;

    for i in 0..zip.len() {
        let file = zip.by_index(i)?;
        if let Some(mode) = file.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                anyhow::bail!("Zip contains forbidden symlink entry: {}", file.name());
            }
        }
        let Some(enclosed) = file.enclosed_name().map(|p| p.to_path_buf()) else {
            anyhow::bail!("Zip Slip path traversal detected: {}", file.name());
        };
        if file.size() > MAX_SINGLE_FILE_BYTES {
            anyhow::bail!("Archive entry '{}' exceeds single-file limit", file.name());
        }

        let outpath = staging_dir.join(enclosed);
        if file.is_dir() {
            std::fs::create_dir_all(&outpath)?;
            continue;
        }
        if let Some(parent) = outpath.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut outfile = File::create(&outpath)?;
        let mut limited = std::io::Read::take(file, MAX_SINGLE_FILE_BYTES + 1);
        let copied = std::io::copy(&mut limited, &mut outfile)?;
        if copied > MAX_SINGLE_FILE_BYTES {
            anyhow::bail!("Decompressed entry exceeded single-file limit");
        }
        total_extracted = total_extracted.saturating_add(copied);
        if total_extracted > MAX_TOTAL_EXTRACTED_BYTES {
            anyhow::bail!("Decompressed archive exceeded total limit");
        }
    }

    Ok(())
}

/// Atomically replace `target_dir` with `staging_dir` with backup rollback on failure.
pub fn atomic_swap_dir(staging_dir: &Path, target_dir: &Path) -> Result<()> {
    if let Some(parent) = target_dir.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let backup_dir = target_dir.with_extension(format!("bak_{}", std::process::id()));
    if backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    let had_existing = target_dir.exists();
    if had_existing {
        std::fs::rename(target_dir, &backup_dir)?;
    }

    if let Err(e) = std::fs::rename(staging_dir, target_dir) {
        if had_existing && backup_dir.exists() {
            let _ = std::fs::rename(&backup_dir, target_dir);
        }
        return Err(e.into());
    }

    if had_existing && backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }
    Ok(())
}

pub fn default_install_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\ProgramData"))
        .join("Noctilun")
}

#[cfg(target_os = "windows")]
fn run_hidden_powershell(script: &str) -> Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("PowerShell command failed: {}", err.trim());
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

#[cfg(target_os = "windows")]
pub fn create_windows_shortcut(
    target_exe: &Path,
    lnk_path: &Path,
    working_dir: &Path,
    description: &str,
) -> Result<()> {
    if let Some(parent) = lnk_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $sc = $ws.CreateShortcut('{}'); \
         $sc.TargetPath = '{}'; \
         $sc.WorkingDirectory = '{}'; \
         $sc.Description = '{}'; \
         $sc.IconLocation = '{},0'; \
         $sc.Save()",
        ps_escape(&lnk_path.to_string_lossy()),
        ps_escape(&target_exe.to_string_lossy()),
        ps_escape(&working_dir.to_string_lossy()),
        ps_escape(description),
        ps_escape(&target_exe.to_string_lossy()),
    );
    run_hidden_powershell(&script)
}

#[cfg(not(target_os = "windows"))]
pub fn create_windows_shortcut(
    _target_exe: &Path,
    _lnk_path: &Path,
    _working_dir: &Path,
    _description: &str,
) -> Result<()> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn register_windows_uninstaller(
    install_dir: &Path,
    version: &str,
    uninstaller_exe: &Path,
) -> Result<()> {
    let uninstall_cmd = format!("\"{}\" --uninstall", uninstaller_exe.to_string_lossy());
    let script = format!(
        "$reg = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Noctilun'; \
         New-Item -Path $reg -Force | Out-Null; \
         Set-ItemProperty -Path $reg -Name 'DisplayName' -Value 'Noctilun'; \
         Set-ItemProperty -Path $reg -Name 'Publisher' -Value 'SanoSenpay'; \
         Set-ItemProperty -Path $reg -Name 'DisplayVersion' -Value '{}'; \
         Set-ItemProperty -Path $reg -Name 'InstallLocation' -Value '{}'; \
         Set-ItemProperty -Path $reg -Name 'DisplayIcon' -Value '{}\\app\\noctilun.exe,0'; \
         Set-ItemProperty -Path $reg -Name 'UninstallString' -Value '{}'; \
         Set-ItemProperty -Path $reg -Name 'NoModify' -Value 1 -Type DWord; \
         Set-ItemProperty -Path $reg -Name 'NoRepair' -Value 1 -Type DWord",
        ps_escape(version),
        ps_escape(&install_dir.to_string_lossy()),
        ps_escape(&install_dir.to_string_lossy()),
        ps_escape(&uninstall_cmd),
    );
    run_hidden_powershell(&script)
}

#[cfg(not(target_os = "windows"))]
pub fn register_windows_uninstaller(
    _install_dir: &Path,
    _version: &str,
    _uninstaller_exe: &Path,
) -> Result<()> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn remove_windows_uninstaller_and_shortcuts() -> Result<()> {
    let script = r#"
        Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Noctilun' -Recurse -Force -ErrorAction SilentlyContinue;
        $runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run';
        if (Test-Path $runKey) { Remove-ItemProperty -Path $runKey -Name 'Noctilun' -ErrorAction SilentlyContinue };
        $desktop = [Environment]::GetFolderPath('Desktop');
        $startMenu = [Environment]::GetFolderPath('StartMenu');
        Remove-Item (Join-Path $desktop 'Noctilun.lnk') -Force -ErrorAction SilentlyContinue;
        Remove-Item (Join-Path $startMenu 'Programs\Noctilun') -Recurse -Force -ErrorAction SilentlyContinue;
    "#;
    run_hidden_powershell(script)
}

#[cfg(not(target_os = "windows"))]
pub fn remove_windows_uninstaller_and_shortcuts() -> Result<()> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn set_windows_autostart(exe_path: &Path, enabled: bool) -> Result<()> {
    let script = if enabled {
        format!(
            "$run = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run'; \
             New-Item -Path $run -Force | Out-Null; \
             Set-ItemProperty -Path $run -Name 'Noctilun' -Value '\"{}\" --minimized'",
            ps_escape(&exe_path.to_string_lossy())
        )
    } else {
        "$run = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run'; \
         if (Test-Path $run) { Remove-ItemProperty -Path $run -Name 'Noctilun' -ErrorAction SilentlyContinue }"
            .to_string()
    };
    run_hidden_powershell(&script)
}

#[cfg(not(target_os = "windows"))]
pub fn set_windows_autostart(_exe_path: &Path, _enabled: bool) -> Result<()> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn start_menu_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(default_install_dir)
        .join("Microsoft\\Windows\\Start Menu\\Programs\\Noctilun")
}

#[cfg(target_os = "windows")]
pub fn desktop_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(default_install_dir)
        .join("Desktop")
}

/// Spawn a detached helper that waits for `current_pid` to exit, swaps `app_dir` with `staging_dir`
/// (preserving `backups` and user data in `%LOCALAPPDATA%\Noctilun`), and relaunches `relaunch_exe`.
#[cfg(target_os = "windows")]
pub fn spawn_windows_self_update_swap(
    current_pid: u32,
    staging_dir: &Path,
    app_dir: &Path,
    relaunch_exe: &Path,
) -> Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    const DETACHED_PROCESS: u32 = 0x00000008;

    let temp_ps1 = std::env::temp_dir().join(format!("noctilun_apply_update_{}.ps1", current_pid));
    let backup_dir = app_dir.with_extension(format!("bak_{}", current_pid));

    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$targetPid = {pid}
$staging = '{staging}'
$appDir = '{app_dir}'
$backup = '{backup}'
$relaunch = '{relaunch}'

for ($i = 0; $i -lt 120; $i++) {{
    if (-not (Get-Process -Id $targetPid -ErrorAction SilentlyContinue)) {{ break }}
    Start-Sleep -Milliseconds 250
}}
Start-Sleep -Milliseconds 300

if (Test-Path $backup) {{ Remove-Item -Path $backup -Recurse -Force -ErrorAction SilentlyContinue }}
if (Test-Path $appDir) {{
    Move-Item -Path $appDir -Destination $backup -Force
}}
try {{
    Move-Item -Path $staging -Destination $appDir -Force
    if (Test-Path $backup) {{ Remove-Item -Path $backup -Recurse -Force -ErrorAction SilentlyContinue }}
}} catch {{
    if ((Test-Path $backup) -and (-not (Test-Path $appDir))) {{
        Move-Item -Path $backup -Destination $appDir -Force
    }}
    throw
}}

Start-Process -FilePath $relaunch -WorkingDirectory (Split-Path -Parent $relaunch)
Remove-Item -Path $PSCommandPath -Force -ErrorAction SilentlyContinue
"#,
        pid = current_pid,
        staging = ps_escape(&staging_dir.to_string_lossy()),
        app_dir = ps_escape(&app_dir.to_string_lossy()),
        backup = ps_escape(&backup_dir.to_string_lossy()),
        relaunch = ps_escape(&relaunch_exe.to_string_lossy()),
    );

    std::fs::write(&temp_ps1, script)?;

    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
            &temp_ps1.to_string_lossy(),
        ])
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()?;

    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn spawn_windows_self_update_swap(
    _current_pid: u32,
    staging_dir: &Path,
    app_dir: &Path,
    _relaunch_exe: &Path,
) -> Result<()> {
    atomic_swap_dir(staging_dir, app_dir)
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
    fn test_semver_comparison() {
        assert!(is_newer_version("0.1.2", "0.1.3"));
        assert!(is_newer_version("0.1.2", "v0.2.0"));
        assert!(is_newer_version("0.9.9", "1.0.0"));
        assert!(!is_newer_version("0.1.2", "0.1.2"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
    }

    #[test]
    fn test_sha256_verification() {
        let data = b"noctilun-payload";
        let mut hasher = Sha256::new();
        hasher.update(data);
        let hex = format!("{:x}", hasher.finalize());

        assert!(verify_sha256(data, &hex).is_ok());
        assert!(verify_sha256(b"tampered", &hex).is_err());
    }

    #[test]
    fn test_extract_zip_rejects_zip_slip_and_extracts_clean() {
        let base = std::env::temp_dir().join(format!("noc_upd_zip_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);

        let evil = build_zip(vec![("../../evil.exe", b"pwn")]);
        assert!(extract_zip_safely(&evil, &base.join("bad")).is_err());

        let good = build_zip(vec![
            ("noctilun.exe", b"MZ_FAKE_EXE"),
            ("assets/sample.txt", b"ok"),
        ]);
        let staging = base.join("staging");
        extract_zip_safely(&good, &staging).unwrap();
        assert!(staging.join("noctilun.exe").exists());
        assert!(staging.join("assets/sample.txt").exists());

        let target = base.join("app");
        atomic_swap_dir(&staging, &target).unwrap();
        assert!(target.join("noctilun.exe").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_verify_minisign_signature_rejects_invalid_and_tampered() {
        // Invalid signature format must be rejected
        assert!(verify_minisign_signature(b"hello", "invalid_sig", NOCTILUN_MINISIGN_PUBKEY).is_err());

        // Syntactically valid minisign structure with wrong signature bytes must fail verification
        let fake_sig = "untrusted comment: signature from minisign secret key\n\
            RWRAS+7q4QI58AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\n\
            trusted comment: timestamp:1\tfile:test.zip\n\
            AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA==";
        assert!(verify_minisign_signature(b"hello", fake_sig, NOCTILUN_MINISIGN_PUBKEY).is_err());
    }

    #[test]
    fn test_pick_windows_zip_asset_rejects_legacy_exe() {
        let mut platforms = HashMap::new();
        platforms.insert(
            "windows-x86_64".to_string(),
            PlatformAsset {
                url: "https://example.com/Noctilun_0.1.1_x64-setup.exe".to_string(),
                fallback_url: None,
                signature: String::new(),
                sha256: None,
            },
        );
        let legacy_manifest = UpdateManifest {
            version: "0.1.1".to_string(),
            notes: None,
            pub_date: None,
            platforms,
        };
        assert!(pick_windows_zip_asset(&legacy_manifest).is_none());

        let mut zip_platforms = HashMap::new();
        zip_platforms.insert(
            "windows-x86_64".to_string(),
            PlatformAsset {
                url: "https://example.com/noctilun-0.1.2-win-x64.zip?dl=1".to_string(),
                fallback_url: None,
                signature: String::new(),
                sha256: None,
            },
        );
        let zip_manifest = UpdateManifest {
            version: "0.1.2".to_string(),
            notes: None,
            pub_date: None,
            platforms: zip_platforms,
        };
        assert!(pick_windows_zip_asset(&zip_manifest).is_some());
    }
}
