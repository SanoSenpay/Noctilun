use crate::mode_adapter::ModeAdapter;
use foxen_core::{
    AccountManager, AccountProfile, AppSettings, EventBus, MultiAccountState, OrderRecord,
    SalesStats, SequencedEvent, SnapshotDelta, Storage, UiMode,
};
use foxen_plugin_host::{PluginInfo, PluginManager, PluginPackageInspection};
use foxen_secrets::SecretStore;
use funpay_client::{ChatDetails, ChatHistoryPage, FunPayChatSummary, FunPayClient, FunPayMessage};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{ipc::Channel, AppHandle, Emitter, Manager, State};

#[tauri::command]
pub fn get_ui_mode(mode_adapter: State<'_, ModeAdapter>) -> UiMode {
    mode_adapter.current_mode()
}

#[tauri::command]
pub fn set_ui_mode(
    app: AppHandle,
    mode_adapter: State<'_, ModeAdapter>,
    mode: UiMode,
) -> Result<(), String> {
    mode_adapter.force_mode(&app, mode);
    Ok(())
}

#[tauri::command]
pub fn get_snapshot(event_bus: State<'_, EventBus>, since_seq: u64) -> SnapshotDelta {
    event_bus.get_snapshot(since_seq)
}

#[tauri::command]
pub async fn subscribe_events_channel(
    event_bus: State<'_, EventBus>,
    channel: Channel<SequencedEvent>,
) -> Result<(), String> {
    let mut rx = event_bus.subscribe();
    tokio::spawn(async move {
        while let Ok(event) = rx.recv().await {
            if channel.send(event).is_err() {
                break;
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub fn get_accounts_state(account_mgr: State<'_, AccountManager>) -> MultiAccountState {
    account_mgr.get_state()
}

#[tauri::command]
pub async fn login_account(
    app: AppHandle,
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    event_bus: State<'_, EventBus>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    golden_key: String,
) -> Result<AccountProfile, String> {
    let parsed = funpay_client
        .authenticate(&golden_key)
        .await
        .map_err(|e| e.to_string())?;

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

    // Store credentials safely in Windows Credential Manager
    let secret_key = format!("account_{}", profile.id);
    secret_store
        .set_secret(&secret_key, SecretString::new(golden_key.into()))
        .await
        .map_err(|e| format!("Не удалось сохранить ключ в Windows Credential Manager: {}", e))?;

    // Update account manager state
    let profile_clone = profile.clone();
    account_mgr
        .add_or_update_account(profile_clone)
        .map_err(|e| format!("Ошибка сохранения профиля: {}", e))?;
    let _ = account_mgr.set_active_account(&profile.id);

    // Publish event on EventBus (seq incremented)
    event_bus.emit(
        "account://updated",
        serde_json::to_value(&profile).unwrap_or_default(),
    );

    let _ = app.emit("account://updated", &profile);

    Ok(profile)
}

#[tauri::command]
pub async fn start_browser_login(
    app: AppHandle,
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    event_bus: State<'_, EventBus>,
) -> Result<crate::auth_server::BrowserAuthSessionInfo, String> {
    crate::auth_server::start_browser_login_server(
        app,
        account_mgr.inner().clone(),
        secret_store.inner().clone(),
        event_bus.inner().clone(),
    )
    .await
}

#[tauri::command]
pub fn cancel_browser_login() -> Result<(), String> {
    crate::auth_server::cancel_browser_login();
    Ok(())
}

#[tauri::command]
pub fn set_active_account(
    app: AppHandle,
    account_mgr: State<'_, AccountManager>,
    event_bus: State<'_, EventBus>,
    account_id: String,
) -> Result<bool, String> {
    let success = account_mgr
        .set_active_account(&account_id)
        .map_err(|e| e.to_string())?;

    if success {
        event_bus.emit(
            "account://active_changed",
            serde_json::to_value(&account_id).unwrap_or_default(),
        );
        let _ = app.emit("account://active_changed", &account_id);
    }

    Ok(success)
}

#[tauri::command]
pub async fn remove_account(
    app: AppHandle,
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    event_bus: State<'_, EventBus>,
    account_id: String,
) -> Result<bool, String> {
    let secret_key = format!("account_{}", account_id);
    let _ = secret_store.delete_secret(&secret_key).await;

    let success = account_mgr
        .remove_account(&account_id)
        .map_err(|e| e.to_string())?;

    if success {
        event_bus.emit(
            "account://removed",
            serde_json::to_value(&account_id).unwrap_or_default(),
        );
        let _ = app.emit("account://removed", &account_id);
    }

    Ok(success)
}

#[tauri::command]
pub async fn get_chats(
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
) -> Result<Vec<FunPayChatSummary>, String> {
    let active = match account_mgr.active_account() {
        Some(acc) => acc,
        None => return Ok(Vec::new()),
    };

    let secret_key = format!("account_{}", active.id);
    let secret = match secret_store
        .get_secret(&secret_key)
        .await
        .map_err(|e| e.to_string())?
    {
        Some(s) => s,
        None => return Ok(Vec::new()),
    };

    let chats = funpay_client
        .get_chats(secret.expose_secret())
        .await
        .map_err(|e| e.to_string())?;

    // Update unread count on profile
    let unread_count = chats.iter().filter(|c| c.unread).count() as u32;
    let mut updated_profile = active;
    updated_profile.unread_chats_count = unread_count;
    let _ = account_mgr.add_or_update_account(updated_profile);

    Ok(chats)
}

#[tauri::command]
pub async fn get_chat_history(
    chat_id: String,
    app: AppHandle,
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    active_chat_ctx: State<'_, Arc<ActiveChatContext>>,
) -> Result<ChatDetails, String> {
    let active = match account_mgr.active_account() {
        Some(acc) => acc,
        None => return Ok(ChatDetails {
            messages: Vec::new(),
            peer_status: "Не в сети".to_string(),
            is_online: false,
            has_more_history: false,
            oldest_message_id: None,
        }),
    };

    let secret_key = format!("account_{}", active.id);
    let secret = match secret_store
        .get_secret(&secret_key)
        .await
        .map_err(|e| e.to_string())?
    {
        Some(s) => s,
        None => return Ok(ChatDetails {
            messages: Vec::new(),
            peer_status: "Не в сети".to_string(),
            is_online: false,
            has_more_history: false,
            oldest_message_id: None,
        }),
    };

    let mut details = funpay_client
        .get_chat_details(secret.expose_secret(), &chat_id)
        .await
        .map_err(|e| e.to_string())?;

    for msg in &mut details.messages {
        if msg.is_system {
            msg.is_outgoing = false;
            msg.sender = "FunPay".to_string();
            continue;
        }
        let is_mine = msg.is_outgoing
            || msg.sender.eq_ignore_ascii_case(&active.username)
            || msg.sender.eq_ignore_ascii_case("вы")
            || msg.sender.eq_ignore_ascii_case("me")
            || msg.sender.eq_ignore_ascii_case("я");
        if is_mine {
            msg.is_outgoing = true;
            if msg.sender == "Собеседник" || msg.sender.is_empty() {
                msg.sender = active.username.clone();
            }
        }
        msg.sender = FunPayClient::clean_sender_username(&msg.sender);
    }

    // Fast runner `chat_node` often omits presence text; resolve real FunPay status non-blockingly.
    if !details.is_online && details.peer_status == "Не в сети" {
        let client_bg = funpay_client.inner().clone();
        let key_bg = secret.expose_secret().to_string();
        let chat_id_bg = chat_id.clone();
        let app_bg = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Ok((peer_status, is_online)) = client_bg.get_chat_peer_status(&key_bg, &chat_id_bg).await {
                let _ = app_bg.emit(
                    "chat://peer_status",
                    serde_json::json!({
                        "chat_id": chat_id_bg,
                        "peer_status": peer_status,
                        "is_online": is_online,
                    }),
                );
            }
        });
    }

    active_chat_ctx.record_known_messages(&chat_id, details.messages.iter().map(|m| m.id.as_str()));
    Ok(details)
}

#[tauri::command]
pub async fn get_older_chat_messages(
    chat_id: String,
    last_message_id: Option<u64>,
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
) -> Result<ChatHistoryPage, String> {
    let active = match account_mgr.active_account() {
        Some(acc) => acc,
        None => return Ok(ChatHistoryPage {
            messages: Vec::new(),
            has_more: false,
            oldest_id: None,
        }),
    };

    let secret_key = format!("account_{}", active.id);
    let secret = match secret_store
        .get_secret(&secret_key)
        .await
        .map_err(|e| e.to_string())?
    {
        Some(s) => s,
        None => return Ok(ChatHistoryPage {
            messages: Vec::new(),
            has_more: false,
            oldest_id: None,
        }),
    };

    let mut page = funpay_client
        .get_chat_history_page(secret.expose_secret(), &chat_id, last_message_id)
        .await
        .map_err(|e| e.to_string())?;

    for msg in &mut page.messages {
        if msg.is_system {
            msg.is_outgoing = false;
            msg.sender = "FunPay".to_string();
            continue;
        }
        let is_mine = msg.is_outgoing
            || msg.sender.eq_ignore_ascii_case(&active.username)
            || msg.sender.eq_ignore_ascii_case("вы")
            || msg.sender.eq_ignore_ascii_case("me")
            || msg.sender.eq_ignore_ascii_case("я");
        if is_mine {
            msg.is_outgoing = true;
            if msg.sender == "Собеседник" || msg.sender.is_empty() {
                msg.sender = active.username.clone();
            }
        }
        msg.sender = FunPayClient::clean_sender_username(&msg.sender);
    }

    Ok(page)
}

#[derive(Default)]
pub struct ActiveChatContext {
    pub current: std::sync::Mutex<Option<(String, u64)>>,
    pub hydrating_chat_id: std::sync::Mutex<Option<String>>,
    pub initialized_chats: std::sync::Mutex<std::collections::HashSet<String>>,
    pub known_msg_ids: std::sync::Mutex<std::collections::HashSet<String>>,
    pub recent_outgoing_texts: std::sync::Mutex<std::collections::HashMap<String, (String, std::time::Instant)>>,
    pub recent_outgoing_ids: std::sync::Mutex<std::collections::HashSet<String>>,
    pub poll_notify: Arc<tokio::sync::Notify>,
    pub needs_sync: std::sync::atomic::AtomicBool,
}

fn normalize_msg_cmp(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

impl ActiveChatContext {
    pub fn record_known_messages<'a>(&self, chat_id: &str, ids: impl IntoIterator<Item = &'a str>) {
        let mut max_num = 0u64;
        {
            let mut known = self.known_msg_ids.lock().unwrap();
            if known.len() > 4000 {
                known.clear();
            }
            for raw in ids {
                let clean = raw.trim_start_matches("message-").trim();
                if !clean.is_empty() {
                    known.insert(clean.to_string());
                    if let Ok(num) = clean.parse::<u64>() {
                        if num > max_num {
                            max_num = num;
                        }
                    }
                }
            }
        }

        self.initialized_chats
            .lock()
            .unwrap()
            .insert(chat_id.to_string());

        {
            let mut hydrating = self.hydrating_chat_id.lock().unwrap();
            if hydrating.as_deref() == Some(chat_id) {
                *hydrating = None;
            }
        }

        if max_num > 0 {
            let mut lock = self.current.lock().unwrap();
            if let Some((ref cur_id, ref mut cur_last)) = *lock {
                if cur_id == chat_id && max_num > *cur_last {
                    *cur_last = max_num;
                }
            }
        }
    }

    pub fn is_known_msg_id(&self, msg_id: &str) -> bool {
        let clean = msg_id.trim_start_matches("message-").trim();
        !clean.is_empty() && self.known_msg_ids.lock().unwrap().contains(clean)
    }

    pub fn is_chat_hydrating_or_uninitialized(&self, chat_id: &str) -> bool {
        if self.hydrating_chat_id.lock().unwrap().as_deref() == Some(chat_id) {
            return true;
        }
        !self.initialized_chats.lock().unwrap().contains(chat_id)
    }

    pub fn mark_chat_initialized(&self, chat_id: &str) {
        self.initialized_chats
            .lock()
            .unwrap()
            .insert(chat_id.to_string());
        let mut hydrating = self.hydrating_chat_id.lock().unwrap();
        if hydrating.as_deref() == Some(chat_id) {
            *hydrating = None;
        }
    }

    pub fn mark_outgoing(&self, chat_id: &str, msg_id: &str, text: &str) {
        let clean_id = msg_id.trim_start_matches("message-").trim().to_string();
        if !clean_id.is_empty() {
            let mut ids = self.recent_outgoing_ids.lock().unwrap();
            if ids.len() > 256 {
                ids.clear();
            }
            ids.insert(clean_id.clone());
        }

        let norm_text = normalize_msg_cmp(text);
        if !norm_text.is_empty() {
            let mut texts = self.recent_outgoing_texts.lock().unwrap();
            texts.insert(chat_id.to_string(), (norm_text, std::time::Instant::now()));
        }

        if let Ok(num) = clean_id.parse::<u64>() {
            let mut lock = self.current.lock().unwrap();
            if let Some((ref cur_id, ref mut cur_last)) = *lock {
                if cur_id == chat_id && num > *cur_last {
                    *cur_last = num;
                }
            }
        }
    }

    pub fn is_recent_outgoing(&self, chat_id: &str, msg_id: Option<&str>, text: &str) -> bool {
        if let Some(mid) = msg_id {
            let clean_id = mid.trim_start_matches("message-").trim();
            if !clean_id.is_empty() && self.recent_outgoing_ids.lock().unwrap().contains(clean_id) {
                return true;
            }
        }

        let norm_candidate = normalize_msg_cmp(text);
        if norm_candidate.is_empty() {
            return false;
        }
        let texts = self.recent_outgoing_texts.lock().unwrap();
        if let Some((sent_norm, at)) = texts.get(chat_id) {
            if at.elapsed() <= std::time::Duration::from_secs(45) {
                if &norm_candidate == sent_norm {
                    return true;
                }
                if let Some(after_colon) = norm_candidate.split_once(':').map(|(_, r)| r.trim()) {
                    if after_colon == sent_norm {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[tauri::command]
pub fn set_active_chat_context(
    chat_id: Option<String>,
    last_message_id: Option<u64>,
    is_hydrating: Option<bool>,
    context: State<'_, Arc<ActiveChatContext>>,
) {
    let hydrating = is_hydrating.unwrap_or(false);
    {
        let mut hyd_lock = context.hydrating_chat_id.lock().unwrap();
        *hyd_lock = if hydrating { chat_id.clone() } else { None };
    }
    let changed_to_active = {
        let mut lock = context.current.lock().unwrap();
        let next = chat_id.map(|cid| (cid, last_message_id.unwrap_or(0)));
        let changed = next.as_ref().map(|(c, _)| c) != lock.as_ref().map(|(c, _)| c);
        *lock = next;
        changed
    };
    if changed_to_active && !hydrating {
        context
            .needs_sync
            .store(true, std::sync::atomic::Ordering::Release);
        context.poll_notify.notify_one();
    }
}

#[tauri::command]
pub async fn send_chat_message(
    chat_id: String,
    text: String,
    image_bytes: Option<Vec<u8>>,
    image_name: Option<String>,
    app: AppHandle,
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    event_bus: State<'_, EventBus>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    active_chat_ctx: State<'_, Arc<ActiveChatContext>>,
) -> Result<FunPayMessage, String> {
    let active = match account_mgr.active_account() {
        Some(acc) => acc,
        None => return Err("Нет активного аккаунта FunPay".to_string()),
    };

    let secret_key = format!("account_{}", active.id);
    let secret = match secret_store
        .get_secret(&secret_key)
        .await
        .map_err(|e| e.to_string())?
    {
        Some(s) => s,
        None => return Err("Ключ авторизации не найден в Windows Credential Manager".to_string()),
    };

    let mut image_id = None;
    if let Some(bytes) = image_bytes {
        if !bytes.is_empty() {
            let fname = image_name.unwrap_or_else(|| "image.png".to_string());
            let uploaded_id = funpay_client
                .upload_chat_image(secret.expose_secret(), &bytes, &fname)
                .await
                .map_err(|e| format!("Ошибка загрузки изображения: {e}"))?;
            image_id = Some(uploaded_id);
        }
    }

    let mut message = funpay_client
        .send_message_with_image(secret.expose_secret(), &chat_id, &text, image_id)
        .await
        .map_err(|e| e.to_string())?;

    message.is_outgoing = true;
    message.sender = active.username.clone();
    active_chat_ctx.mark_outgoing(&chat_id, &message.id, &message.text);
    active_chat_ctx.poll_notify.notify_one();

    event_bus.emit(
        "chat://message",
        serde_json::to_value(&message).unwrap_or_default(),
    );
    let _ = app.emit("chat://message", &message);

    Ok(message)
}

#[tauri::command]
pub fn list_plugins(plugin_mgr: State<'_, PluginManager>) -> Vec<PluginInfo> {
    plugin_mgr.list_plugins()
}

#[tauri::command]
pub fn toggle_plugin(
    plugin_mgr: State<'_, PluginManager>,
    plugin_id: String,
    enabled: bool,
) -> Result<bool, String> {
    plugin_mgr
        .set_enabled(&plugin_id, enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_plugin_ui(
    plugin_mgr: State<'_, PluginManager>,
    plugin_id: String,
    ui_name: Option<String>,
) -> Result<String, String> {
    let name = ui_name.unwrap_or_else(|| "settings".to_string());
    plugin_mgr
        .get_plugin_ui(&plugin_id, &name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_plugin_settings(
    storage: State<'_, Storage>,
    plugin_id: String,
) -> Result<Option<String>, String> {
    storage
        .get_kv(&format!("plugin:{}:settings", plugin_id))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_plugin_settings(
    storage: State<'_, Storage>,
    plugin_mgr: State<'_, PluginManager>,
    plugin_id: String,
    settings_json: String,
) -> Result<(), String> {
    storage
        .set_kv(&format!("plugin:{}:settings", plugin_id), &settings_json)
        .map_err(|e| e.to_string())?;

    // Notify ONLY the target plugin of its settings change (prevent cross-plugin leak)
    plugin_mgr.dispatch_event_to(&plugin_id, "settings.changed", &settings_json);
    let _ = plugin_mgr.dispatch_ui_event(&plugin_id, r#"{"type":"save"}"#);
    Ok(())
}

fn parse_optional_plugin_json(raw: Option<String>) -> Option<serde_json::Value> {
    raw.map(|text| {
        serde_json::from_str(&text).unwrap_or_else(|_| serde_json::Value::String(text))
    })
}

#[tauri::command]
pub async fn dispatch_plugin_custom_message(
    plugin_mgr: State<'_, PluginManager>,
    plugin_id: String,
    payload_json: String,
) -> Result<Option<serde_json::Value>, String> {
    let mgr = plugin_mgr.inner().clone();
    tokio::task::spawn_blocking(move || mgr.dispatch_custom_message(&plugin_id, &payload_json))
        .await
        .map_err(|e| format!("Ошибка фоновой задачи плагина: {}", e))?
        .map(parse_optional_plugin_json)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn close_plugin_overlay(
    plugin_mgr: State<'_, PluginManager>,
    plugin_id: String,
) -> Result<(), String> {
    plugin_mgr
        .close_overlay(&plugin_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_plugin_logs(
    plugin_mgr: State<'_, PluginManager>,
    plugin_id: String,
) -> Result<Vec<foxen_plugin_host::PluginLogEntry>, String> {
    plugin_mgr
        .get_plugin_logs(&plugin_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reload_plugin(
    plugin_mgr: State<'_, PluginManager>,
    plugin_id: String,
) -> Result<PluginInfo, String> {
    plugin_mgr
        .reload_plugin(&plugin_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_plugin_custom_page_url(
    plugin_mgr: State<'_, PluginManager>,
    plugin_id: String,
    rel_path: String,
) -> Result<String, String> {
    let clean = rel_path.trim().trim_start_matches(['/', '\\']);
    // Ensure the requested asset exists inside the plugin directory before exposing URL
    plugin_mgr
        .resolve_plugin_asset(&plugin_id, clean)
        .map_err(|e| e.to_string())?;

    #[cfg(target_os = "windows")]
    {
        Ok(format!("http://noc-plugin.localhost/{}/{}", plugin_id, clean))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(format!("noc-plugin://{}/{}", plugin_id, clean))
    }
}

#[tauri::command]
pub async fn dispatch_plugin_ui_event(
    plugin_mgr: State<'_, PluginManager>,
    plugin_id: String,
    event_json: String,
) -> Result<Option<serde_json::Value>, String> {
    let mgr = plugin_mgr.inner().clone();
    tokio::task::spawn_blocking(move || mgr.dispatch_ui_event(&plugin_id, &event_json))
        .await
        .map_err(|e| format!("Ошибка фоновой задачи плагина: {}", e))?
        .map(parse_optional_plugin_json)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn inspect_plugin_package(
    plugin_mgr: State<'_, PluginManager>,
    bytes: Vec<u8>,
) -> Result<PluginPackageInspection, String> {
    plugin_mgr
        .inspect_package(&bytes)
        .map_err(|e| e.to_string())
}

fn confirm_native_action(title: &str, message: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::UI::WindowsAndMessaging::{
            MessageBoxW, IDYES, MB_ICONWARNING, MB_TOPMOST, MB_YESNO,
        };
        let t: Vec<u16> = std::ffi::OsStr::new(title)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let m: Vec<u16> = std::ffi::OsStr::new(message)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let res = unsafe {
            MessageBoxW(
                None,
                PCWSTR(m.as_ptr()),
                PCWSTR(t.as_ptr()),
                MB_YESNO | MB_ICONWARNING | MB_TOPMOST,
            )
        };
        res == IDYES
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, message);
        false
    }
}

#[tauri::command]
pub fn install_plugin_package(
    plugin_mgr: State<'_, PluginManager>,
    storage: State<'_, Storage>,
    bytes: Vec<u8>,
    granted_permissions: Vec<String>,
) -> Result<PluginInfo, String> {
    let inspection = plugin_mgr.inspect_package(&bytes).map_err(|e| e.to_string())?;
    let mut allowed: Vec<String> = inspection.manifest.permissions.required.clone();
    for opt in &inspection.manifest.permissions.optional {
        if granted_permissions.contains(opt) && !allowed.contains(opt) {
            allowed.push(opt.clone());
        }
    }
    let perm_summary = if allowed.is_empty() {
        "без дополнительных разрешений".to_string()
    } else {
        allowed.join(", ")
    };
    let net_summary = if inspection.manifest.permissions.network.is_empty() {
        "нет".to_string()
    } else {
        inspection.manifest.permissions.network.join(", ")
    };
    let prompt = format!(
        "Установить плагин «{}» ({}) v{}?\n\nРазрешения: {}\nДоступ в сеть: {}",
        inspection.manifest.name,
        inspection.manifest.id,
        inspection.manifest.version,
        perm_summary,
        net_summary
    );
    if !confirm_native_action("Установка плагина Noctilun", &prompt) {
        return Err("Установка плагина отменена пользователем".to_string());
    }

    let info = plugin_mgr
        .install_package(&bytes, allowed.clone())
        .map_err(|e| e.to_string())?;

    let granted_json = serde_json::to_string(&allowed).unwrap_or_else(|_| "[]".to_string());
    let _ = storage.set_kv(&format!("plugin:{}:granted_permissions", info.id), &granted_json);
    Ok(info)
}

#[tauri::command]
pub fn uninstall_plugin(
    plugin_mgr: State<'_, PluginManager>,
    storage: State<'_, Storage>,
    plugin_id: String,
) -> Result<(), String> {
    plugin_mgr
        .uninstall_plugin(&plugin_id)
        .map_err(|e| e.to_string())?;
    let _ = storage.set_kv(&format!("plugin:{}:granted_permissions", plugin_id), "");
    Ok(())
}

#[tauri::command]
pub fn get_sales_stats(storage: State<'_, Storage>) -> Result<SalesStats, String> {
    storage.get_sales_stats().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_orders(storage: State<'_, Storage>, limit: Option<usize>) -> Result<Vec<OrderRecord>, String> {
    storage.get_orders(limit.unwrap_or(200)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    let parsed = tauri::Url::parse(trimmed).map_err(|e| format!("Invalid URL: {e}"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        other => return Err(format!("Unsupported URL scheme: {other}")),
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(parsed.as_str())
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new("xdg-open")
            .arg(parsed.as_str())
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[tauri::command]
pub async fn sync_orders_from_funpay(
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    storage: State<'_, Storage>,
    funpay_client: State<'_, Arc<FunPayClient>>,
) -> Result<Vec<OrderRecord>, String> {
    let active = match account_mgr.active_account() {
        Some(acc) => acc,
        None => return Err("Нет активного аккаунта FunPay".to_string()),
    };

    let secret_key = format!("account_{}", active.id);
    let secret = match secret_store
        .get_secret(&secret_key)
        .await
        .map_err(|e| e.to_string())?
    {
        Some(s) => s,
        None => return Err("Ключ авторизации не найден в Windows Credential Manager".to_string()),
    };

    let orders_summary = funpay_client
        .get_sales_orders(secret.expose_secret())
        .await
        .map_err(|e| e.to_string())?;

    for o in orders_summary.iter() {
        let status = if o.status.to_lowercase().contains("возврат") || o.status.to_lowercase().contains("refund") {
            "refunded"
        } else if o.status.to_lowercase().contains("закрыт") || o.status.to_lowercase().contains("closed") {
            "completed"
        } else if o.status.to_lowercase().contains("оплачен") || o.status.to_lowercase().contains("paid") {
            "paid"
        } else {
            "pending"
        };

        let record = OrderRecord {
            order_id: o.id.clone(),
            buyer_name: o.buyer.clone(),
            buyer_avatar_url: o.buyer_avatar_url.clone(),
            description: o.title.clone(),
            amount_rub: o.price_rub,
            currency: o.currency.clone(),
            status: status.to_string(),
            created_at: o.timestamp,
        };
        let _ = storage.insert_order(&record);
    }

    storage.get_orders(5000).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn refresh_active_account(
    app: AppHandle,
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    event_bus: State<'_, EventBus>,
    funpay_client: State<'_, Arc<FunPayClient>>,
) -> Result<Option<AccountProfile>, String> {
    let active = match account_mgr.active_account() {
        Some(acc) => acc,
        None => return Ok(None),
    };
    let secret_key = format!("account_{}", active.id);
    let secret = match secret_store
        .get_secret(&secret_key)
        .await
        .map_err(|e| e.to_string())?
    {
        Some(s) => s,
        None => return Ok(Some(active)),
    };

    let parsed = funpay_client
        .authenticate(secret.expose_secret())
        .await
        .map_err(|e| e.to_string())?;

    let profile = AccountProfile {
        id: if parsed.id.is_empty() || parsed.id == "unknown" {
            active.id.clone()
        } else {
            parsed.id
        },
        username: if parsed.username.is_empty() || parsed.username == "FunPay Seller" {
            active.username.clone()
        } else {
            parsed.username
        },
        avatar_url: parsed.avatar_url.or(active.avatar_url),
        balance_rub: parsed.balance_rub,
        currency: parsed.currency,
        active_orders_count: parsed.active_orders_count.max(active.active_orders_count),
        unread_chats_count: parsed.unread_chats_count,
        is_online: parsed.is_online,
    };

    let _ = account_mgr.add_or_update_account(profile.clone());
    event_bus.emit(
        "account://updated",
        serde_json::to_value(&profile).unwrap_or_default(),
    );
    let _ = app.emit("account://updated", &profile);

    Ok(Some(profile))
}

#[tauri::command]
pub async fn send_review_reply(
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    order_id: String,
    text: String,
) -> Result<(), String> {
    let active = match account_mgr.active_account() {
        Some(acc) => acc,
        None => return Err("Нет активного аккаунта".to_string()),
    };
    let secret_key = format!("account_{}", active.id);
    let secret = match secret_store
        .get_secret(&secret_key)
        .await
        .map_err(|e| e.to_string())?
    {
        Some(s) => s,
        None => return Err("Ключ авторизации не найден в хранилище".to_string()),
    };
    funpay_client
        .send_review_reply(secret.expose_secret(), &order_id, &text, None)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_user_reviews(
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    user_id: Option<String>,
) -> Result<Vec<funpay_client::FunPayReviewRecord>, String> {
    let active = account_mgr.active_account();
    let target_id = match user_id {
        Some(uid) if !uid.is_empty() => uid,
        _ => match active {
            Some(ref acc) => acc.id.clone(),
            None => return Ok(Vec::new()),
        },
    };

    let secret = match secret_store
        .get_secret(&format!("account_{}", target_id))
        .await
        .map_err(|e| e.to_string())?
    {
        Some(s) => Some(s),
        None => match active {
            Some(ref acc) => secret_store
                .get_secret(&format!("account_{}", acc.id))
                .await
                .map_err(|e| e.to_string())?,
            None => None,
        },
    };
    let Some(secret) = secret else {
        return Ok(Vec::new());
    };

    funpay_client
        .get_user_reviews(secret.expose_secret(), &target_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_user_lots(
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    user_id: Option<String>,
) -> Result<Vec<funpay_client::FunPayLotRecord>, String> {
    let active = account_mgr.active_account();
    let target_id = match user_id {
        Some(uid) if !uid.is_empty() => uid,
        _ => match active {
            Some(ref acc) => acc.id.clone(),
            None => return Ok(Vec::new()),
        },
    };

    let secret = match secret_store
        .get_secret(&format!("account_{}", target_id))
        .await
        .map_err(|e| e.to_string())?
    {
        Some(s) => Some(s),
        None => match active {
            Some(ref acc) => secret_store
                .get_secret(&format!("account_{}", acc.id))
                .await
                .map_err(|e| e.to_string())?,
            None => None,
        },
    };
    let Some(secret) = secret else {
        return Ok(Vec::new());
    };

    funpay_client
        .get_user_lots(secret.expose_secret(), &target_id)
        .await
        .map_err(|e| e.to_string())
}

async fn resolve_active_golden_key(
    account_mgr: &AccountManager,
    secret_store: &Arc<dyn SecretStore>,
) -> Result<String, String> {
    let active = account_mgr
        .active_account()
        .ok_or_else(|| "Нет активного аккаунта".to_string())?;
    let secret = secret_store
        .get_secret(&format!("account_{}", active.id))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Ключ авторизации не найден в хранилище".to_string())?;
    Ok(secret.expose_secret().to_string())
}

#[tauri::command]
pub async fn get_lot_edit_form(
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    offer_id: Option<String>,
    node_id: Option<String>,
) -> Result<funpay_client::FunPayLotEditForm, String> {
    let key = resolve_active_golden_key(account_mgr.inner(), secret_store.inner()).await?;
    funpay_client
        .get_lot_edit_form(&key, offer_id.as_deref(), node_id.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_lot_form(
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    fields: std::collections::BTreeMap<String, String>,
) -> Result<funpay_client::FunPayLotSaveResult, String> {
    let key = resolve_active_golden_key(account_mgr.inner(), secret_store.inner()).await?;
    funpay_client
        .save_lot_form(&key, fields)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_lot(
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    offer_id: String,
) -> Result<(), String> {
    let key = resolve_active_golden_key(account_mgr.inner(), secret_store.inner()).await?;
    funpay_client
        .delete_lot(&key, &offer_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_funpay_user_profile(
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    user_id: Option<String>,
    chat_id: Option<String>,
) -> Result<funpay_client::FunPayUserProfile, String> {
    let key = resolve_active_golden_key(account_mgr.inner(), secret_store.inner()).await?;

    let mut target_id = user_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if target_id.is_none() {
        if let Some(cid) = chat_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            target_id = funpay_client
                .get_chat_peer_user_id(&key, &cid)
                .await
                .map_err(|e| e.to_string())?;
        }
    }

    let resolved_uid = target_id.ok_or_else(|| {
        "Не удалось определить ID пользователя FunPay для этого диалога".to_string()
    })?;

    funpay_client
        .get_user_profile(&key, &resolved_uid)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FoxenRemoteProfile {
    pub banner_id: Option<String>,
    pub banner_url: Option<String>,
    pub description: Option<String>,
    pub nickname_effect: Option<serde_json::Value>,
    pub emoji: Option<String>,
    pub is_premium: bool,
    pub has_foxen_profile: bool,
}

#[tauri::command]
pub async fn foxen_fetch_user_profile(
    user_id: String,
    username: Option<String>,
) -> Result<FoxenRemoteProfile, String> {
    const FOXEN_SERVER: &str = "https://api.foxen.site";
    let clean_id = user_id.trim().to_string();
    let clean_name = username.unwrap_or_default().trim().to_string();
    let target = if !clean_id.is_empty() {
        clean_id.clone()
    } else {
        clean_name.clone()
    };
    if target.is_empty() {
        return Err("Не указан ID пользователя FunPay".to_string());
    }

    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let kv_fut = async {
        if clean_id.is_empty() {
            return None;
        }
        let mut url = reqwest::Url::parse(FOXEN_SERVER).ok()?;
        url.path_segments_mut()
            .ok()?
            .extend(["funpay", "users", clean_id.as_str(), "profile"]);
        let res = http.get(url).send().await.ok()?;
        if !res.status().is_success() {
            return None;
        }
        res.json::<serde_json::Value>().await.ok()
    };

    let api_fut = async {
        let mut url = reqwest::Url::parse(FOXEN_SERVER).ok()?;
        url.path_segments_mut()
            .ok()?
            .extend(["api", "users", target.as_str()]);
        let res = http.get(url).send().await.ok()?;
        if !res.status().is_success() {
            return None;
        }
        res.json::<serde_json::Value>().await.ok()
    };

    let effect_fut = async {
        let mut url = reqwest::Url::parse(FOXEN_SERVER).ok()?;
        url.set_path("/api/user/nickname-effect");
        {
            let mut pairs = url.query_pairs_mut();
            if !clean_id.is_empty() {
                pairs.append_pair("fp_user_id", clean_id.as_str());
            }
            if !clean_name.is_empty() {
                pairs.append_pair("username", clean_name.as_str());
            }
        }
        let res = http.get(url).send().await.ok()?;
        if !res.status().is_success() {
            return None;
        }
        res.json::<serde_json::Value>().await.ok()
    };

    let (kv_json, api_json, effect_json) = tokio::join!(kv_fut, api_fut, effect_fut);

    let mut banner_id = kv_json
        .as_ref()
        .and_then(|j| j.get("bannerId").or_else(|| j.get("banner_id")))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut banner_url = kv_json
        .as_ref()
        .and_then(|j| j.get("banner_url").or_else(|| j.get("bannerUrl")))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut description = kv_json
        .as_ref()
        .and_then(|j| j.get("description"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let prof = api_json
        .as_ref()
        .and_then(|j| j.get("profile").or(Some(j)));

    if description.is_none() {
        description = prof
            .and_then(|p| p.get("description"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
    }

    if banner_url.is_none() {
        banner_url = prof
            .and_then(|p| p.get("banner_url").or_else(|| p.get("bannerUrl")))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
    }
    if banner_id.is_none() {
        banner_id = prof
            .and_then(|p| p.get("banner_id").or_else(|| p.get("bannerId")))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
    }

    let kv_effect = effect_json
        .as_ref()
        .and_then(|j| j.get("effect"))
        .filter(|v| v.is_object() && v.get("id").is_some())
        .cloned();

    let nickname_effect = kv_effect.or_else(|| {
        prof.and_then(|p| p.get("nickname_effect"))
            .filter(|v| v.is_object() && v.get("id").is_some())
            .cloned()
    });

    let emoji = prof
        .and_then(|p| p.get("emoji"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let is_premium = prof
        .map(|p| {
            p.get("is_premium").and_then(|v| v.as_bool()).unwrap_or(false)
                || p.get("subscription")
                    .and_then(|s| s.get("is_active"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                || p.get("subscription")
                    .and_then(|s| s.get("is_lifetime"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
        })
        .unwrap_or(false);

    let has_foxen_profile = banner_id.is_some()
        || banner_url.is_some()
        || description.is_some()
        || nickname_effect.is_some()
        || emoji.is_some()
        || is_premium
        || api_json
            .as_ref()
            .and_then(|j| j.get("ok"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

    Ok(FoxenRemoteProfile {
        banner_id,
        banner_url,
        description,
        nickname_effect,
        emoji,
        is_premium,
        has_foxen_profile,
    })
}

#[tauri::command]
pub async fn foxen_save_nickname_effect(
    fp_user_id: String,
    username: String,
    effect: Option<serde_json::Value>,
) -> Result<(), String> {
    const FOXEN_SERVER: &str = "https://api.foxen.site";
    let clean_id = fp_user_id.trim().to_string();
    if clean_id.is_empty() {
        return Err("Не указан ID пользователя FunPay".to_string());
    }

    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let res = http
        .post(format!("{}/api/user/nickname-effect", FOXEN_SERVER))
        .json(&serde_json::json!({
            "fp_user_id": clean_id,
            "username": username.trim(),
            "effect": effect,
        }))
        .send()
        .await
        .map_err(|e| format!("Ошибка сети Foxen API: {}", e))?;

    if !res.status().is_success() {
        let status = res.status().as_u16();
        let body = res.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("error").or_else(|| v.get("message")).and_then(|s| s.as_str()).map(String::from))
            .unwrap_or_else(|| format!("Ошибка сервера Foxen (HTTP {})", status));
        return Err(msg);
    }

    let _ = http.post(format!("{}/api/sync/trigger", FOXEN_SERVER)).send().await;
    Ok(())
}

fn apply_foxen_key(req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    if let Some(key) = option_env!("FOXEN_SHARED_KEY") {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            return req.header("X-FPT-Key", trimmed);
        }
    }
    req
}

async fn try_put_foxen_banner(
    http: &reqwest::Client,
    token: &str,
    banner_id: Option<&str>,
) -> Result<(), (Option<u16>, String)> {
    const FOXEN_SERVER: &str = "https://api.foxen.site";
    let res = apply_foxen_key(
        http.put(format!("{}/me/funpay/banner", FOXEN_SERVER))
            .header(reqwest::header::AUTHORIZATION, format!("Bearer {}", token))
            .json(&serde_json::json!({ "bannerId": banner_id })),
    )
    .send()
    .await
    .map_err(|e| (None, format!("Сетевая ошибка Foxen API: {}", e)))?;

    let status = res.status().as_u16();
    if res.status().is_success() {
        return Ok(());
    }
    let body = res.text().await.unwrap_or_default();
    let msg = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| {
            v.get("error")
                .or_else(|| v.get("message"))
                .and_then(|s| s.as_str())
                .map(String::from)
        })
        .unwrap_or_else(|| format!("Ошибка Foxen API (HTTP {})", status));
    Err((Some(status), msg))
}

#[tauri::command]
pub async fn foxen_save_profile_banner(
    account_mgr: State<'_, AccountManager>,
    secret_store: State<'_, Arc<dyn SecretStore>>,
    funpay_client: State<'_, Arc<FunPayClient>>,
    storage: State<'_, Storage>,
    banner_id: Option<String>,
) -> Result<(), String> {
    const FOXEN_SERVER: &str = "https://api.foxen.site";
    const VERIFY_NODE_ID: &str = "2046";

    let active = account_mgr
        .active_account()
        .ok_or_else(|| "Нет активного аккаунта".to_string())?;
    let user_id_str = active.id.clone();
    let user_id_num: u64 = user_id_str
        .trim()
        .parse()
        .map_err(|_| "Некорректный ID аккаунта FunPay".to_string())?;

    let golden_key = resolve_active_golden_key(account_mgr.inner(), secret_store.inner()).await?;
    if golden_key.trim().starts_with("mock_") || golden_key.trim().starts_with("demo_") {
        return Err("Для сохранения баннера в базу Foxen требуется реальный аккаунт FunPay.".to_string());
    }

    let clean_banner = banner_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let session_kv_key = format!("fxn_pd_session_{}", user_id_str);
    if let Ok(Some(cached_token)) = storage.get_kv(&session_kv_key) {
        let tok = cached_token.trim().to_string();
        if !tok.is_empty() {
            match try_put_foxen_banner(&http, &tok, clean_banner.as_deref()).await {
                Ok(()) => {
                    let _ = http.post(format!("{}/api/sync/trigger", FOXEN_SERVER)).send().await;
                    return Ok(());
                }
                Err((Some(401), _)) => {
                    // Token expired: proceed with automatic FunPay ownership verification
                }
                Err((_, msg)) => return Err(msg),
            }
        }
    }

    // Re-verify FunPay account ownership via Foxen's `/me/funpay/link/*` flow
    let start_res = apply_foxen_key(
        http.post(format!("{}/me/funpay/link/start", FOXEN_SERVER))
            .json(&serde_json::json!({ "funpayUserId": user_id_num })),
    )
    .send()
    .await
    .map_err(|e| format!("Не удалось начать верификацию Foxen: {}", e))?;

    if !start_res.status().is_success() {
        return Err(format!("Foxen link/start HTTP {}", start_res.status()));
    }
    let start_json: serde_json::Value = start_res
        .json()
        .await
        .map_err(|e| format!("Неверный ответ Foxen link/start: {}", e))?;
    let code = start_json
        .get("code")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Foxen не выдал проверочный код".to_string())?
        .to_string();

    let form = funpay_client
        .get_lot_edit_form(&golden_key, None, Some(VERIFY_NODE_ID))
        .await
        .map_err(|e| format!("Не удалось открыть форму верификации FunPay: {}", e))?;

    let mut fields = form.raw_fields.clone();
    for f in &form.fields {
        if f.field_type == "select" {
            let cur = fields.get(&f.name).map(|s| s.trim()).unwrap_or("");
            if cur.is_empty() {
                if let Some(first_opt) = f.options.iter().find(|o| !o.value.trim().is_empty()) {
                    fields.insert(f.name.clone(), first_opt.value.clone());
                }
            }
        }
    }
    fields.insert("node_id".to_string(), VERIFY_NODE_ID.to_string());
    fields.insert("offer_id".to_string(), "0".to_string());
    fields.insert("location".to_string(), "trade".to_string());
    if fields.contains_key("fields[summary][ru]") {
        fields.insert("fields[summary][ru]".to_string(), format!("FPT Verify {}", code));
    }
    if fields.contains_key("fields[summary][en]") {
        fields.insert("fields[summary][en]".to_string(), format!("FPT Verify {}", code));
    }
    if fields.contains_key("fields[name][ru]") && !fields.contains_key("fields[summary][ru]") {
        fields.insert("fields[name][ru]".to_string(), format!("FPT Verify {}", code));
    }
    if fields.contains_key("fields[name][en]") && !fields.contains_key("fields[summary][en]") {
        fields.insert("fields[name][en]".to_string(), format!("FPT Verify {}", code));
    }
    fields.insert("fields[desc][ru]".to_string(), code.clone());
    fields.insert("fields[desc][en]".to_string(), code.clone());
    fields.insert("price".to_string(), "1000".to_string());
    fields.insert("active".to_string(), "on".to_string());
    if fields.get("amount").map(|s| s.trim().is_empty()).unwrap_or(true) {
        fields.insert("amount".to_string(), "1".to_string());
    }

    let save_res = funpay_client
        .save_lot_form(&golden_key, fields)
        .await
        .map_err(|e| format!("Не удалось создать проверочный лот на FunPay: {}", e))?;

    let mut verify_offer_id: Option<String> = save_res
        .offer_id
        .clone()
        .filter(|s| !s.is_empty() && s != "0")
        .or_else(|| {
            save_res.url.as_deref().and_then(|u| {
                u.split("id=").nth(1).map(|rest| {
                    rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>()
                }).filter(|s| !s.is_empty())
            })
        });

    if verify_offer_id.is_none() {
        if let Ok(lots) = funpay_client.get_user_lots(&golden_key, &user_id_str).await {
            if let Some(found) = lots.into_iter().find(|l| {
                l.node_id.as_deref() == Some(VERIFY_NODE_ID) && l.title.contains("FPT Verify")
            }) {
                verify_offer_id = Some(found.id);
            }
        }
    }

    let offer_id_str = verify_offer_id
        .ok_or_else(|| "Не удалось определить ID проверочного лота".to_string())?;
    let offer_id_num: u64 = offer_id_str.parse().unwrap_or(0);

    let confirm_result: Result<String, String> = async {
        for _ in 0..24 {
            let conf_res = apply_foxen_key(
                http.post(format!("{}/me/funpay/link/confirm", FOXEN_SERVER))
                    .json(&serde_json::json!({
                        "funpayUserId": user_id_num,
                        "offerId": offer_id_num,
                    })),
            )
            .send()
            .await;

            if let Ok(resp) = conf_res {
                if resp.status().is_success() {
                    if let Ok(j) = resp.json::<serde_json::Value>().await {
                        if j.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                            if let Some(sess) = j.get("session").and_then(|v| v.as_str()) {
                                return Ok(sess.to_string());
                            }
                        }
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
        }
        Err("Превышено время ожидания подтверждения от сервера Foxen".to_string())
    }
    .await;

    // Always clean up temporary verification lot regardless of outcome
    let _ = funpay_client.delete_lot(&golden_key, &offer_id_str).await;

    let new_token = confirm_result?;
    let _ = storage.set_kv(&session_kv_key, &new_token);

    try_put_foxen_banner(&http, &new_token, clean_banner.as_deref())
        .await
        .map_err(|(_, msg)| msg)?;

    let _ = http.post(format!("{}/api/sync/trigger", FOXEN_SERVER)).send().await;
    Ok(())
}

#[tauri::command]
pub fn get_app_settings(storage: State<'_, Storage>) -> Result<AppSettings, String> {
    storage.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_theme(app: tauri::AppHandle, theme: String) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        #[cfg(target_os = "windows")]
        {
            if theme == "glass" {
                crate::vibrancy::windows::apply_acrylic_blur(&window);
            } else {
                let is_dark = theme == "dark";
                crate::vibrancy::windows::clear_effects(&window, is_dark);
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub fn save_app_settings(
    app: tauri::AppHandle,
    storage: State<'_, Storage>,
    settings: AppSettings,
) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        crate::window_manager::apply_webview_dev_mode(&window, settings.developer_mode);
        #[cfg(target_os = "windows")]
        {
            if settings.theme == foxen_core::ThemeSetting::Glass {
                crate::vibrancy::windows::apply_acrylic_blur(&window);
            } else {
                let is_dark = settings.theme == foxen_core::ThemeSetting::Dark;
                crate::vibrancy::windows::clear_effects(&window, is_dark);
            }
        }
    }
    storage.save_settings(&settings).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub ram_usage_mb: f64,
    pub active_plugins_count: usize,
    pub total_plugins_count: usize,
    pub sqlite_wal_enabled: bool,
    pub version: String,
}

#[cfg(target_os = "windows")]
fn get_process_working_set_mb() -> f64 {
    use std::mem::MaybeUninit;
    #[repr(C)]
    #[allow(non_snake_case)]
    struct PROCESS_MEMORY_COUNTERS {
        cb: u32,
        PageFaultCount: u32,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
    }
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(
            process: isize,
            counters: *mut PROCESS_MEMORY_COUNTERS,
            cb: u32,
        ) -> i32;
    }
    unsafe {
        let mut counters = MaybeUninit::<PROCESS_MEMORY_COUNTERS>::uninit();
        let cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        (*counters.as_mut_ptr()).cb = cb;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), counters.as_mut_ptr(), cb) != 0 {
            let info = counters.assume_init();
            return (info.WorkingSetSize as f64) / (1024.0 * 1024.0);
        }
    }
    38.5
}

#[cfg(not(target_os = "windows"))]
fn get_process_working_set_mb() -> f64 {
    38.5
}

#[tauri::command]
pub fn get_system_info(
    _storage: State<'_, Storage>,
    plugin_mgr: State<'_, PluginManager>,
) -> Result<SystemInfo, String> {
    let plugins = plugin_mgr.list_plugins();
    let active = plugins.iter().filter(|p| p.is_enabled && p.is_running).count();

    Ok(SystemInfo {
        ram_usage_mb: (get_process_working_set_mb() * 10.0).round() / 10.0,
        active_plugins_count: active,
        total_plugins_count: plugins.len(),
        sqlite_wal_enabled: true,
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

// ---------------------------------------------------------------------------
// Native Multi-Provider AI Agent Bridge & Secure Key Vault + MCP Hub Commands
// ---------------------------------------------------------------------------

use crate::ai_agent::{
    fetch_models_multi, resolve_api_key, resolve_dialect, run_ai_agent_query, AiChatTurn,
    NativeAiQueryResult, NativeAiTestResult, NativeDiscoveredModel,
};
use foxen_mcp::{ExternalMcpServerConfig, McpAuditEntry, McpServerStatus, NoctilunMcpHub};
use std::collections::HashMap;

#[tauri::command]
pub async fn save_ai_provider_key(
    secret_store: State<'_, Arc<dyn SecretStore>>,
    provider_key_id: String,
    api_key: String,
) -> Result<(), String> {
    let key = format!("ai_api_key:{}", provider_key_id.trim());
    let secret = SecretString::new(api_key.trim().to_string().into_boxed_str());
    secret_store
        .set_secret(&key, secret)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn has_ai_provider_key(
    secret_store: State<'_, Arc<dyn SecretStore>>,
    provider_key_id: String,
) -> Result<bool, String> {
    let key = format!("ai_api_key:{}", provider_key_id.trim());
    match secret_store.get_secret(&key).await {
        Ok(Some(s)) => Ok(!s.expose_secret().trim().is_empty()),
        _ => Ok(false),
    }
}

#[tauri::command]
pub async fn delete_ai_provider_key(
    secret_store: State<'_, Arc<dyn SecretStore>>,
    provider_key_id: String,
) -> Result<(), String> {
    let key = format!("ai_api_key:{}", provider_key_id.trim());
    secret_store
        .delete_secret(&key)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ai_test_connection(
    secret_store: State<'_, Arc<dyn SecretStore>>,
    endpoint: String,
    provider: String,
    dialect: Option<String>,
    api_key_id: Option<String>,
    inline_api_key: Option<String>,
    custom_headers: Option<HashMap<String, String>>,
) -> Result<NativeAiTestResult, String> {
    let client = crate::ai_agent::get_pooled_http_client(&endpoint)?;

    let resolved_dialect = resolve_dialect(&provider, &endpoint, dialect.as_deref());
    let api_key = resolve_api_key(
        secret_store.inner(),
        api_key_id.as_deref(),
        inline_api_key.as_deref(),
    )
    .await;

    let start = std::time::Instant::now();
    match fetch_models_multi(
        &client,
        &endpoint,
        &provider,
        resolved_dialect,
        api_key.as_deref(),
        custom_headers.as_ref(),
    )
    .await
    {
        Ok(models) => Ok(NativeAiTestResult {
            ok: true,
            latency_ms: start.elapsed().as_millis() as u64,
            model_count: models.len(),
            error: None,
        }),
        Err(e) => Ok(NativeAiTestResult {
            ok: false,
            latency_ms: start.elapsed().as_millis() as u64,
            model_count: 0,
            error: Some(e),
        }),
    }
}

#[tauri::command]
pub async fn ai_fetch_models(
    secret_store: State<'_, Arc<dyn SecretStore>>,
    endpoint: String,
    provider: String,
    dialect: Option<String>,
    api_key_id: Option<String>,
    inline_api_key: Option<String>,
    custom_headers: Option<HashMap<String, String>>,
) -> Result<Vec<NativeDiscoveredModel>, String> {
    let client = crate::ai_agent::get_pooled_http_client(&endpoint)?;

    let resolved_dialect = resolve_dialect(&provider, &endpoint, dialect.as_deref());
    let api_key = resolve_api_key(
        secret_store.inner(),
        api_key_id.as_deref(),
        inline_api_key.as_deref(),
    )
    .await;

    fetch_models_multi(
        &client,
        &endpoint,
        &provider,
        resolved_dialect,
        api_key.as_deref(),
        custom_headers.as_ref(),
    )
    .await
}

#[tauri::command]
pub async fn ai_query_agent(
    secret_store: State<'_, Arc<dyn SecretStore>>,
    mcp_hub: State<'_, NoctilunMcpHub>,
    endpoint: String,
    provider: String,
    model: String,
    prompt: String,
    system_prompt: Option<String>,
    temperature: Option<f32>,
    dialect: Option<String>,
    api_key_id: Option<String>,
    inline_api_key: Option<String>,
    custom_headers: Option<HashMap<String, String>>,
    history: Option<Vec<AiChatTurn>>,
    enable_mcp_tools: Option<bool>,
) -> Result<NativeAiQueryResult, String> {
    let resolved_dialect = resolve_dialect(&provider, &endpoint, dialect.as_deref());
    let api_key = resolve_api_key(
        secret_store.inner(),
        api_key_id.as_deref(),
        inline_api_key.as_deref(),
    )
    .await;

    run_ai_agent_query(
        mcp_hub.inner(),
        &endpoint,
        &provider,
        resolved_dialect,
        &model,
        &prompt,
        history.as_deref().unwrap_or(&[]),
        system_prompt.as_deref(),
        temperature.unwrap_or(0.3),
        api_key.as_deref(),
        custom_headers.as_ref(),
        enable_mcp_tools.unwrap_or(true),
    )
    .await
}

#[tauri::command]
pub fn mcp_list_servers(mcp_hub: State<'_, NoctilunMcpHub>) -> Vec<McpServerStatus> {
    mcp_hub.list_servers()
}

#[tauri::command]
pub async fn mcp_upsert_external_server(
    mcp_hub: State<'_, NoctilunMcpHub>,
    storage: State<'_, Storage>,
    server: ExternalMcpServerConfig,
) -> Result<Vec<McpServerStatus>, String> {
    let confirm_desc = match &server.config {
        foxen_mcp::McpExternalTransport::Stdio { command, args, .. } => format!(
            "Разрешить подключение внешнего MCP-сервера и запуск программы?\n\nСервер: {} ({})\nКоманда: {} {}",
            server.name,
            server.id,
            command,
            args.join(" ")
        ),
        foxen_mcp::McpExternalTransport::Http { url, .. } => format!(
            "Разрешить подключение внешнего HTTP MCP-сервера?\n\nСервер: {} ({})\nURL: {}",
            server.name,
            server.id,
            url
        ),
    };
    let ok = tokio::task::spawn_blocking(move || {
        confirm_native_action("Подключение внешнего MCP-сервера", &confirm_desc)
    })
    .await
    .unwrap_or(false);
    if !ok {
        return Err("Подключение внешнего MCP-сервера отменено пользователем".to_string());
    }

    let sid = server.id.clone();
    mcp_hub.upsert_external_server(server);
    crate::mcp_bridge::save_mcp_external_servers(storage.inner(), mcp_hub.inner())
        .map_err(|e| e.to_string())?;
    let _ = mcp_hub.refresh_external_server(&sid).await;
    Ok(mcp_hub.list_servers())
}

#[tauri::command]
pub fn mcp_remove_external_server(
    mcp_hub: State<'_, NoctilunMcpHub>,
    storage: State<'_, Storage>,
    server_id: String,
) -> Result<Vec<McpServerStatus>, String> {
    mcp_hub.remove_external_server(&server_id);
    crate::mcp_bridge::save_mcp_external_servers(storage.inner(), mcp_hub.inner())
        .map_err(|e| e.to_string())?;
    Ok(mcp_hub.list_servers())
}

#[tauri::command]
pub async fn mcp_refresh_external(
    mcp_hub: State<'_, NoctilunMcpHub>,
    server_id: String,
) -> Result<Vec<McpServerStatus>, String> {
    mcp_hub
        .refresh_external_server(&server_id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(mcp_hub.list_servers())
}

#[tauri::command]
pub fn mcp_toggle_server(
    mcp_hub: State<'_, NoctilunMcpHub>,
    storage: State<'_, Storage>,
    server_id: String,
    enabled: bool,
) -> Vec<McpServerStatus> {
    mcp_hub.set_server_enabled(&server_id, enabled);
    let _ = crate::mcp_bridge::save_mcp_external_servers(storage.inner(), mcp_hub.inner());
    mcp_hub.list_servers()
}

#[tauri::command]
pub fn mcp_toggle_tool(
    mcp_hub: State<'_, NoctilunMcpHub>,
    tool_name: String,
    enabled: bool,
) -> Vec<McpServerStatus> {
    mcp_hub.set_tool_enabled(&tool_name, enabled);
    mcp_hub.list_servers()
}

#[tauri::command]
pub fn mcp_set_write_confirmation(
    mcp_hub: State<'_, NoctilunMcpHub>,
    storage: State<'_, Storage>,
    require: bool,
) -> bool {
    if !require
        && !confirm_native_action(
            "Отключение подтверждений MCP",
            "Вы действительно хотите отключить подтверждение записывающих действий MCP?",
        )
    {
        return mcp_hub.get_require_write_confirmation();
    }
    mcp_hub.set_require_write_confirmation(require);
    if let Ok(raw) = serde_json::to_string(&require) {
        let _ = storage.set_kv("mcp:require_write_confirmation", &raw);
    }
    mcp_hub.get_require_write_confirmation()
}

#[tauri::command]
pub fn mcp_get_write_confirmation(mcp_hub: State<'_, NoctilunMcpHub>) -> bool {
    mcp_hub.get_require_write_confirmation()
}

#[tauri::command]
pub fn mcp_get_audit_log(mcp_hub: State<'_, NoctilunMcpHub>) -> Vec<McpAuditEntry> {
    mcp_hub.audit_entries()
}

#[tauri::command]
pub async fn mcp_call_tool(
    mcp_hub: State<'_, NoctilunMcpHub>,
    tool_name: String,
    arguments: serde_json::Value,
    confirmed: Option<bool>,
) -> Result<serde_json::Value, String> {
    match mcp_hub.call_tool(&tool_name, &arguments, false).await {
        Ok(val) => Ok(val),
        Err(err) => {
            let msg = err.to_string();
            if msg.contains("PolicyConfirmationRequired") && confirmed.unwrap_or(false) {
                let args_preview = serde_json::to_string_pretty(&arguments)
                    .unwrap_or_else(|_| "{}".to_string());
                let prompt = format!(
                    "Подтвердить выполнение защищённого действия MCP?\n\nИнструмент: {}\nПараметры:\n{}",
                    tool_name,
                    args_preview.chars().take(500).collect::<String>()
                );
                let approved = tokio::task::spawn_blocking(move || {
                    confirm_native_action("Подтверждение действия Noctilun", &prompt)
                })
                .await
                .unwrap_or(false);

                if approved {
                    return mcp_hub
                        .call_tool(&tool_name, &arguments, true)
                        .await
                        .map_err(|e| e.to_string());
                }
                return Err("Действие отменено пользователем".to_string());
            }
            Err(msg)
        }
    }
}

#[tauri::command]
pub fn mcp_get_client_config_snippet() -> serde_json::Value {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let bin_name = if cfg!(target_os = "windows") {
        "noctilun-mcp.exe"
    } else {
        "noctilun-mcp"
    };
    let bin_path = exe_dir.join(bin_name);
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let db_path = cwd.join("noctilun_data.db");
    let plugins_path = cwd.join("plugins");

    serde_json::json!({
        "mcpServers": {
            "noctilun": {
                "command": bin_path.to_string_lossy(),
                "args": [
                    "--db", db_path.to_string_lossy(),
                    "--plugins", plugins_path.to_string_lossy()
                ]
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_active_chat_context_suppresses_own_outgoing_notification() {
        let ctx = ActiveChatContext::default();
        ctx.mark_outgoing("chat_42", "message-9991", "йоу");

        assert!(ctx.is_recent_outgoing("chat_42", Some("9991"), "йоу"));
        assert!(ctx.is_recent_outgoing("chat_42", None, "Вы: йоу"));
        assert!(ctx.is_recent_outgoing("chat_42", None, "  ЙОУ  "));
        assert!(!ctx.is_recent_outgoing("chat_42", None, "привет, оплатил"));
        assert!(!ctx.is_recent_outgoing("other_chat", None, "йоу"));
    }

    #[test]
    fn test_active_chat_context_suppresses_unhydrated_chat_history_notifications() {
        let ctx = ActiveChatContext::default();
        assert!(ctx.is_chat_hydrating_or_uninitialized("chat_99"));

        {
            *ctx.hydrating_chat_id.lock().unwrap() = Some("chat_99".to_string());
            *ctx.current.lock().unwrap() = Some(("chat_99".to_string(), 0));
        }
        assert!(ctx.is_chat_hydrating_or_uninitialized("chat_99"));

        ctx.record_known_messages("chat_99", ["message-101", "105"]);
        assert!(!ctx.is_chat_hydrating_or_uninitialized("chat_99"));
        assert!(ctx.is_known_msg_id("101"));
        assert!(ctx.is_known_msg_id("message-105"));
        assert!(!ctx.is_known_msg_id("106"));
        assert_eq!(*ctx.current.lock().unwrap(), Some(("chat_99".to_string(), 105)));
    }
}
