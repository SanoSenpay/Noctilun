use crate::manifest::PluginManifest;
use crate::net_proxy::{NetProxy, ProxyFetchRequest};
use crate::permissions::PermissionGuard;
use crate::sanitize::{sanitize_svg, sanitize_theme_tokens};
use crate::{HostApi, PluginLogEntry, PluginOverlayState};
use anyhow::{anyhow, Result};
use rquickjs::{Context, Ctx, Exception, Function, Object, Runtime};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_PLUGIN_MEMORY_BYTES: usize = 64 * 1024 * 1024;
const MAX_PLUGIN_STACK_BYTES: usize = 1024 * 1024;
const MAX_LOG_ENTRIES: usize = 200;
pub const DEFAULT_CPU_BUDGET_MS: u64 = 500;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SandboxUiState {
    pub sidebar_label: Option<String>,
    pub sidebar_icon_svg: Option<String>,
    pub sidebar_badge: Option<String>,
    pub sidebar_badge_color: Option<String>,
    pub custom_page: Option<String>,
    pub overlay: Option<PluginOverlayState>,
    pub theme_tokens: Option<HashMap<String, String>>,
}

fn push_log_entry(
    logs: &Mutex<VecDeque<PluginLogEntry>>,
    host: &Arc<dyn HostApi>,
    plugin_id: &str,
    level: &str,
    message: &str,
) {
    {
        let mut guard = logs.lock().unwrap();
        if guard.len() >= MAX_LOG_ENTRIES {
            guard.pop_front();
        }
        guard.push_back(PluginLogEntry {
            timestamp_ms: now_epoch_ms(),
            level: level.to_string(),
            message: message.to_string(),
        });
    }
    let _ = block_on_host_future(host.emit_plugin_log(plugin_id, level, message));
}

fn resolve_safe_svg_from_dir(plugin_dir: Option<&Path>, raw_or_path: &str) -> Result<String> {
    let trimmed = raw_or_path.trim();
    if trimmed.to_ascii_lowercase().starts_with("<svg") {
        return sanitize_svg(trimmed);
    }
    let dir = plugin_dir.ok_or_else(|| anyhow!("Plugin directory unavailable for icon path"))?;
    let canon_dir = std::fs::canonicalize(dir)?;
    let target = std::fs::canonicalize(dir.join(trimmed))?;
    if !target.starts_with(&canon_dir) {
        anyhow::bail!("Icon path escapes plugin directory");
    }
    let svg_raw = std::fs::read_to_string(target)?;
    sanitize_svg(&svg_raw)
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Cooperative CPU Watchdog state shared with QuickJS interrupt handler.
#[derive(Debug)]
struct WatchdogState {
    deadline_ms: AtomicU64,
    budget_ms: u64,
    tripped: AtomicBool,
}

impl WatchdogState {
    fn new(budget_ms: u64) -> Self {
        Self {
            deadline_ms: AtomicU64::new(0),
            budget_ms,
            tripped: AtomicBool::new(false),
        }
    }

    fn arm(&self) {
        self.tripped.store(false, Ordering::SeqCst);
        let deadline = now_epoch_ms().saturating_add(self.budget_ms);
        self.deadline_ms.store(deadline, Ordering::SeqCst);
    }

    fn disarm(&self) {
        self.deadline_ms.store(0, Ordering::SeqCst);
    }

    fn should_interrupt(&self) -> bool {
        let deadline = self.deadline_ms.load(Ordering::Relaxed);
        if deadline > 0 && now_epoch_ms() > deadline {
            self.tripped.store(true, Ordering::SeqCst);
            true
        } else {
            false
        }
    }
}

struct WatchdogGuard<'a>(&'a WatchdogState);

impl<'a> WatchdogGuard<'a> {
    fn arm(state: &'a WatchdogState) -> Self {
        state.arm();
        Self(state)
    }
}

impl Drop for WatchdogGuard<'_> {
    fn drop(&mut self) {
        self.0.disarm();
    }
}

/// Temporarily pauses CPU budget countdown while the Rust host performs blocking I/O.
struct WatchdogPause<'a>(&'a WatchdogState);

impl<'a> WatchdogPause<'a> {
    fn pause(state: &'a WatchdogState) -> Self {
        state.disarm();
        Self(state)
    }
}

impl Drop for WatchdogPause<'_> {
    fn drop(&mut self) {
        // Give a fresh budget slice once control returns to JS
        let deadline = now_epoch_ms().saturating_add(self.0.budget_ms);
        self.0.deadline_ms.store(deadline, Ordering::SeqCst);
    }
}

pub struct PluginSandbox {
    manifest: PluginManifest,
    plugin_dir: Option<PathBuf>,
    guard: PermissionGuard,
    host: Arc<dyn HostApi>,
    net_proxy: Arc<NetProxy>,
    watchdog: Arc<WatchdogState>,
    latest_settings_schema: Arc<Mutex<Option<String>>>,
    ui_state: Arc<Mutex<SandboxUiState>>,
    logs: Arc<Mutex<VecDeque<PluginLogEntry>>>,
    _runtime: Runtime,
    context: Context,
}

fn block_on_host_future<F, R>(future: F) -> R
where
    F: Future<Output = R>,
{
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        tokio::task::block_in_place(|| handle.block_on(future))
    } else {
        tokio::runtime::Runtime::new()
            .expect("Failed to initialize runtime")
            .block_on(future)
    }
}

impl PluginSandbox {
    pub fn new(manifest: PluginManifest, host: Arc<dyn HostApi>) -> Result<Self> {
        Self::new_with_permissions(manifest, None, host)
    }

