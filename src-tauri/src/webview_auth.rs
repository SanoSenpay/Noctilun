use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use foxen_core::{AccountManager, AccountProfile, EventBus};
use foxen_secrets::SecretStore;
use funpay_client::FunPayClient;
use secrecy::SecretString;

static IS_LOGIN_ACTIVE: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub async fn open_funpay_login_window(
    app: AppHandle,
    account_mgr: tauri::State<'_, AccountManager>,
    secret_store: tauri::State<'_, Arc<dyn SecretStore>>,
    event_bus: tauri::State<'_, EventBus>,
) -> Result<(), String> {
    // Close any previous login windows first to ensure clean state
    for (label, window) in app.webview_windows() {
        if label.starts_with("funpay_login") {
            let _ = window.destroy();
        }
    }

    IS_LOGIN_ACTIVE.store(true, Ordering::SeqCst);

    let url_str = "https://funpay.com/account/login";
    let parsed_url: tauri::Url = url_str.parse().map_err(|e| format!("URL error: {:?}", e))?;

    let win_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let current_label = format!("funpay_login_{}", win_id);

    let auth_dir = std::env::temp_dir().join("noctilun_auth").join(format!("session_{}", win_id));
    let _ = std::fs::create_dir_all(&auth_dir);

    let win_builder = WebviewWindowBuilder::new(
        &app,
        &current_label,
        WebviewUrl::External(parsed_url),
    )
    .data_directory(auth_dir.clone())
    .transparent(false)
    .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36")
    .title("Noctilun — Вход в FunPay")
    .inner_size(680.0, 780.0)
    .min_inner_size(480.0, 600.0)
    .center()
    .resizable(true);

    let login_win = win_builder.build().map_err(|e| format!("Не удалось открыть окно авторизации: {}", e))?;
    let _ = login_win.set_focus();

    let app_handle_close = app.clone();
    let auth_dir_cleanup = auth_dir.clone();
    login_win.on_window_event(move |event| {
        if let tauri::WindowEvent::Destroyed = event {
            IS_LOGIN_ACTIVE.store(false, Ordering::SeqCst);
            let _ = app_handle_close.emit("auth://browser_login_closed", ());
            let dir = auth_dir_cleanup.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1500));
                let _ = std::fs::remove_dir_all(dir);
            });
        }
    });

    let account_mgr_clone = account_mgr.inner().clone();
    let secret_store_clone = secret_store.inner().clone();
    let event_bus_clone = event_bus.inner().clone();
    let app_clone = app.clone();
    let window_clone = login_win.clone();
    let win_label_clone = current_label.clone();

    // Spawn cookie polling task
    tauri::async_runtime::spawn(async move {
        let mut attempts = 0;
        let max_attempts = 600; // 5 minutes max (at 500ms intervals)

        while IS_LOGIN_ACTIVE.load(Ordering::SeqCst) && attempts < max_attempts {
            tokio::time::sleep(Duration::from_millis(500)).await;
            attempts += 1;

            if app_clone.get_webview_window(&win_label_clone).is_none() {
                IS_LOGIN_ACTIVE.store(false, Ordering::SeqCst);
                break;
            }

            #[cfg(target_os = "windows")]
            {
                let (tx, rx) = tokio::sync::oneshot::channel::<Option<String>>();
                let _ = window_clone.with_webview(move |w| {
                    use webview2_com::GetCookiesCompletedHandler;
                    use webview2_com::Microsoft::Web::WebView2::Win32::*;
                    use windows::core::Interface;
                    use windows::core::PWSTR;

                    unsafe {
                        let controller = w.controller();
                        if let Ok(core) = controller.CoreWebView2() {
                            if let Ok(core2) = core.cast::<ICoreWebView2_2>() {
                                if let Ok(manager) = core2.CookieManager() {
                                    let tx_cell = std::cell::RefCell::new(Some(tx));
                                    let handler = GetCookiesCompletedHandler::create(Box::new(move |_res, list: Option<ICoreWebView2CookieList>| {
                                        let mut found_key: Option<String> = None;
                                        if let Some(list) = list {
                                            let mut count = 0u32;
                                            if list.Count(&mut count).is_ok() {
                                                for i in 0..count {
                                                    if let Ok(cookie) = list.GetValueAtIndex(i) {
                                                        let mut name = PWSTR::null();
                                                        let mut val = PWSTR::null();
                                                        let _ = cookie.Name(&mut name);
                                                        let _ = cookie.Value(&mut val);
                                                        let name_str = name.to_string().unwrap_or_default();
                                                        let val_str = val.to_string().unwrap_or_default();
                                                        if name_str == "golden_key" && !val_str.trim().is_empty() {
                                                            found_key = Some(val_str.trim().to_string());
                                                            break;
                                                        }
                                                    }
                                                }
                                            }
                                        }

                                        if let Some(sender) = tx_cell.borrow_mut().take() {
                                            let _ = sender.send(found_key);
                                        }
                                        Ok(())
                                    }));

                                    let _ = manager.GetCookies(
                                        windows::core::w!("https://funpay.com"),
                                        &handler,
                                    );
                                    return;
                                }
                            }
                        }
                    }
                });

                if let Ok(Some(golden_key)) = rx.await {
                    if golden_key.len() == 32 {
                        tracing::info!("Успешно перехвачен golden_key через окно браузера");

                        // Authenticate account via funpay-client
                        let client = FunPayClient::new();
                        if let Ok(parsed) = client.authenticate(&golden_key).await {
                            let profile = AccountProfile {
                                id: parsed.id,
                                username: parsed.username,
                                avatar_url: parsed.avatar_url,
                                balance_rub: parsed.balance_rub,
                                currency: parsed.currency,
                                active_orders_count: parsed.active_orders_count,
                                unread_chats_count: parsed.unread_chats_count,
                                is_online: parsed.is_online,
                            };

                            let secret_key = format!("account_{}", profile.id);
                            let _ = secret_store_clone
                                .set_secret(&secret_key, SecretString::new(golden_key.into()))
                                .await;

                            let _ = account_mgr_clone.add_or_update_account(profile.clone());
                            let _ = account_mgr_clone.set_active_account(&profile.id);

                            event_bus_clone.emit(
                                "account://updated",
                                serde_json::to_value(&profile).unwrap_or_default(),
                            );
                            let _ = app_clone.emit("account://updated", &profile);
                            let _ = app_clone.emit("account://active_changed", &profile.id);
                            let _ = app_clone.emit("auth://browser_login_success", &profile);

                            IS_LOGIN_ACTIVE.store(false, Ordering::SeqCst);
                            let _ = window_clone.destroy();
                            if let Some(main_win) = app_clone.get_webview_window("main") {
                                let _ = main_win.set_focus();
                            }
                            break;
                        }
                    }
                }
            }
        }

        IS_LOGIN_ACTIVE.store(false, Ordering::SeqCst);
    });

    Ok(())
}

#[tauri::command]
pub fn close_funpay_login_window(app: AppHandle) -> Result<(), String> {
    IS_LOGIN_ACTIVE.store(false, Ordering::SeqCst);
    for (label, window) in app.webview_windows() {
        if label.starts_with("funpay_login") {
            let _ = window.destroy();
        }
    }
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.set_focus();
    }
    Ok(())
}
