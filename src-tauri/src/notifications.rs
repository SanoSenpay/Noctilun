#[cfg(target_os = "windows")]
use std::os::windows::ffi::OsStrExt;
#[cfg(target_os = "windows")]
use std::path::PathBuf;
#[cfg(target_os = "windows")]
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(target_os = "windows")]
const HKEY_CURRENT_USER: isize = -2147483647; // 0x80000001
#[cfg(target_os = "windows")]
const REG_SZ: u32 = 1;
#[cfg(target_os = "windows")]
const REG_DWORD: u32 = 4;

#[cfg(target_os = "windows")]
const SND_ASYNC: u32 = 0x0001;
#[cfg(target_os = "windows")]
const SND_NODEFAULT: u32 = 0x0002;
#[cfg(target_os = "windows")]
const SND_MEMORY: u32 = 0x0004;

/// Embedded notification sound converted from "A delicate organic electronic connection sound. Tw.opus"
#[cfg(target_os = "windows")]
static NOTIFICATION_WAV: &[u8] = include_bytes!("../assets/notification.wav");

#[cfg(target_os = "windows")]
static LAST_SOUND_AT_MS: AtomicU64 = AtomicU64::new(0);

#[cfg(target_os = "windows")]
#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundA(pszSound: *const u8, hmod: isize, fdwSound: u32) -> i32;
}

#[cfg(target_os = "windows")]
pub fn play_notification_sound() {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let prev = LAST_SOUND_AT_MS.load(Ordering::Relaxed);
    if now_ms.saturating_sub(prev) < 400 {
        return;
    }
    LAST_SOUND_AT_MS.store(now_ms, Ordering::Relaxed);

    // SAFETY: NOTIFICATION_WAV is a `'static` slice in `.rdata`, so the buffer remains valid
    // throughout asynchronous Win32 playback.
    unsafe {
        let _ = PlaySoundA(
            NOTIFICATION_WAV.as_ptr(),
            0,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
}

#[cfg(target_os = "windows")]
#[link(name = "shell32")]
unsafe extern "system" {
    fn SetCurrentProcessExplicitAppUserModelID(AppID: *const u16) -> i32;
}

#[cfg(target_os = "windows")]
#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegCreateKeyW(hKey: isize, lpSubKey: *const u16, phkResult: *mut isize) -> i32;
    fn RegSetValueExW(
        hKey: isize,
        lpValueName: *const u16,
        Reserved: u32,
        dwType: u32,
        lpData: *const u8,
        cbData: u32,
    ) -> i32;
    fn RegCloseKey(hKey: isize) -> i32;
}

#[cfg(target_os = "windows")]
fn to_wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(target_os = "windows")]
pub fn ensure_app_assets() -> (PathBuf, PathBuf) {
    let base_dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let app_dir = base_dir.join("Noctilun");
    let _ = std::fs::create_dir_all(&app_dir);

    let png_path = app_dir.join("noctilun_logo.png");
    if !png_path.exists() {
        let png_bytes = include_bytes!("../icons/128x128@2x.png");
        let _ = std::fs::write(&png_path, png_bytes);
    }

    let ico_path = app_dir.join("noctilun.ico");
    if !ico_path.exists() {
        let ico_bytes = include_bytes!("../icons/icon.ico");
        let _ = std::fs::write(&ico_path, ico_bytes);
    }

    (png_path, ico_path)
}

