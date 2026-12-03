#[cfg(target_os = "windows")]
pub mod windows {
    use tauri::WebviewWindow;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct MARGINS {
        cxLeftWidth: i32,
        cxRightWidth: i32,
        cyTopHeight: i32,
        cyBottomHeight: i32,
    }

    type HWND = *mut std::ffi::c_void;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;

    const DWMSBT_NONE: u32 = 1;
    const DWMSBT_MAINWINDOW: u32 = 2;      // Mica (samples desktop wallpaper)
    const DWMSBT_TRANSIENTWINDOW: u32 = 3; // Acrylic (live blur of windows + desktop behind)

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmExtendFrameIntoClientArea(hwnd: HWND, pMarInset: *const MARGINS) -> i32;
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dwAttribute: u32,
            pvAttribute: *const std::ffi::c_void,
            cbAttribute: u32,
        ) -> i32;
    }

    pub fn apply_acrylic_blur(window: &WebviewWindow) {
        if let Ok(hwnd) = window.hwnd() {
            let hwnd_ptr = hwnd.0 as HWND;
            unsafe {
                let margins = MARGINS {
                    cxLeftWidth: 0,
                    cxRightWidth: 0,
                    cyTopHeight: 0,
                    cyBottomHeight: 1,
                };
                let _ = DwmExtendFrameIntoClientArea(hwnd_ptr, &margins);

                let dark: u32 = 1;
                let _ = DwmSetWindowAttribute(
                    hwnd_ptr,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    &dark as *const _ as _,
                    4,
                );

                let backdrop = DWMSBT_TRANSIENTWINDOW;
                let _ = DwmSetWindowAttribute(
                    hwnd_ptr,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &backdrop as *const _ as _,
                    4,
                );
            }
        }
        let _ = window_vibrancy::apply_acrylic(window, Some((0, 0, 0, 12)));
    }

    pub fn apply_mica_blur(window: &WebviewWindow) {
        if let Ok(hwnd) = window.hwnd() {
            let hwnd_ptr = hwnd.0 as HWND;
            unsafe {
                let margins = MARGINS {
                    cxLeftWidth: 0,
                    cxRightWidth: 0,
                    cyTopHeight: 0,
                    cyBottomHeight: 1,
                };
                let _ = DwmExtendFrameIntoClientArea(hwnd_ptr, &margins);

                let dark: u32 = 1;
                let _ = DwmSetWindowAttribute(
                    hwnd_ptr,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    &dark as *const _ as _,
                    4,
                );

                let backdrop = DWMSBT_MAINWINDOW;
                let _ = DwmSetWindowAttribute(
                    hwnd_ptr,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &backdrop as *const _ as _,
                    4,
                );
            }
        }
        let _ = window_vibrancy::apply_mica(window, Some(true));
    }

    pub fn clear_effects(window: &WebviewWindow, is_dark: bool) {
        if let Ok(hwnd) = window.hwnd() {
            let hwnd_ptr = hwnd.0 as HWND;
            unsafe {
                let margins = MARGINS {
                    cxLeftWidth: 0,
                    cxRightWidth: 0,
                    cyTopHeight: 0,
                    cyBottomHeight: 0,
                };
                let _ = DwmExtendFrameIntoClientArea(hwnd_ptr, &margins);

                let dark_val: u32 = if is_dark { 1 } else { 0 };
                let _ = DwmSetWindowAttribute(
                    hwnd_ptr,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    &dark_val as *const _ as _,
                    4,
                );

                let backdrop = DWMSBT_NONE;
                let _ = DwmSetWindowAttribute(
                    hwnd_ptr,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &backdrop as *const _ as _,
                    4,
                );
            }
        }
        let _ = window_vibrancy::clear_acrylic(window);
        let _ = window_vibrancy::clear_mica(window);
    }
}