    pub fn new_with_permissions(
        manifest: PluginManifest,
        granted: Option<HashSet<String>>,
        host: Arc<dyn HostApi>,
    ) -> Result<Self> {
        Self::new_with_budget(manifest, granted, host, DEFAULT_CPU_BUDGET_MS)
    }

    pub fn new_with_budget(
        manifest: PluginManifest,
        granted: Option<HashSet<String>>,
        host: Arc<dyn HostApi>,
        cpu_budget_ms: u64,
    ) -> Result<Self> {
        Self::new_with_dir(manifest, None, granted, host, cpu_budget_ms)
    }

    pub fn new_with_dir(
        manifest: PluginManifest,
        plugin_dir: Option<PathBuf>,
        granted: Option<HashSet<String>>,
        host: Arc<dyn HostApi>,
        cpu_budget_ms: u64,
    ) -> Result<Self> {
        let runtime = Runtime::new()?;
        runtime.set_memory_limit(MAX_PLUGIN_MEMORY_BYTES);
        runtime.set_max_stack_size(MAX_PLUGIN_STACK_BYTES);

        let watchdog = Arc::new(WatchdogState::new(cpu_budget_ms));
        let wd_clone = watchdog.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || wd_clone.should_interrupt())));

        let context = Context::full(&runtime)?;
        let guard = PermissionGuard::new(manifest.clone(), granted);

        let mut initial_ui = SandboxUiState::default();
        if let Some(ref custom_page) = manifest.ui.custom_page {
            if !custom_page.trim().is_empty() && guard.has_permission("ui.custom_page") {
                initial_ui.custom_page = Some(custom_page.clone());
            }
        }
        if let Some(ref sb) = manifest.ui.sidebar {
            if guard.has_permission("ui.sidebar") || guard.has_permission("ui.custom_page") {
                initial_ui.sidebar_label = Some(sb.label.clone());
                initial_ui.sidebar_badge_color = sb.badge_color.clone();
                if let Some(ref icon_ref) = sb.icon {
                    if let Ok(svg) = resolve_safe_svg_from_dir(plugin_dir.as_deref(), icon_ref) {
                        initial_ui.sidebar_icon_svg = Some(svg);
                    }
                }
            }
        }
        if let Some(ref theme) = manifest.ui.theme {
            if guard.has_permission("ui.theme") {
                if let Ok(clean) = sanitize_theme_tokens(theme) {
                    initial_ui.theme_tokens = Some(clean);
                }
            }
        }

        let sandbox = Self {
            manifest,
            plugin_dir,
            guard,
            host,
            net_proxy: Arc::new(NetProxy::new()),
            watchdog,
            latest_settings_schema: Arc::new(Mutex::new(None)),
            ui_state: Arc::new(Mutex::new(initial_ui)),
            logs: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_LOG_ENTRIES))),
            _runtime: runtime,
            context,
        };

        sandbox.inject_bindings()?;
        Ok(sandbox)
    }

    pub fn was_watchdog_tripped(&self) -> bool {
        self.watchdog.tripped.load(Ordering::SeqCst)
    }

    pub fn live_settings_schema(&self) -> Option<String> {
        self.latest_settings_schema.lock().unwrap().clone()
    }

    pub fn ui_state(&self) -> SandboxUiState {
        self.ui_state.lock().unwrap().clone()
    }

    pub fn logs_snapshot(&self) -> Vec<PluginLogEntry> {
        self.logs.lock().unwrap().iter().cloned().collect()
    }

    pub fn record_host_error(&self, message: &str) {
        push_log_entry(&self.logs, &self.host, &self.manifest.id, "error", message);
    }

    fn inject_bindings(&self) -> Result<()> {
        let manifest = self.manifest.clone();
        let plugin_dir = self.plugin_dir.clone();
        let guard = self.guard.clone();
        let host = self.host.clone();
        let net_proxy = self.net_proxy.clone();
        let watchdog = self.watchdog.clone();
        let schema_slot = self.latest_settings_schema.clone();
        let ui_state = self.ui_state.clone();
        let logs = self.logs.clone();
        let plugin_id = manifest.id.clone();

        self.context.with(|ctx| -> Result<()> {
            let globals = ctx.globals();
            let foxen = Object::new(ctx.clone())?;

            // 1. Logging + DevTools Ring Buffer
            let pid_log = plugin_id.clone();
            let h_log = host.clone();
            let wd_log = watchdog.clone();
            let logs_info = logs.clone();
            let log_fn = Function::new(ctx.clone(), move |msg: String| {
                tracing::info!(target: "plugin", "[{}] {}", pid_log, msg);
                let _pause = WatchdogPause::pause(&wd_log);
                push_log_entry(&logs_info, &h_log, &pid_log, "info", &msg);
            })?;
            foxen.set("log", log_fn)?;

            let pid_err = plugin_id.clone();
            let h_err = host.clone();
            let wd_err = watchdog.clone();
            let logs_err = logs.clone();
            let error_fn = Function::new(ctx.clone(), move |msg: String| {
                tracing::error!(target: "plugin", "[{}] {}", pid_err, msg);
                let _pause = WatchdogPause::pause(&wd_err);
                push_log_entry(&logs_err, &h_err, &pid_err, "error", &msg);
            })?;
            foxen.set("error", error_fn)?;

            // 2. Storage API (requires "storage" permission)
            let storage = Object::new(ctx.clone())?;
            let guard_sg = guard.clone();
            let p_id = manifest.id.clone();
            let h_storage_get = host.clone();
            let wd_sg = watchdog.clone();
            let storage_get = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, key: String| -> rquickjs::Result<Option<String>> {
                    if let Err(e) = guard_sg.require("storage") {
                        return Err(Exception::throw_message(&ctx, &e.to_string()));
                    }
                    let _pause = WatchdogPause::pause(&wd_sg);
                    let res = block_on_host_future(h_storage_get.storage_get(&p_id, &key));
                    match res {
                        Ok(opt) => Ok(opt),
                        Err(e) => Err(Exception::throw_message(&ctx, &e.to_string())),
                    }
                },
            )?;
            storage.set("get", storage_get)?;

            let guard_ss = guard.clone();
            let p_id_set = manifest.id.clone();
            let h_storage_set = host.clone();
            let wd_ss = watchdog.clone();
            let storage_set = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, key: String, val: String| -> rquickjs::Result<()> {
                    if let Err(e) = guard_ss.require("storage") {
                        return Err(Exception::throw_message(&ctx, &e.to_string()));
                    }
                    let _pause = WatchdogPause::pause(&wd_ss);
                    let res = block_on_host_future(h_storage_set.storage_set(&p_id_set, &key, &val));
                    match res {
                        Ok(_) => Ok(()),
                        Err(e) => Err(Exception::throw_message(&ctx, &e.to_string())),
                    }
                },
            )?;
            storage.set("set", storage_set)?;
            foxen.set("storage", storage)?;

            // 3. Notification API (requires "notifications" permission)
            let guard_notif = guard.clone();
            let h_notif = host.clone();
            let wd_notif = watchdog.clone();
            let show_notification = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, title: String, body: String| -> rquickjs::Result<()> {
                    if let Err(e) = guard_notif.require("notifications") {
                        return Err(Exception::throw_message(&ctx, &e.to_string()));
                    }
                    let _pause = WatchdogPause::pause(&wd_notif);
                    let res = block_on_host_future(h_notif.show_notification(&title, &body));
                    match res {
                        Ok(_) => Ok(()),
                        Err(e) => Err(Exception::throw_message(&ctx, &e.to_string())),
                    }
                },
            )?;
            foxen.set("showNotification", show_notification)?;

            // 4. Chat API (requires "chat.send" permission)
            let guard_chat = guard.clone();
            let h_chat = host.clone();
            let wd_chat = watchdog.clone();
            let send_chat = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, chat_id: String, text: String| -> rquickjs::Result<()> {
                    if let Err(e) = guard_chat.require("chat.send") {
                        return Err(Exception::throw_message(&ctx, &e.to_string()));
                    }
                    let _pause = WatchdogPause::pause(&wd_chat);
                    let res = block_on_host_future(h_chat.send_chat_message(&chat_id, &text));
                    match res {
                        Ok(_) => Ok(()),
                        Err(e) => Err(Exception::throw_message(&ctx, &e.to_string())),
                    }
                },
            )?;
            foxen.set("sendChatMessage", send_chat.clone())?;

            let chat = Object::new(ctx.clone())?;
            chat.set("send", send_chat)?;
            foxen.set("chat", chat)?;

            // 5. Settings API
            let settings = Object::new(ctx.clone())?;
            let p_id_settings = manifest.id.clone();
            let h_settings_get = host.clone();
            let wd_set_g = watchdog.clone();
            let settings_get = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, key: String| -> rquickjs::Result<Option<String>> {
                    let storage_key = format!("settings:{}", key);
                    let _pause = WatchdogPause::pause(&wd_set_g);
                    let res = block_on_host_future(h_settings_get.storage_get(&p_id_settings, &storage_key));
                    match res {
                        Ok(opt) => Ok(opt),
                        Err(e) => Err(Exception::throw_message(&ctx, &e.to_string())),
                    }
                },
            )?;
            settings.set("get", settings_get)?;

            let p_id_settings_set = manifest.id.clone();
            let h_settings_set = host.clone();
            let wd_set_s = watchdog.clone();
            let settings_set = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, key: String, val: String| -> rquickjs::Result<()> {
                    let storage_key = format!("settings:{}", key);
                    let _pause = WatchdogPause::pause(&wd_set_s);
                    let res = block_on_host_future(h_settings_set.storage_set(&p_id_settings_set, &storage_key, &val));
                    match res {
                        Ok(_) => Ok(()),
                        Err(e) => Err(Exception::throw_message(&ctx, &e.to_string())),
                    }
                },
            )?;
            settings.set("set", settings_set)?;
            foxen.set("settings", settings)?;

            // 6. UI, Toast & Live Schema Commit API
            let ui = Object::new(ctx.clone())?;
            let h_toast = host.clone();
            let wd_toast = watchdog.clone();
            let toast_fn = Function::new(
                ctx.clone(),
                move |_ctx: Ctx<'_>, msg: String| -> rquickjs::Result<()> {
                    let _pause = WatchdogPause::pause(&wd_toast);
                    let _ = block_on_host_future(h_toast.show_notification("Noctilun", &msg));
                    Ok(())
                },
            )?;
            ui.set("toast", toast_fn)?;

            let pid_ui = manifest.id.clone();
            let h_ui = host.clone();
            let wd_ui = watchdog.clone();
            let commit_schema_fn = Function::new(
                ctx.clone(),
                move |_ctx: Ctx<'_>, schema_json: String| -> rquickjs::Result<()> {
                    *schema_slot.lock().unwrap() = Some(schema_json.clone());
                    let _pause = WatchdogPause::pause(&wd_ui);
                    let _ = block_on_host_future(h_ui.emit_plugin_ui_update(&pid_ui, &schema_json));
                    Ok(())
                },
            )?;
            ui.set("_commitSettingsSchema", commit_schema_fn)?;

            // Custom Page, Sidebar, Overlay & Theme bindings (Stage 3)
            #[derive(Deserialize)]
            struct CustomPagePayload {
                title: Option<String>,
                subtitle: Option<String>,
                page: Option<String>,
                sidebar: Option<CustomSidebarOpts>,
                overlay: Option<CustomOverlayOpts>,
            }
            #[derive(Deserialize)]
            struct CustomSidebarOpts {
                label: Option<String>,
                icon: Option<String>,
                badge: Option<String>,
                #[serde(alias = "badgeColor")]
                badge_color: Option<String>,
            }
            #[derive(Deserialize)]
            struct CustomOverlayOpts {
                title: Option<String>,
                page: Option<String>,
                html: Option<String>,
                width: Option<u32>,
                height: Option<u32>,
                visible: Option<bool>,
            }

            let pid_cp = manifest.id.clone();
            let pdir_cp = plugin_dir.clone();
            let guard_cp = guard.clone();
            let ui_cp = ui_state.clone();
            let h_cp = host.clone();
            let wd_cp = watchdog.clone();
            let reg_custom_fn = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, json_str: String| -> rquickjs::Result<()> {
                    let payload: CustomPagePayload = serde_json::from_str(&json_str)
                        .map_err(|e| Exception::throw_message(&ctx, &format!("Invalid custom page config: {}", e)))?;

                    if let Some(ref p) = payload.page {
                        if let Err(e) = guard_cp.require("ui.custom_page") {
                            return Err(Exception::throw_message(&ctx, &e.to_string()));
                        }
                        if p.contains("..") || p.starts_with('/') || p.starts_with('\\') || p.contains(':') {
                            return Err(Exception::throw_message(&ctx, "Invalid custom page path"));
                        }
                    }

                    if payload.sidebar.is_some()
                        && !guard_cp.has_permission("ui.sidebar")
                        && !guard_cp.has_permission("ui.custom_page")
                    {
                        return Err(Exception::throw_message(&ctx, "PermissionDenied: ui.sidebar"));
                    }

                    if payload.overlay.is_some()
                        && !guard_cp.has_permission("ui.overlay")
                        && !guard_cp.has_permission("app.floating_overlay")
                    {
                        return Err(Exception::throw_message(&ctx, "PermissionDenied: ui.overlay"));
                    }

                    {
                        let mut st = ui_cp.lock().unwrap();
                        if let Some(p) = payload.page {
                            st.custom_page = Some(p);
                        }
                        let _ = (payload.title, payload.subtitle);
                        if let Some(sb) = payload.sidebar {
                            if let Some(lbl) = sb.label {
                                st.sidebar_label = Some(lbl);
                            }
                            if let Some(badge) = sb.badge {
                                st.sidebar_badge = if badge.is_empty() { None } else { Some(badge) };
                            }
                            if let Some(col) = sb.badge_color {
                                st.sidebar_badge_color = if col.is_empty() { None } else { Some(col) };
                            }
                            if let Some(icon_raw) = sb.icon {
                                match resolve_safe_svg_from_dir(pdir_cp.as_deref(), &icon_raw) {
                                    Ok(clean_svg) => st.sidebar_icon_svg = Some(clean_svg),
                                    Err(e) => return Err(Exception::throw_message(&ctx, &e.to_string())),
                                }
                            }
                        }
                        if let Some(ov) = payload.overlay {
                            st.overlay = Some(PluginOverlayState {
                                plugin_id: pid_cp.clone(),
                                title: ov.title.unwrap_or_else(|| "Оверлей плагина".to_string()),
                                page: ov.page,
                                html: ov.html,
                                width: ov.width.unwrap_or(380).clamp(240, 960),
                                height: ov.height.unwrap_or(240).clamp(140, 720),
                                visible: ov.visible.unwrap_or(true),
                            });
                        }
                    }

                    let _pause = WatchdogPause::pause(&wd_cp);
                    let _ = block_on_host_future(h_cp.emit_plugin_state_changed(&pid_cp));
                    Ok(())
                },
            )?;
            ui.set("_registerCustomPage", reg_custom_fn)?;

            let pid_sb = manifest.id.clone();
            let guard_sb = guard.clone();
            let ui_sb = ui_state.clone();
            let h_sb = host.clone();
            let wd_sb = watchdog.clone();
            let set_badge_fn = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, text: String, color: String| -> rquickjs::Result<()> {
                    if !guard_sb.has_permission("ui.sidebar") && !guard_sb.has_permission("ui.custom_page") {
                        return Err(Exception::throw_message(&ctx, "PermissionDenied: ui.sidebar"));
                    }
                    {
                        let mut st = ui_sb.lock().unwrap();
                        st.sidebar_badge = if text.trim().is_empty() { None } else { Some(text) };
                        if !color.trim().is_empty() {
                            st.sidebar_badge_color = Some(color);
                        }
                    }
                    let _pause = WatchdogPause::pause(&wd_sb);
                    let _ = block_on_host_future(h_sb.emit_plugin_state_changed(&pid_sb));
                    Ok(())
                },
            )?;
            ui.set("_setSidebarBadge", set_badge_fn)?;

            let pid_msg = manifest.id.clone();
            let guard_msg = guard.clone();
            let h_msg = host.clone();
            let wd_msg = watchdog.clone();
            let send_custom_msg_fn = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, payload_json: String| -> rquickjs::Result<()> {
                    if let Err(e) = guard_msg.require("ui.custom_page") {
                        return Err(Exception::throw_message(&ctx, &e.to_string()));
                    }
                    let _pause = WatchdogPause::pause(&wd_msg);
                    let _ = block_on_host_future(h_msg.emit_plugin_custom_message(&pid_msg, &payload_json));
                    Ok(())
                },
            )?;
            ui.set("_sendCustomMessage", send_custom_msg_fn)?;

            let pid_ov = manifest.id.clone();
            let guard_ov = guard.clone();
            let ui_ov = ui_state.clone();
            let h_ov = host.clone();
            let wd_ov = watchdog.clone();
            let set_overlay_fn = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, json_str: String| -> rquickjs::Result<()> {
                    if !guard_ov.has_permission("ui.overlay") && !guard_ov.has_permission("app.floating_overlay") {
                        return Err(Exception::throw_message(&ctx, "PermissionDenied: ui.overlay"));
                    }
                    if json_str.trim().is_empty() {
                        ui_ov.lock().unwrap().overlay = None;
                    } else {
                        let ov: CustomOverlayOpts = serde_json::from_str(&json_str)
                            .map_err(|e| Exception::throw_message(&ctx, &format!("Invalid overlay config: {}", e)))?;
                        if let Some(ref p) = ov.page {
                            if p.contains("..") || p.starts_with('/') || p.starts_with('\\') || p.contains(':') {
                                return Err(Exception::throw_message(&ctx, "Invalid overlay page path"));
                            }
                        }
                        ui_ov.lock().unwrap().overlay = Some(PluginOverlayState {
                            plugin_id: pid_ov.clone(),
                            title: ov.title.unwrap_or_else(|| "Оверлей плагина".to_string()),
                            page: ov.page,
                            html: ov.html,
                            width: ov.width.unwrap_or(380).clamp(240, 960),
                            height: ov.height.unwrap_or(240).clamp(140, 720),
                            visible: ov.visible.unwrap_or(true),
                        });
                    }
                    let _pause = WatchdogPause::pause(&wd_ov);
                    let _ = block_on_host_future(h_ov.emit_plugin_state_changed(&pid_ov));
                    Ok(())
                },
            )?;
            ui.set("_setOverlay", set_overlay_fn)?;

            let pid_th = manifest.id.clone();
            let guard_th = guard.clone();
            let ui_th = ui_state.clone();
            let h_th = host.clone();
            let wd_th = watchdog.clone();
            let set_theme_fn = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, json_str: String| -> rquickjs::Result<()> {
                    if let Err(e) = guard_th.require("ui.theme") {
                        return Err(Exception::throw_message(&ctx, &e.to_string()));
                    }
                    if json_str.trim().is_empty() {
                        ui_th.lock().unwrap().theme_tokens = None;
                    } else {
                        let raw: HashMap<String, String> = serde_json::from_str(&json_str)
                            .map_err(|e| Exception::throw_message(&ctx, &format!("Invalid theme tokens: {}", e)))?;
                        let clean = sanitize_theme_tokens(&raw)
                            .map_err(|e| Exception::throw_message(&ctx, &e.to_string()))?;
                        ui_th.lock().unwrap().theme_tokens = Some(clean);
                    }
                    let _pause = WatchdogPause::pause(&wd_th);
                    let _ = block_on_host_future(h_th.emit_plugin_state_changed(&pid_th));
                    Ok(())
                },
            )?;
            ui.set("_setTheme", set_theme_fn)?;

            foxen.set("ui", ui)?;

            // 7. Anti-SSRF Network Proxy API
            let net = Object::new(ctx.clone())?;
            let guard_net = guard.clone();
            let proxy_ref = net_proxy.clone();
            let wd_net = watchdog.clone();
            let net_fetch_raw = Function::new(
                ctx.clone(),
                move |ctx: Ctx<'_>, req_json: String| -> rquickjs::Result<String> {
                    let req: ProxyFetchRequest = serde_json::from_str(&req_json)
                        .map_err(|e| Exception::throw_message(&ctx, &format!("Invalid fetch request: {}", e)))?;
                    let _pause = WatchdogPause::pause(&wd_net);
                    let res = block_on_host_future(proxy_ref.fetch(&guard_net, req));
                    match res {
                        Ok(resp) => serde_json::to_string(&resp)
                            .map_err(|e| Exception::throw_message(&ctx, &e.to_string())),
                        Err(e) => Err(Exception::throw_message(&ctx, &e.to_string())),
                    }
                },
            )?;
            net.set("_fetchRaw", net_fetch_raw)?;
            foxen.set("net", net)?;

            // 8. Permission check helper
            let permissions_obj = Object::new(ctx.clone())?;
            let guard_perm = guard.clone();
            let has_perm_fn = Function::new(
                ctx.clone(),
                move |_ctx: Ctx<'_>, perm: String| -> rquickjs::Result<bool> {
                    Ok(guard_perm.has_permission(&perm))
                },
            )?;
            permissions_obj.set("has", has_perm_fn)?;
            foxen.set("permissions", permissions_obj)?;

            // Inject both 'noc' and 'foxen' into globals
            globals.set("foxen", foxen.clone())?;
            globals.set("noc", foxen)?;

            // Load built-in event & Create.* UI constructor SDK
            ctx.eval::<(), _>(include_str!("create_sdk.js"))?;

            Ok(())
        })?;

        Ok(())
    }

    /// Dispatch an incoming host event (e.g. "chat.message") to the plugin sandbox safely (no JS eval interpolation).
    pub fn dispatch_event(&self, event_name: &str, payload_json: &str) -> Result<()> {
        let _wd = WatchdogGuard::arm(&self.watchdog);
        let res = self.context.with(|ctx| {
            let globals = ctx.globals();
            let noc: Object = globals
                .get("noc")
                .map_err(|e| anyhow!("Missing noc global: {:?}", e))?;
            let emit_raw: Function = noc
                .get("_emitRaw")
                .map_err(|e| anyhow!("Missing noc._emitRaw: {:?}", e))?;
            emit_raw
                .call::<_, ()>((event_name, payload_json))
                .map_err(|e| anyhow!("Dispatch error: {:?}", e))?;
            Ok(())
        });
        if self.was_watchdog_tripped() {
            let msg = format!(
                "PluginWatchdogTimeout: CPU execution exceeded {}ms budget during '{}'",
                self.watchdog.budget_ms, event_name
            );
            push_log_entry(&self.logs, &self.host, &self.manifest.id, "error", &msg);
            return Err(anyhow!(msg));
        }
        res
    }

    /// Dispatch a live UI interaction event into `noc.ui._handleUiEventRaw` and return updated schema JSON.
    pub fn dispatch_ui_event(&self, event_json: &str) -> Result<Option<String>> {
        let _wd = WatchdogGuard::arm(&self.watchdog);
        let res = self.context.with(|ctx| {
            let globals = ctx.globals();
            let noc: Object = globals
                .get("noc")
                .map_err(|e| anyhow!("Missing noc global: {:?}", e))?;
            let ui: Object = noc
                .get("ui")
                .map_err(|e| anyhow!("Missing noc.ui: {:?}", e))?;
            let handler: Function = ui
                .get("_handleUiEventRaw")
                .map_err(|e| anyhow!("Missing noc.ui._handleUiEventRaw: {:?}", e))?;
            let out: Option<String> = handler
                .call((event_json,))
                .map_err(|e| anyhow!("UI Event error: {:?}", e))?;
            Ok(out)
        });
        if self.was_watchdog_tripped() {
            let msg = format!(
                "PluginWatchdogTimeout: UI event handler exceeded {}ms CPU budget",
                self.watchdog.budget_ms
            );
            push_log_entry(&self.logs, &self.host, &self.manifest.id, "error", &msg);
            return Err(anyhow!(msg));
        }
        res
    }

    /// Dispatch a message from the isolated `<iframe>` custom page into `noc.ui._dispatchCustomMessageRaw`.
    pub fn dispatch_custom_message(&self, payload_json: &str) -> Result<Option<String>> {
        let _wd = WatchdogGuard::arm(&self.watchdog);
        let res = self.context.with(|ctx| {
            let globals = ctx.globals();
            let noc: Object = globals
                .get("noc")
                .map_err(|e| anyhow!("Missing noc global: {:?}", e))?;
            let ui: Object = noc
                .get("ui")
                .map_err(|e| anyhow!("Missing noc.ui: {:?}", e))?;
            let handler: Function = ui
                .get("_dispatchCustomMessageRaw")
                .map_err(|e| anyhow!("Missing noc.ui._dispatchCustomMessageRaw: {:?}", e))?;
            let out: Option<String> = handler
                .call((payload_json,))
                .map_err(|e| anyhow!("Custom message error: {:?}", e))?;
            Ok(out)
        });
        if self.was_watchdog_tripped() {
            let msg = format!(
                "PluginWatchdogTimeout: Custom page RPC handler exceeded {}ms CPU budget",
                self.watchdog.budget_ms
            );
            push_log_entry(&self.logs, &self.host, &self.manifest.id, "error", &msg);
            return Err(anyhow!(msg));
        }
        res
    }

    /// Execute a JavaScript code snippet inside the sandbox.
    pub fn eval<T: for<'js> rquickjs::FromJs<'js>>(&self, script: &str) -> Result<T> {
        let _wd = WatchdogGuard::arm(&self.watchdog);
        let res = self.context.with(|ctx| {
            let val = ctx
                .eval(script)
                .map_err(|e| anyhow!("QuickJS Eval Error: {:?}", e))?;
            Ok(val)
        });
        if self.was_watchdog_tripped() {
            return Err(anyhow!(
                "PluginWatchdogTimeout: eval exceeded {}ms CPU budget",
                self.watchdog.budget_ms
            ));
        }
        res
    }

    /// Run the entry script of the plugin.
    pub fn run_entry(&self, code: &str) -> Result<()> {
        let _wd = WatchdogGuard::arm(&self.watchdog);
        let res = self.context.with(|ctx| {
            ctx.eval::<(), _>(code)
                .map_err(|e| anyhow!("Plugin Runtime Error: {:?}", e))?;
            Ok(())
        });
        if self.was_watchdog_tripped() {
            return Err(anyhow!(
                "PluginWatchdogTimeout: startup script exceeded {}ms CPU budget",
                self.watchdog.budget_ms
            ));
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MockHost {
        sent_messages: Mutex<Vec<(String, String)>>,
        ui_updates: Mutex<Vec<(String, String)>>,
    }

    #[async_trait]
    impl HostApi for MockHost {
        async fn send_chat_message(&self, chat_id: &str, text: &str) -> anyhow::Result<()> {
            self.sent_messages
                .lock()
                .unwrap()
                .push((chat_id.to_string(), text.to_string()));
            Ok(())
        }

        async fn show_notification(&self, _title: &str, _body: &str) -> anyhow::Result<()> {
            Ok(())
        }

        async fn storage_get(&self, _plugin_id: &str, _key: &str) -> anyhow::Result<Option<String>> {
            Ok(Some("mock_val".to_string()))
        }

        async fn storage_set(&self, _plugin_id: &str, _key: &str, _value: &str) -> anyhow::Result<()> {
            Ok(())
        }

        async fn register_shortcut(&self, _shortcut: &str) -> anyhow::Result<()> {
            Ok(())
        }

        async fn emit_plugin_ui_update(
            &self,
            plugin_id: &str,
            schema_json: &str,
        ) -> anyhow::Result<()> {
            self.ui_updates
                .lock()
                .unwrap()
                .push((plugin_id.to_string(), schema_json.to_string()));
            Ok(())
        }
    }

    #[test]
    fn test_sandbox_eval_math() {
        let manifest = PluginManifest {
            id: "com.test.math".to_string(),
            name: "Math Test".to_string(),
            version: "1.0.0".to_string(),
            entry: "main.js".to_string(),
            ..Default::default()
        };

        let host = Arc::new(MockHost::default());
        let sandbox = PluginSandbox::new(manifest, host).unwrap();
        let val: i32 = sandbox.eval("10 + 25").unwrap();
        assert_eq!(val, 35);
    }

    #[test]
    fn test_sandbox_permission_denial() {
        let manifest = PluginManifest {
            id: "com.test.restricted".to_string(),
            name: "Restricted".to_string(),
            version: "1.0.0".to_string(),
            entry: "main.js".to_string(),
            ..Default::default()
        };

        let host = Arc::new(MockHost::default());
        let sandbox = PluginSandbox::new(manifest, host).unwrap();

        let result = sandbox.run_entry("foxen.sendChatMessage('123', 'hello');");
        assert!(result.is_err());

        let net_res = sandbox.run_entry("noc.net.fetch('https://127.0.0.1/secret');");
        assert!(net_res.is_err());
        let fp_res = sandbox.run_entry("noc.net.fetch('https://funpay.com/chat/');");
        assert!(fp_res.is_err());
    }

    #[test]
    fn test_sandbox_cpu_watchdog_interrupts_infinite_loop() {
        let manifest = PluginManifest {
            id: "com.test.watchdog".to_string(),
            name: "Watchdog".to_string(),
            version: "1.0.0".to_string(),
            entry: "main.js".to_string(),
            ..Default::default()
        };

        let host = Arc::new(MockHost::default());
        let sandbox = PluginSandbox::new_with_budget(manifest, None, host, 80).unwrap();

        let start = std::time::Instant::now();
        let res = sandbox.run_entry("while (true) {}");
        let elapsed = start.elapsed();

        assert!(res.is_err());
        assert!(sandbox.was_watchdog_tripped());
        assert!(res.unwrap_err().to_string().contains("PluginWatchdogTimeout"));
        assert!(elapsed.as_millis() < 1500, "Watchdog took too long: {:?}", elapsed);
    }

    #[test]
    fn test_sandbox_create_setting_menu_reactive_roundtrip() {
        let manifest = PluginManifest {
            id: "com.test.ui".to_string(),
            name: "Reactive UI".to_string(),
            version: "1.0.0".to_string(),
            entry: "main.js".to_string(),
            permissions: crate::manifest::PluginPermissions {
                required: vec!["ui.settings".to_string(), "storage".to_string()],
                optional: vec![],
                network: vec![],
            },
            ..Default::default()
        };

        let host = Arc::new(MockHost::default());
        let sandbox = PluginSandbox::new(manifest, host.clone()).unwrap();

        let code = r#"
            var win = Create.SettingMenu({ title: "Живой конструктор", width: 600 });
            var tab = win.addTab({ id: "main", label: "Основные" });

            var input = Create.SettingsTextInput({
                id: "greeting",
                label: "Приветствие",
                defaultValue: "Привет!",
                validate: function(v) {
                    return (!v || v.length < 4) ? "Минимум 4 символа" : null;
                }
            });

            var toggle = Create.SettingsToggle({
                id: "enabled",
                label: "Включено",
                defaultValue: true,
                onChange: function(val) {
                    input.setDisabled(!val);
                }
            });

            var btn = Create.SettingsButton({
                id: "btn_fill",
                label: "Заполнить",
                variant: "primary",
                onClick: function() {
                    input.setValue("Здравствуйте, готов помочь!");
                    input.setError(null);
                }
            });

            tab.add([toggle, input, btn]);
            noc.ui.registerSettingsMenu(win);
        "#;

        sandbox.run_entry(code).unwrap();

        // 1. Initial schema registered and emitted
        let initial = sandbox.live_settings_schema().expect("schema must exist");
        let v: serde_json::Value = serde_json::from_str(&initial).unwrap();
        assert_eq!(v["mode"], "live");
        assert_eq!(v["title"], "Живой конструктор");

        // 2. Typing short text triggers live validation error
        let updated_raw = sandbox
            .dispatch_ui_event(r#"{"type":"input","componentId":"greeting","value":"Hi"}"#)
            .unwrap()
            .unwrap();
        let v2: serde_json::Value = serde_json::from_str(&updated_raw).unwrap();
        let tab_children = v2["root"]["tabs"][0]["children"].as_array().unwrap();
        assert_eq!(tab_children[1]["error"], "Минимум 4 символа");

        // 3. Toggling off disables the text input dynamically
        let updated_raw2 = sandbox
            .dispatch_ui_event(r#"{"type":"change","componentId":"enabled","value":false}"#)
            .unwrap()
            .unwrap();
        let v3: serde_json::Value = serde_json::from_str(&updated_raw2).unwrap();
        let tab_children2 = v3["root"]["tabs"][0]["children"].as_array().unwrap();
        assert_eq!(tab_children2[1]["disabled"], true);

        // 4. Clicking button updates input value and clears error
        let updated_raw3 = sandbox
            .dispatch_ui_event(r#"{"type":"click","componentId":"btn_fill"}"#)
            .unwrap()
            .unwrap();
        let v4: serde_json::Value = serde_json::from_str(&updated_raw3).unwrap();
        let tab_children3 = v4["root"]["tabs"][0]["children"].as_array().unwrap();
        assert_eq!(tab_children3[1]["value"], "Здравствуйте, готов помочь!");
        assert!(tab_children3[1]["error"].is_null());

        assert!(host.ui_updates.lock().unwrap().len() >= 4);
    }

    #[test]
    fn test_sandbox_auto_reply_event_flow() {
        let manifest = PluginManifest {
            id: "com.foxen.autoreply".to_string(),
            name: "Auto Reply".to_string(),
            version: "1.0.0".to_string(),
            entry: "main.js".to_string(),
            permissions: crate::manifest::PluginPermissions {
                required: vec!["chat.read".to_string(), "chat.send".to_string()],
                optional: vec![],
                network: vec![],
            },
            ..Default::default()
        };

        let host = Arc::new(MockHost::default());
        let sandbox = PluginSandbox::new(manifest, host.clone()).unwrap();

        let plugin_code = r#"
            foxen.on('chat.message', function(msg) {
                if (!msg.is_outgoing && msg.text.indexOf('ключ') !== -1) {
                    foxen.sendChatMessage(msg.chat_id, 'Вот ваш ключ: 1234-ABCD');
                }
            });
        "#;
        sandbox.run_entry(plugin_code).unwrap();

        let msg_payload = r#"{
            "id": "m1",
            "chat_id": "c99",
            "sender": "Buyer",
            "text": "Здравствуйте, где мой ключ?",
            "timestamp": "12:00",
            "is_outgoing": false
        }"#;

        sandbox.dispatch_event("chat.message", msg_payload).unwrap();

        let sent = host.sent_messages.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, "c99");
        assert_eq!(sent[0].1, "Вот ваш ключ: 1234-ABCD");
    }

    #[test]
    fn test_sandbox_custom_page_sidebar_theme_and_rpc() {
        let manifest = PluginManifest {
            manifest_version: 2,
            id: "com.test.anime".to_string(),
            name: "Anime Player".to_string(),
            version: "2.0.0".to_string(),
            entry: "main.js".to_string(),
            permissions: crate::manifest::PluginPermissions {
                required: vec![
                    "ui.custom_page".to_string(),
                    "ui.sidebar".to_string(),
                    "ui.overlay".to_string(),
                    "ui.theme".to_string(),
                ],
                optional: vec![],
                network: vec![],
            },
            ..Default::default()
        };

        let host = Arc::new(MockHost::default());
        let sandbox = PluginSandbox::new(manifest, host).unwrap();

        let code = r##"
            var page = Create.CustomSettingsMenu({
                title: "Аниме",
                page: "ui/index.html",
                sidebar: {
                    label: "Аниме",
                    icon: "<svg viewBox='0 0 24 24'><circle cx='12' cy='12' r='10'/></svg>",
                    badge: "NEW",
                    badgeColor: "#ec4899"
                },
                onMessage: function(msg) {
                    if (msg && msg.action === "ping") {
                        page.setBadge("1");
                        return { pong: true, id: msg.id };
                    }
                }
            });

            Create.Theme({ "--color-accent": "#ec4899" });
            noc.ui.openOverlay({ title: "Мини-плеер", page: "ui/mini.html", width: 400, height: 225 });
            noc.log("Anime plugin initialized");
        "##;

        sandbox.run_entry(code).unwrap();

        let ui = sandbox.ui_state();
        assert_eq!(ui.custom_page.as_deref(), Some("ui/index.html"));
        assert_eq!(ui.sidebar_label.as_deref(), Some("Аниме"));
        assert_eq!(ui.sidebar_badge.as_deref(), Some("NEW"));
        assert!(ui.sidebar_icon_svg.as_deref().unwrap().contains("<circle"));
        assert_eq!(ui.theme_tokens.as_ref().unwrap().get("--color-accent").unwrap(), "#ec4899");
        assert!(ui.overlay.as_ref().unwrap().visible);

        let reply = sandbox
            .dispatch_custom_message(r#"{"action":"ping","id":42}"#)
            .unwrap()
            .unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(parsed["pong"], true);
        assert_eq!(parsed["id"], 42);
        assert_eq!(sandbox.ui_state().sidebar_badge.as_deref(), Some("1"));
        assert!(!sandbox.logs_snapshot().is_empty());

        // SVG XSS must be rejected
        let bad_svg = sandbox.run_entry(r#"Create.CustomSettingsMenu({ sidebar: { label: "X", icon: "<svg onload='alert(1)'></svg>" } });"#);
        assert!(bad_svg.is_err());

        // Arbitrary theme property injection must be rejected
        let bad_theme = sandbox.run_entry(r#"Create.Theme({ "--color-accent": "red; } * { display: none;" });"#);
        assert!(bad_theme.is_err());
    }
}
