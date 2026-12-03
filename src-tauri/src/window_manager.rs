use std::net::SocketAddr;
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

#[cfg(target_os = "windows")]
pub fn apply_webview_dev_mode(window: &WebviewWindow, dev_mode: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows::core::Interface;

    let _ = window.with_webview(move |webview| unsafe {
        let controller = webview.controller();
        if let Ok(core) = controller.CoreWebView2() {
            if let Ok(settings) = core.Settings() {
                let _ = settings.SetAreDefaultContextMenusEnabled(dev_mode);
                let _ = settings.SetAreDevToolsEnabled(dev_mode);
                if let Ok(settings3) = settings.cast::<ICoreWebView2Settings3>() {
                    let _ = settings3.SetAreBrowserAcceleratorKeysEnabled(dev_mode);
                }
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn apply_webview_dev_mode(_window: &WebviewWindow, _dev_mode: bool) {}

pub fn create_main_window(app: &AppHandle) -> anyhow::Result<WebviewWindow> {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(window);
    }

    // Recreate window when opening from tray after being destroyed in Hidden mode
    let is_dev_server_alive = {
        let addr: SocketAddr = "127.0.0.1:5173".parse().unwrap();
        std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_ok()
    };

    let url = if is_dev_server_alive {
        tracing::info!("Connecting to local Vite dev server at http://localhost:5173");
        WebviewUrl::External("http://localhost:5173".parse()?)
    } else {
        tracing::info!("Loading embedded UI from frontendDist");
        WebviewUrl::App("index.html".into())
    };

    let builder = WebviewWindowBuilder::new(app, "main", url)
        .title("Noctilun")
        .inner_size(1080.0, 720.0)
        .min_inner_size(800.0, 550.0)
        .resizable(true)
        .decorations(false)
        .transparent(true);

    let window = builder.build()?;

    #[cfg(target_os = "windows")]
    {
        if let Some(storage) = app.try_state::<foxen_core::Storage>() {
            if let Ok(settings) = storage.get_settings() {
                apply_webview_dev_mode(&window, settings.developer_mode);
                if settings.theme == foxen_core::ThemeSetting::Glass {
                    crate::vibrancy::windows::apply_acrylic_blur(&window);
                } else {
                    let is_dark = settings.theme == foxen_core::ThemeSetting::Dark;
                    crate::vibrancy::windows::clear_effects(&window, is_dark);
                }
            } else {
                apply_webview_dev_mode(&window, false);
                crate::vibrancy::windows::clear_effects(&window, false);
            }
        }
    }

    let _ = window.show();
    let _ = window.set_focus();

    if let Some(adapter) = app.try_state::<crate::mode_adapter::ModeAdapter>() {
        adapter.handle_signal(app, foxen_core::WindowSignal::WindowCreated);
    }

    Ok(window)
}
