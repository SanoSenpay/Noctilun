#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallerDefaults {
    default_dir: String,
    latest_version: Option<String>,
    release_notes: Option<String>,
    existing_installed: bool,
    manifest_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallProgressPayload {
    stage: String,
    message: String,
    percent: u8,
    downloaded_bytes: u64,
    total_bytes: u64,
    speed_bps: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallFinishedPayload {
    exe_path: String,
    version: String,
    install_dir: String,
}

fn emit_stage(app: &AppHandle, stage: &str, message: &str, percent: u8) {
    let _ = app.emit(
        "installer://progress",
        InstallProgressPayload {
            stage: stage.to_string(),
            message: message.to_string(),
            percent,
            downloaded_bytes: 0,
            total_bytes: 0,
            speed_bps: 0,
        },
    );
}

#[tauri::command]
async fn get_installer_defaults() -> InstallerDefaults {
    let default_dir = noctilun_updater::default_install_dir();
    let existing_installed = default_dir.join("app").join("noctilun.exe").exists();

    match noctilun_updater::fetch_latest_manifest(noctilun_updater::DEFAULT_ENDPOINTS).await {
        Ok(m) => InstallerDefaults {
            default_dir: default_dir.to_string_lossy().to_string(),
            latest_version: Some(m.version),
            release_notes: m.notes,
            existing_installed,
            manifest_error: None,
        },
        Err(e) => InstallerDefaults {
            default_dir: default_dir.to_string_lossy().to_string(),
            latest_version: None,
            release_notes: None,
            existing_installed,
            manifest_error: Some(e.to_string()),
        },
    }
}

#[tauri::command]
async fn start_install(
    app: AppHandle,
    install_dir: String,
    create_desktop_shortcut: bool,
    enable_autostart: bool,
) -> Result<InstallFinishedPayload, String> {
    let target_root = PathBuf::from(install_dir.trim());
    if target_root.as_os_str().is_empty() {
        return Err("Укажите корректный путь установки".to_string());
    }

    emit_stage(&app, "manifest", "Получение информации о последнем релизе...", 5);
    let manifest = noctilun_updater::fetch_latest_manifest(noctilun_updater::DEFAULT_ENDPOINTS)
        .await
        .map_err(|e| format!("Не удалось загрузить манифест релиза: {}", e))?;

    let asset = noctilun_updater::pick_windows_zip_asset(&manifest)
        .ok_or_else(|| "В манифесте релиза не найден пакет windows-x86_64-zip".to_string())?;

    let app_for_dl = app.clone();
    let ver_label = manifest.version.clone();
    let bytes = noctilun_updater::download_with_progress(
        &asset.url,
        asset.fallback_url.as_deref(),
        move |p| {
            let scaled = 10 + ((p.percent as u16 * 65) / 100) as u8;
            let _ = app_for_dl.emit(
                "installer://progress",
                InstallProgressPayload {
                    stage: "downloading".to_string(),
                    message: format!("Загрузка Noctilun v{}...", ver_label),
                    percent: scaled.min(75),
                    downloaded_bytes: p.downloaded_bytes,
                    total_bytes: p.total_bytes,
                    speed_bps: p.speed_bps,
                },
            );
        },
    )
    .await
    .map_err(|e| format!("Ошибка загрузки архива: {}", e))?;

    emit_stage(&app, "verify", "Проверка цифровой подписи Ed25519...", 80);
    noctilun_updater::verify_minisign_signature(
        &bytes,
        &asset.signature,
        noctilun_updater::NOCTILUN_MINISIGN_PUBKEY,
    )
    .map_err(|e| format!("Проверка подписи не пройдена: {}", e))?;

    if let Some(ref expected_sha) = asset.sha256 {
        noctilun_updater::verify_sha256(&bytes, expected_sha)
            .map_err(|e| format!("Ошибка контрольной суммы SHA-256: {}", e))?;
    }

    emit_stage(&app, "extract", "Распаковка файлов приложения...", 88);
    let app_dir = target_root.join("app");
    let staging_dir = target_root.join(format!("app_staging_{}", std::process::id()));

    let bytes_for_extract = bytes;
    let staging_clone = staging_dir.clone();
    tokio::task::spawn_blocking(move || noctilun_updater::extract_zip_safely(&bytes_for_extract, &staging_clone))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Ошибка распаковки: {}", e))?;

    let exe_path = app_dir.join("noctilun.exe");
    if !staging_dir.join("noctilun.exe").exists() {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err("В загруженном архиве отсутствует noctilun.exe".to_string());
    }

    noctilun_updater::atomic_swap_dir(&staging_dir, &app_dir)
        .map_err(|e| format!("Не удалось установить файлы в {:?}: {}", app_dir, e))?;

    emit_stage(&app, "shortcuts", "Настройка ярлыков и интеграции с Windows...", 95);

    // Copy static bootstrapper executable as local uninstaller
    let uninstaller_exe = target_root.join("NoctilunUninstall.exe");
    if let Ok(self_exe) = std::env::current_exe() {
        if self_exe != uninstaller_exe {
            let _ = std::fs::copy(&self_exe, &uninstaller_exe);
        }
    }

    #[cfg(target_os = "windows")]
    {
        let start_menu = noctilun_updater::start_menu_dir();
        let _ = noctilun_updater::create_windows_shortcut(
            &exe_path,
            &start_menu.join("Noctilun.lnk"),
            &app_dir,
            "Noctilun Desktop Assistant",
        );
        if create_desktop_shortcut {
            let desktop = noctilun_updater::desktop_dir();
            let _ = noctilun_updater::create_windows_shortcut(
                &exe_path,
                &desktop.join("Noctilun.lnk"),
                &app_dir,
                "Noctilun Desktop Assistant",
            );
        }
        let _ = noctilun_updater::register_windows_uninstaller(
            &target_root,
            &manifest.version,
            &uninstaller_exe,
        );
        let _ = noctilun_updater::set_windows_autostart(&exe_path, enable_autostart);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (create_desktop_shortcut, enable_autostart);

    emit_stage(&app, "done", "Установка успешно завершена!", 100);

    Ok(InstallFinishedPayload {
        exe_path: exe_path.to_string_lossy().to_string(),
        version: manifest.version,
        install_dir: target_root.to_string_lossy().to_string(),
    })
}

#[tauri::command]
fn launch_noctilun(app: AppHandle, exe_path: String) -> Result<(), String> {
    let p = PathBuf::from(&exe_path);
    let working_dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    std::process::Command::new(&p)
        .current_dir(working_dir)
        .spawn()
        .map_err(|e| format!("Не удалось запустить Noctilun: {}", e))?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn close_installer(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn pick_install_dir(current_dir: String) -> Option<String> {
    let mut dialog = rfd::FileDialog::new().set_title("Выберите папку установки Noctilun");
    let trimmed = current_dir.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.exists() {
            dialog = dialog.set_directory(p);
        } else if let Some(parent) = p.parent().filter(|d| d.exists()) {
            dialog = dialog.set_directory(parent);
        }
    }
    dialog.pick_folder().map(|p| p.to_string_lossy().to_string())
}

#[cfg(target_os = "windows")]
mod dwm {
    use tauri::WebviewWindow;

    type HWND = *mut std::ffi::c_void;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;

    const DWMWCP_ROUND: u32 = 2;
    const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dwAttribute: u32,
            pvAttribute: *const std::ffi::c_void,
            cbAttribute: u32,
        ) -> i32;
    }

    pub fn configure_window(window: &WebviewWindow, dark: bool) {
        if let Ok(hwnd) = window.hwnd() {
            let hwnd_ptr = hwnd.0 as HWND;
            unsafe {
                let corner = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd_ptr,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &corner as *const _ as _,
                    4,
                );
                let border_none = DWMWA_COLOR_NONE;
                let _ = DwmSetWindowAttribute(
                    hwnd_ptr,
                    DWMWA_BORDER_COLOR,
                    &border_none as *const _ as _,
                    4,
                );
                let dark_val: u32 = if dark { 1 } else { 0 };
                let _ = DwmSetWindowAttribute(
                    hwnd_ptr,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    &dark_val as *const _ as _,
                    4,
                );
            }
        }
    }
}

#[tauri::command]
fn set_window_theme(app: AppHandle, dark: bool) {
    #[cfg(target_os = "windows")]
    if let Some(window) = app.get_webview_window("main") {
        dwm::configure_window(&window, dark);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (app, dark);
}

#[tauri::command]
fn minimize_installer(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.minimize();
    }
}

fn perform_uninstall() {
    let root = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(noctilun_updater::default_install_dir);

    let app_dir = root.join("app");
    if app_dir.exists() {
        let _ = std::fs::remove_dir_all(&app_dir);
    }
    let _ = noctilun_updater::remove_windows_uninstaller_and_shortcuts();
}

fn main() {
    if std::env::args().any(|a| a == "--uninstall") {
        perform_uninstall();
        return;
    }

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_installer_defaults,
            start_install,
            launch_noctilun,
            pick_install_dir,
            set_window_theme,
            close_installer,
            minimize_installer,
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                #[cfg(target_os = "windows")]
                {
                    dwm::configure_window(&window, false);
                }
                let _ = window.show();
                let _ = window.set_focus();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Noctilun installer");
}
