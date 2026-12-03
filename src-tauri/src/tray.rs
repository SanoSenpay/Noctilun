use foxen_core::{LanguageSetting, NativeI18n, UiMode};
use tauri::{
    menu::MenuBuilder,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle,
};

pub fn setup_tray(app: &AppHandle, lang: LanguageSetting, mode: UiMode) -> anyhow::Result<()> {
    let mode_str = match mode {
        UiMode::Active => NativeI18n::tray_mode_active(lang),
        UiMode::Lite => NativeI18n::tray_mode_lite(lang),
        UiMode::Hidden => NativeI18n::tray_mode_hidden(lang),
    };

    let menu = MenuBuilder::new(app)
        .text("status", mode_str)
        .separator()
        .text("open", NativeI18n::tray_open(lang))
        .separator()
        .text("exit", NativeI18n::tray_exit(lang))
        .build()?;

    let icon = if let Some(i) = app.default_window_icon() {
        tracing::info!("Loaded tray icon from default_window_icon");
        i.clone()
    } else if let Ok(i) = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png")) {
        tracing::info!("Loaded tray icon from 32x32.png");
        i
    } else {
        tauri::image::Image::from_bytes(include_bytes!("../icons/icon.ico"))?
    };

    let _tray = TrayIconBuilder::with_id("main-tray")
        .tooltip("Noctilun")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => {
                let _ = crate::window_manager::create_main_window(app);
            }
            "exit" => {
                tracing::info!("Tray exit clicked, exiting application");
                std::process::exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                let _ = crate::window_manager::create_main_window(app);
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_tray_icon_loading() {
        let bytes_png = include_bytes!("../icons/32x32.png");
        let img_png = tauri::image::Image::from_bytes(bytes_png).expect("png failed");
        assert_eq!(img_png.width(), 32);
        assert_eq!(img_png.height(), 32);

        let bytes_ico = include_bytes!("../icons/icon.ico");
        let img_ico = tauri::image::Image::from_bytes(bytes_ico).expect("ico failed");
        assert!(img_ico.width() > 0);
    }
}