pub fn register_app_user_model_id() {
    #[cfg(target_os = "windows")]
    {
        unsafe {
            // Set process explicit AppUserModelID
            let app_id_wide = to_wide("com.noctilun.desktop");
            let _ = SetCurrentProcessExplicitAppUserModelID(app_id_wide.as_ptr());

            let (png_path, ico_path) = ensure_app_assets();
            let icon_str = png_path.to_string_lossy().to_string();

            // 1. HKCU\Software\Classes\AppUserModelId\com.noctilun.desktop
            let subkey = to_wide("Software\\Classes\\AppUserModelId\\com.noctilun.desktop");
            let mut hkey: isize = 0;
            if RegCreateKeyW(HKEY_CURRENT_USER, subkey.as_ptr(), &mut hkey) == 0 {
                let disp_val = to_wide("Noctilun");
                let _ = RegSetValueExW(
                    hkey,
                    to_wide("DisplayName").as_ptr(),
                    0,
                    REG_SZ,
                    disp_val.as_ptr() as *const u8,
                    (disp_val.len() * 2) as u32,
                );

                let icon_val = to_wide(&icon_str);
                let _ = RegSetValueExW(
                    hkey,
                    to_wide("IconUri").as_ptr(),
                    0,
                    REG_SZ,
                    icon_val.as_ptr() as *const u8,
                    (icon_val.len() * 2) as u32,
                );

                let ico_str = ico_path.to_string_lossy().to_string();
                let ico_val = to_wide(&ico_str);
                let _ = RegSetValueExW(
                    hkey,
                    to_wide("Icon").as_ptr(),
                    0,
                    REG_SZ,
                    ico_val.as_ptr() as *const u8,
                    (ico_val.len() * 2) as u32,
                );

                let bg_val = to_wide("0");
                let _ = RegSetValueExW(
                    hkey,
                    to_wide("IconBackgroundColor").as_ptr(),
                    0,
                    REG_SZ,
                    bg_val.as_ptr() as *const u8,
                    (bg_val.len() * 2) as u32,
                );

                let _ = RegCloseKey(hkey);
            }

            // 2. HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\com.noctilun.desktop
            let settings_subkey = to_wide(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\com.noctilun.desktop",
            );
            let mut hkey_settings: isize = 0;
            if RegCreateKeyW(HKEY_CURRENT_USER, settings_subkey.as_ptr(), &mut hkey_settings) == 0 {
                let enabled: u32 = 1;
                let _ = RegSetValueExW(
                    hkey_settings,
                    to_wide("Enabled").as_ptr(),
                    0,
                    REG_DWORD,
                    &enabled as *const _ as *const u8,
                    4,
                );
                let show_in_action_center: u32 = 1;
                let _ = RegSetValueExW(
                    hkey_settings,
                    to_wide("ShowInActionCenter").as_ptr(),
                    0,
                    REG_DWORD,
                    &show_in_action_center as *const _ as *const u8,
                    4,
                );
                let _ = RegCloseKey(hkey_settings);
            }
        }
    }
}

pub fn clean_notification_text(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains(", лот, ") && (trimmed.contains("funpay.com/orders/") || trimmed.contains("orders/")) {
        let parts: Vec<&str> = trimmed.split(',').map(|s| s.trim()).collect();
        if parts.len() >= 3 {
            let order_id = parts[2];
            let comment = if parts.len() >= 6 && !parts[5].is_empty() {
                format!(": {}", parts[5])
            } else {
                String::new()
            };
            return format!("Заказ #{}{}", order_id, comment);
        }
        return "Новый заказ на FunPay".to_string();
    }
    trimmed.to_string()
}

pub fn send_desktop_notification<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    title: &str,
    body: &str,
) {
    #[cfg(target_os = "windows")]
    {
        register_app_user_model_id();
        play_notification_sound();

        // Plain Windows Toast muted via `.sound(None)` so only the custom notification sound plays
        let res = tauri_winrt_notification::Toast::new("com.noctilun.desktop")
            .title(title)
            .text1(body)
            .sound(None)
            .show();

        if res.is_ok() {
            return;
        } else if let Err(e) = &res {
            tracing::warn!("Failed to show toast: {:?}, trying fallback", e);
        }
    }

    // Fallback to tauri_plugin_notification
    use tauri_plugin_notification::NotificationExt;
    let _ = app
        .notification()
        .builder()
        .title(title)
        .body(body)
        .show();
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "windows")]
    #[test]
    fn test_embedded_notification_wav_header() {
        assert!(super::NOTIFICATION_WAV.len() > 44);
        assert_eq!(&super::NOTIFICATION_WAV[0..4], b"RIFF");
        assert_eq!(&super::NOTIFICATION_WAV[8..12], b"WAVE");
    }
}
