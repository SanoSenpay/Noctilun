pub mod webview_auth;
pub mod ai_agent;
mod auth_server;
pub mod commands;
pub mod host_impl;
pub mod mcp_bridge;
pub mod mode_adapter;
pub mod notifications;
pub mod tray;
pub mod vibrancy;
pub mod window_manager;

use commands::*;
use foxen_core::{
    AccountManager, EventBus, LanguageSetting, ModeConfig, Storage, UiMode, WindowSignal,
};
use foxen_plugin_host::PluginManager;
use foxen_secrets::{KeyringStore, SecretStore};
use funpay_client::FunPayClient;
use host_impl::TauriHostApi;
use mode_adapter::ModeAdapter;
use secrecy::ExposeSecret;
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager, WindowEvent};

struct DualLogWriter(Option<Arc<std::sync::Mutex<std::fs::File>>>);

impl std::io::Write for DualLogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write(buf);
        if let Some(ref f) = self.0 {
            if let Ok(mut guard) = f.lock() {
                let _ = guard.write_all(buf);
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let _ = std::io::stderr().flush();
        if let Some(ref f) = self.0 {
            if let Ok(mut guard) = f.lock() {
                let _ = guard.flush();
            }
        }
        Ok(())
    }
}

pub fn run() {
    let app_data_dir = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .map(|base| {
            let dir = base.join("Noctilun");
            let _ = std::fs::create_dir_all(&dir);
            dir
        });

    let log_file: Option<Arc<std::sync::Mutex<std::fs::File>>> = app_data_dir
        .as_ref()
        .and_then(|dir| {
            let path = dir.join("noctilun.log");
            if let Ok(meta) = std::fs::metadata(&path) {
                if meta.len() > 1024 * 1024 {
                    let _ = std::fs::remove_file(&path);
                }
            }
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .ok()
        })
        .map(|f| Arc::new(std::sync::Mutex::new(f)));

    let _ = tracing_subscriber::fmt()
        .with_env_filter("noctilun=debug,funpay_client=debug,info")
        .with_ansi(false)
        .with_writer(move || DualLogWriter(log_file.clone()))
        .try_init();

    let event_bus = EventBus::new(1000);
    let db_path = app_data_dir
        .as_ref()
        .map(|dir| dir.join("noctilun_data.db"))
        .unwrap_or_else(|| std::path::PathBuf::from("noctilun_data.db"));
    let storage = Storage::open(&db_path)
        .unwrap_or_else(|_| Storage::open_in_memory().expect("Failed to initialize storage"));
    let account_mgr =
        AccountManager::new(storage.clone()).expect("Failed to initialize AccountManager");
    let secret_store: Arc<dyn SecretStore> = Arc::new(KeyringStore::new());
    let mode_adapter = ModeAdapter::new(UiMode::Active, ModeConfig::default());

    let mode_adapter_clone = mode_adapter.clone();
    let shared_funpay_client = Arc::new(FunPayClient::new());


    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = window_manager::create_main_window(app);
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(event_bus)
        .manage(storage.clone())
        .manage(account_mgr.clone())
        .manage(secret_store.clone())
        .manage(mode_adapter.clone())
        // Single long-lived HTTP client shared by every command and the
        // background poller, so connection/TLS setup is paid once.
        .manage(shared_funpay_client.clone())
        .register_uri_scheme_protocol("noc-plugin", |ctx, req| {
            let uri = req.uri();
            let host = uri.host().unwrap_or("");
            let path = uri.path().trim_start_matches('/');

            let (plugin_id, rel_path) = if host == "noc-plugin.localhost" || host == "localhost" {
                match path.split_once('/') {
                    Some((pid, rest)) => (pid, rest),
                    None => (path, "index.html"),
                }
            } else {
                (host, if path.is_empty() { "index.html" } else { path })
            };

            let app = ctx.app_handle();
            let result = app
                .try_state::<PluginManager>()
                .ok_or_else(|| "PluginManager unavailable".to_string())
                .and_then(|pm| {
                    pm.resolve_plugin_asset(plugin_id, rel_path)
                        .map_err(|e| e.to_string())
                });

            match result {
                Ok((bytes, mime, csp)) => tauri::http::Response::builder()
                    .status(200)
                    .header("Content-Type", mime)
                    .header("Content-Security-Policy", csp)
                    .header("X-Content-Type-Options", "nosniff")
                    .header("Access-Control-Allow-Origin", "*")
                    .body(bytes)
                    .unwrap_or_else(|_| {
                        tauri::http::Response::builder()
                            .status(500)
                            .body(b"Response build error".to_vec())
                            .unwrap()
                    }),
                Err(err) => tauri::http::Response::builder()
                    .status(404)
                    .header("Content-Type", "text/plain; charset=utf-8")
                    .body(err.into_bytes())
                    .unwrap(),
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_ui_mode,
            set_ui_mode,
            get_snapshot,
            subscribe_events_channel,
            get_accounts_state,
            login_account,
            start_browser_login,
            cancel_browser_login,
            webview_auth::open_funpay_login_window,
            webview_auth::close_funpay_login_window,
            set_active_account,
            remove_account,
            get_chats,
            get_chat_history,
            get_older_chat_messages,
            set_active_chat_context,
            send_chat_message,
            list_plugins,
            toggle_plugin,
            get_plugin_ui,
            dispatch_plugin_ui_event,
            dispatch_plugin_custom_message,
            close_plugin_overlay,
            get_plugin_logs,
            reload_plugin,
            get_plugin_custom_page_url,
            get_plugin_settings,
            save_plugin_settings,
            inspect_plugin_package,
            install_plugin_package,
            uninstall_plugin,
            get_sales_stats,
            get_orders,
            sync_orders_from_funpay,
            refresh_active_account,
            send_review_reply,
            get_user_reviews,
            get_user_lots,
            get_funpay_user_profile,
            get_lot_edit_form,
            save_lot_form,
            delete_lot,
            foxen_fetch_user_profile,
            foxen_save_nickname_effect,
            foxen_save_profile_banner,
            open_external_url,
            get_app_settings,
            save_app_settings,
            set_theme,
            get_system_info,
            ai_test_connection,
            ai_fetch_models,
            ai_query_agent,
            save_ai_provider_key,
            has_ai_provider_key,
            delete_ai_provider_key,
            mcp_list_servers,
            mcp_upsert_external_server,
            mcp_remove_external_server,
            mcp_toggle_server,
            mcp_toggle_tool,
            mcp_set_write_confirmation,
            mcp_get_write_confirmation,
            mcp_get_audit_log,
            mcp_call_tool,
            mcp_refresh_external,
            mcp_get_client_config_snippet,
        ])
        .setup({
            let shared_funpay_client_for_poll = shared_funpay_client.clone();
            move |app| {
            let handle = app.handle().clone();

            // Initialize Plugin Host with HostApi implementation
            let host_api: Arc<dyn foxen_plugin_host::HostApi> = Arc::new(TauriHostApi {
                app: handle.clone(),
                storage: storage.clone(),
                secret_store: secret_store.clone(),
                account_mgr: account_mgr.clone(),
                funpay_client: shared_funpay_client_for_poll.clone(),
            });

            let plugin_mgr = PluginManager::new(host_api, "plugins");
            let _ = plugin_mgr.discover_and_load_all();
            app.manage(plugin_mgr.clone());

            // Initialize Unified MCP Hub (Built-in FunPay/QuickJS/Core + External stdio/HTTP)
            let mcp_bridge_impl: Arc<dyn foxen_mcp::McpHostBridge> =
                Arc::new(mcp_bridge::TauriMcpBridge {
                    storage: storage.clone(),
                    account_mgr: account_mgr.clone(),
                    secret_store: secret_store.clone(),
                    funpay_client: shared_funpay_client_for_poll.clone(),
                    plugin_mgr: plugin_mgr.clone(),
                });
            let mcp_hub = foxen_mcp::NoctilunMcpHub::new(mcp_bridge_impl);
            mcp_bridge::load_mcp_settings_into_hub(&storage, &mcp_hub);
            app.manage(mcp_hub.clone());
            let mcp_hub_refresh = mcp_hub.clone();
            tokio::spawn(async move {
                mcp_hub_refresh.refresh_all_external().await;
            });

            // Forward core events to plugins
            let event_bus_state = app.state::<EventBus>();
            let mut bus_rx = event_bus_state.subscribe();
            let pm_for_events = plugin_mgr.clone();
            tokio::spawn(async move {
                while let Ok(evt) = bus_rx.recv().await {
                    if evt.topic.starts_with("chat:") {
                        pm_for_events.dispatch_event("chat.message", &evt.payload.to_string());
                    } else if evt.topic.starts_with("order:") {
                        pm_for_events.dispatch_event("order.new", &evt.payload.to_string());
                    }
                }
            });

            // Setup tray
            if let Err(e) = tray::setup_tray(&handle, LanguageSetting::Ru, UiMode::Active) {
                tracing::error!("Failed to setup tray: {:?}", e);
            }

            // Handle startup window state
            let is_minimized_arg = std::env::args().any(|arg| arg == "--minimized");
            if is_minimized_arg {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.destroy();
                }
            } else if let Some(window) = app.get_webview_window("main") {
                let is_dev_server_alive = {
                    let addr: std::net::SocketAddr = "127.0.0.1:5173".parse().unwrap();
                    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_ok()
                };
                if is_dev_server_alive {
                    if let Ok(url) = "http://localhost:5173".parse() {
                        let _ = window.navigate(url);
                    }
                }
                #[cfg(target_os = "windows")]
                {
                    if let Ok(settings) = storage.get_settings() {
                        crate::window_manager::apply_webview_dev_mode(&window, settings.developer_mode);
                        if settings.theme == foxen_core::ThemeSetting::Glass {
                            crate::vibrancy::windows::apply_acrylic_blur(&window);
                        } else {
                            let is_dark = settings.theme == foxen_core::ThemeSetting::Dark;
                            crate::vibrancy::windows::clear_effects(&window, is_dark);
                        }
                    } else {
                        crate::window_manager::apply_webview_dev_mode(&window, false);
                        crate::vibrancy::windows::clear_effects(&window, false);
                    }
                }
                let _ = window.show();
                let _ = window.set_focus();
            }

            crate::notifications::register_app_user_model_id();

            // Spawn background tick for ModeMachine debounce and unfocus timer
            let tick_adapter = mode_adapter_clone.clone();
            let tick_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_millis(100));
                loop {
                    interval.tick().await;
                    tick_adapter.tick(&tick_handle);
                }
            });

            // Spawn background poller for FunPay chats & notifications
            let active_chat_ctx = Arc::new(crate::commands::ActiveChatContext::default());
            app.manage(active_chat_ctx.clone());

            let poll_account_mgr = account_mgr.clone();
            let poll_secret_store = secret_store.clone();
            let poll_event_bus = event_bus_state.inner().clone();
            let poll_app_handle = handle.clone();
            let poll_active_chat_ctx = active_chat_ctx.clone();
            let poll_mode_adapter = mode_adapter_clone.clone();
            // Reuse the same pooled client as the command handlers.
            let poll_client = shared_funpay_client_for_poll.clone();
            tauri::async_runtime::spawn(async move {
                let client = poll_client;
                async fn sync_active_chat_messages(
                    client: &FunPayClient,
                    key_str: &str,
                    active_cid: &str,
                    active_last: u64,
                    expected_snippet: Option<&str>,
                    active_username: &str,
                    is_first_poll: bool,
                    last_seen_msg_ids: &mut std::collections::HashSet<String>,
                    poll_active_chat_ctx: &Arc<ActiveChatContext>,
                    poll_event_bus: &EventBus,
                    poll_app_handle: &tauri::AppHandle,
                ) -> bool {
                    let mut details = match client.get_chat_details(key_str, active_cid).await {
                        Ok(d) => d,
                        Err(err) => {
                            tracing::warn!("Active chat {} sync failed via get_chat_details: {}", active_cid, err);
                            return false;
                        }
                    };

                    // Cross-check: if sidebar bookmark already shows a newer snippet that `chat_node` didn't return,
                    // pull the authoritative `/chat/history` JSON endpoint so the dialog never lags behind the sidebar.
                    if let Some(snippet) = expected_snippet {
                        let norm_snip = snippet.trim().trim_end_matches("...").trim().to_lowercase();
                        if !norm_snip.is_empty() {
                            let found = details.messages.iter().rev().take(6).any(|m| {
                                let txt = m.text.trim().to_lowercase();
                                txt.starts_with(&norm_snip)
                                    || ((norm_snip.contains("фото") || norm_snip.contains("изображ")) && m.image_url.is_some())
                            });
                            if !found {
                                if let Ok(page) = client.get_chat_history_page(key_str, active_cid, None).await {
                                    for msg in page.messages {
                                        if !details.messages.iter().any(|m| m.id == msg.id) {
                                            details.messages.push(msg);
                                        }
                                    }
                                    details.messages.sort_by(|a, b| {
                                        a.id.parse::<u64>().unwrap_or(0).cmp(&b.id.parse::<u64>().unwrap_or(0))
                                    });
                                }
                            }
                        }
                    }

                    if details.is_online || (!details.peer_status.is_empty() && details.peer_status != "Не в сети") {
                        let _ = poll_app_handle.emit(
                            "chat://peer_status",
                            serde_json::json!({
                                "chat_id": active_cid,
                                "peer_status": if details.is_online { "В сети" } else { details.peer_status.as_str() },
                                "is_online": details.is_online,
                            }),
                        );
                    }

                    let mut delivered_any_incoming = false;
                    for mut msg in details.messages {
                        msg.sender = FunPayClient::clean_sender_username(&msg.sender);
                        if msg.is_system {
                            msg.is_outgoing = false;
                            msg.sender = "FunPay".to_string();
                        } else if msg.is_outgoing
                            || msg.sender.eq_ignore_ascii_case(active_username)
                            || msg.sender.eq_ignore_ascii_case("вы")
                            || msg.sender.eq_ignore_ascii_case("me")
                            || msg.sender.eq_ignore_ascii_case("я")
                            || poll_active_chat_ctx.is_recent_outgoing(&msg.chat_id, Some(&msg.id), &msg.text)
                        {
                            msg.is_outgoing = true;
                        }

                        let is_newer = active_last == 0
                            || msg.id.parse::<u64>().map(|n| n > active_last).unwrap_or(false);
                        if is_newer && !last_seen_msg_ids.contains(&msg.id) {
                            last_seen_msg_ids.insert(msg.id.clone());
                            poll_active_chat_ctx.record_known_messages(active_cid, [msg.id.as_str()]);
                            if let Ok(num) = msg.id.parse::<u64>() {
                                let mut lock = poll_active_chat_ctx.current.lock().unwrap();
                                if let Some((ref cur_id, ref mut cur_last)) = *lock {
                                    if cur_id == &msg.chat_id && num > *cur_last {
                                        *cur_last = num;
                                    }
                                }
                            }
                            if !msg.is_outgoing && !msg.is_system {
                                delivered_any_incoming = true;
                            }
                            poll_event_bus.emit(
                                "chat://message",
                                serde_json::to_value(&msg).unwrap_or_default(),
                            );
                            let _ = poll_app_handle.emit("chat://message", &msg);
                        }
                    }
                    poll_active_chat_ctx.mark_chat_initialized(active_cid);

                    if !is_first_poll && delivered_any_incoming {
                        let _ = poll_app_handle.emit(
                            "chat://peer_status",
                            serde_json::json!({
                                "chat_id": active_cid,
                                "peer_status": "В сети",
                                "is_online": true,
                            }),
                        );
                    }

                    true
                }

                let mut last_seen_msg_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
                let mut last_seen_chat_messages: std::collections::HashMap<String, String> = std::collections::HashMap::new();
                let mut is_first_poll = true;
                let mut consecutive_errors: u32 = 0;
                let mut last_poll_at = std::time::Instant::now() - Duration::from_secs(5);

                loop {
                    let is_active_mode = poll_mode_adapter.current_mode() == UiMode::Active;
                    let base_delay = if is_active_mode {
                        Duration::from_millis(1200)
                    } else {
                        Duration::from_millis(3500)
                    };
                    let wait_duration = if consecutive_errors > 0 {
                        let shift = (consecutive_errors - 1).min(3);
                        Duration::from_secs((3u64 << shift).min(30))
                    } else {
                        base_delay
                    };

                    if !is_first_poll {
                        tokio::select! {
                            _ = tokio::time::sleep(wait_duration) => {}
                            _ = poll_active_chat_ctx.poll_notify.notified() => {
                                // Coalesce rapid send/switch wakeups so we never burst-spam /runner/
                                let elapsed = last_poll_at.elapsed();
                                let min_gap = Duration::from_millis(350);
                                if elapsed < min_gap {
                                    tokio::time::sleep(min_gap - elapsed).await;
                                }
                            }
                        }
                    }

                    last_poll_at = std::time::Instant::now();

                    let active = match poll_account_mgr.active_account() {
                        Some(a) => a,
                        None => {
                            is_first_poll = false;
                            continue;
                        }
                    };

                    let secret_key = format!("account_{}", active.id);
                    let secret = match poll_secret_store.get_secret(&secret_key).await {
                        Ok(Some(s)) => s,
                        _ => {
                            is_first_poll = false;
                            continue;
                        }
                    };

                    let key_str = secret.expose_secret();
                    if key_str.is_empty() {
                        is_first_poll = false;
                        continue;
                    }

                    let active_info = poll_active_chat_ctx.current.lock().unwrap().clone();
                    let active_param = active_info.as_ref().map(|(id, last)| (id.as_str(), *last));
                    let active_last_id = active_info.as_ref().map(|(_, last)| *last).unwrap_or(0);
                    let active_was_hydrating = active_info
                        .as_ref()
                        .map(|(cid, last)| *last == 0 || poll_active_chat_ctx.is_chat_hydrating_or_uninitialized(cid))
                        .unwrap_or(false);
                    let force_active_sync = poll_active_chat_ctx
                        .needs_sync
                        .swap(false, std::sync::atomic::Ordering::AcqRel);

                    match client.poll_runner_updates(key_str, active_param).await {
                        Ok(updates) => {
                        consecutive_errors = 0;
                        if last_seen_msg_ids.len() > 4000 {
                            last_seen_msg_ids.clear();
                        }

                        let mut delivered_for_active_chat = false;

                        // Process node messages FIRST so outgoing messages sent by us are recorded before bookmark checks
                        for mut msg in updates.new_messages {
                            msg.sender = FunPayClient::clean_sender_username(&msg.sender);
                            if msg.is_system {
                                msg.is_outgoing = false;
                                msg.sender = "FunPay".to_string();
                            } else if msg.is_outgoing
                                || msg.sender.eq_ignore_ascii_case(&active.username)
                                || msg.sender.eq_ignore_ascii_case("вы")
                                || msg.sender.eq_ignore_ascii_case("me")
                                || msg.sender.eq_ignore_ascii_case("я")
                                || poll_active_chat_ctx.is_recent_outgoing(&msg.chat_id, Some(&msg.id), &msg.text)
                            {
                                msg.is_outgoing = true;
                            }

                            if msg.is_outgoing {
                                poll_active_chat_ctx.mark_outgoing(&msg.chat_id, &msg.id, &msg.text);
                            }

                            if let Ok(num) = msg.id.parse::<u64>() {
                                let mut lock = poll_active_chat_ctx.current.lock().unwrap();
                                if let Some((ref cur_id, ref mut cur_last)) = *lock {
                                    if cur_id == &msg.chat_id && num > *cur_last {
                                        *cur_last = num;
                                    }
                                }
                            }

                            let is_known_history = poll_active_chat_ctx.is_known_msg_id(&msg.id);
                            let suppress_notify = is_first_poll
                                || msg.is_outgoing
                                || msg.is_system
                                || active_last_id == 0
                                || active_was_hydrating
                                || is_known_history
                                || poll_active_chat_ctx.is_chat_hydrating_or_uninitialized(&msg.chat_id);

                            if !last_seen_msg_ids.contains(&msg.id) {
                                if active_param.map(|(cid, _)| cid == msg.chat_id).unwrap_or(false) {
                                    delivered_for_active_chat = true;
                                }
                                last_seen_msg_ids.insert(msg.id.clone());
                                poll_active_chat_ctx.record_known_messages(&msg.chat_id, [msg.id.as_str()]);
                                poll_event_bus.emit(
                                    "chat://message",
                                    serde_json::to_value(&msg).unwrap_or_default(),
                                );
                                let _ = poll_app_handle.emit("chat://message", &msg);

                                if !suppress_notify {
                                    let _ = poll_app_handle.emit(
                                        "chat://peer_status",
                                        serde_json::json!({
                                            "chat_id": msg.chat_id,
                                            "peer_status": "В сети",
                                            "is_online": true,
                                        }),
                                    );
                                    let clean_sender = FunPayClient::clean_sender_username(&msg.sender);
                                    let title = format!("Сообщение от {}", clean_sender);
                                    let body = crate::notifications::clean_notification_text(&msg.text);

                                    crate::notifications::send_desktop_notification(
                                        &poll_app_handle,
                                        &title,
                                        &body,
                                    );
                                }
                            }
                        }

                        if let Some((active_cid, _)) = active_param {
                            if !active_was_hydrating {
                                poll_active_chat_ctx.mark_chat_initialized(active_cid);
                            }
                        }

                        if !updates.chats.is_empty() {
                            poll_event_bus.emit(
                                "chats://updated",
                                serde_json::to_value(&updates.chats).unwrap_or_default(),
                            );
                            let _ = poll_app_handle.emit("chats://updated", &updates.chats);

                            // Guarantee active chat dialog syncs at the exact same moment as sidebar bookmarks
                            let mut active_expected_snippet: Option<String> = None;
                            let mut active_chat_needs_sync = false;
                            for chat in &updates.chats {
                                let prev = last_seen_chat_messages.get(&chat.id).cloned();
                                let snippet_changed = prev.as_ref() != Some(&chat.last_message)
                                    && !chat.last_message.trim().is_empty();

                                let is_active_chat = active_param.map(|(cid, _)| cid == chat.id).unwrap_or(false);
                                if is_active_chat {
                                    if delivered_for_active_chat {
                                        last_seen_chat_messages.insert(chat.id.clone(), chat.last_message.clone());
                                    } else if snippet_changed || chat.unread {
                                        active_chat_needs_sync = true;
                                        active_expected_snippet = Some(chat.last_message.clone());
                                    }
                                    continue;
                                }

                                if is_first_poll {
                                    last_seen_chat_messages.insert(chat.id.clone(), chat.last_message.clone());
                                    continue;
                                }

                                if chat.unread && snippet_changed {
                                    last_seen_chat_messages.insert(chat.id.clone(), chat.last_message.clone());

                                    if poll_active_chat_ctx.is_recent_outgoing(&chat.id, None, &chat.last_message) {
                                        continue;
                                    }

                                    let clean_sender = FunPayClient::clean_sender_username(&chat.peer_username);
                                    let title = format!("Сообщение от {}", clean_sender);
                                    let body = crate::notifications::clean_notification_text(&chat.last_message);

                                    crate::notifications::send_desktop_notification(
                                        &poll_app_handle,
                                        &title,
                                        &body,
                                    );
                                } else if snippet_changed {
                                    last_seen_chat_messages.insert(chat.id.clone(), chat.last_message.clone());
                                }
                            }

                            if active_chat_needs_sync {
                                if let Some((active_cid, active_last)) = active_param {
                                    let synced = sync_active_chat_messages(
                                        &client,
                                        key_str,
                                        active_cid,
                                        active_last,
                                        active_expected_snippet.as_deref(),
                                        &active.username,
                                        is_first_poll,
                                        &mut last_seen_msg_ids,
                                        &poll_active_chat_ctx,
                                        &poll_event_bus,
                                        &poll_app_handle,
                                    )
                                    .await;
                                    if synced {
                                        if let Some(snip) = active_expected_snippet {
                                            last_seen_chat_messages.insert(active_cid.to_string(), snip);
                                        }
                                    }
                                }
                            } else if force_active_sync && !delivered_for_active_chat {
                                if let Some((active_cid, active_last)) = active_param {
                                    let expected_snip = updates
                                        .chats
                                        .iter()
                                        .find(|c| c.id == active_cid)
                                        .map(|c| c.last_message.clone());
                                    let synced = sync_active_chat_messages(
                                        &client,
                                        key_str,
                                        active_cid,
                                        active_last,
                                        expected_snip.as_deref(),
                                        &active.username,
                                        is_first_poll,
                                        &mut last_seen_msg_ids,
                                        &poll_active_chat_ctx,
                                        &poll_event_bus,
                                        &poll_app_handle,
                                    )
                                    .await;
                                    if synced {
                                        if let Some(snip) = expected_snip {
                                            last_seen_chat_messages.insert(active_cid.to_string(), snip);
                                        }
                                    }
                                }
                            }
                        } else if force_active_sync && !delivered_for_active_chat {
                            if let Some((active_cid, active_last)) = active_param {
                                let synced = sync_active_chat_messages(
                                    &client,
                                    key_str,
                                    active_cid,
                                    active_last,
                                    None,
                                    &active.username,
                                    is_first_poll,
                                    &mut last_seen_msg_ids,
                                    &poll_active_chat_ctx,
                                    &poll_event_bus,
                                    &poll_app_handle,
                                )
                                .await;
                                if !synced {
                                    poll_active_chat_ctx
                                        .needs_sync
                                        .store(true, std::sync::atomic::Ordering::Release);
                                }
                            }
                        }

                        if is_first_poll {
                            is_first_poll = false;
                        }
                        }
                        Err(runner_err) => {
                            tracing::warn!("Runner poll error: {}; trying get_chats fallback", runner_err);
                            if let Ok(chats) = client.get_chats(key_str).await {
                        consecutive_errors = 0;
                        if !chats.is_empty() {
                            poll_event_bus.emit(
                                "chats://updated",
                                serde_json::to_value(&chats).unwrap_or_default(),
                            );
                            let _ = poll_app_handle.emit("chats://updated", &chats);
                        }

                        let mut active_expected_snippet: Option<String> = None;
                        let mut active_chat_needs_sync = false;
                        for chat in &chats {
                            let prev = last_seen_chat_messages.get(&chat.id).cloned();
                            let snippet_changed = prev.as_ref() != Some(&chat.last_message)
                                && !chat.last_message.trim().is_empty();

                            let is_active_chat = active_param.map(|(cid, _)| cid == chat.id).unwrap_or(false);
                            if is_active_chat {
                                if snippet_changed || chat.unread {
                                    active_chat_needs_sync = true;
                                    active_expected_snippet = Some(chat.last_message.clone());
                                }
                                continue;
                            }

                            if is_first_poll {
                                last_seen_chat_messages.insert(chat.id.clone(), chat.last_message.clone());
                                continue;
                            }

                            if chat.unread && snippet_changed {
                                last_seen_chat_messages.insert(chat.id.clone(), chat.last_message.clone());

                                if poll_active_chat_ctx.is_recent_outgoing(&chat.id, None, &chat.last_message) {
                                    continue;
                                }

                                let clean_sender = FunPayClient::clean_sender_username(&chat.peer_username);
                                let title = format!("Сообщение от {}", clean_sender);
                                let body = crate::notifications::clean_notification_text(&chat.last_message);

                                crate::notifications::send_desktop_notification(
                                    &poll_app_handle,
                                    &title,
                                    &body,
                                );
                            } else if snippet_changed {
                                last_seen_chat_messages.insert(chat.id.clone(), chat.last_message.clone());
                            }
                        }

                        if active_chat_needs_sync {
                            if let Some((active_cid, active_last)) = active_param {
                                let synced = sync_active_chat_messages(
                                    &client,
                                    key_str,
                                    active_cid,
                                    active_last,
                                    active_expected_snippet.as_deref(),
                                    &active.username,
                                    is_first_poll,
                                    &mut last_seen_msg_ids,
                                    &poll_active_chat_ctx,
                                    &poll_event_bus,
                                    &poll_app_handle,
                                )
                                .await;
                                if synced {
                                    if let Some(snip) = active_expected_snippet {
                                        last_seen_chat_messages.insert(active_cid.to_string(), snip);
                                    }
                                }
                            }
                        }

                        if is_first_poll {
                            is_first_poll = false;
                        }
                    } else {
                        consecutive_errors = consecutive_errors.saturating_add(1);
                    }
                        }
                    }
                }
            });

            Ok(())
        }})
        .on_window_event(move |window, event| {
            if window.label() != "main" {
                return;
            }
            let app = window.app_handle();
            match event {
                WindowEvent::Focused(focused) => {
                    mode_adapter.handle_signal(app, WindowSignal::FocusChanged(*focused));
                }
                WindowEvent::Resized(_) => {
                    if let Ok(minimized) = window.is_minimized() {
                        mode_adapter.handle_signal(app, WindowSignal::MinimizeChanged(minimized));
                    }
                }
                WindowEvent::CloseRequested { api, .. } => {
                    // Prevent default exit, hand off to ModeMachine (destroy into tray)
                    api.prevent_close();

                    crate::notifications::send_desktop_notification(
                        app,
                        "Noctilun",
                        "Приложение работает в фоновом режиме",
                    );

                    mode_adapter.handle_signal(app, WindowSignal::CloseRequested);
                }
                WindowEvent::Destroyed => {
                    mode_adapter.handle_signal(app, WindowSignal::WindowDestroyed);
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app_handle, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                // If code is None (e.g. windows closed/destroyed), keep app alive in tray.
                // If code is Some(_), it was explicitly requested by app.exit(code) - allow exit!
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
