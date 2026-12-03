use crate::installer::{PluginInstaller, PluginPackageInspection};
use crate::manifest::{PermissionDescriptor, PluginManifest};
use crate::sandbox::PluginSandbox;
use crate::sanitize::build_plugin_csp;
use crate::{HostApi, PluginLogEntry, PluginOverlayState};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub permissions: Vec<String>,
    #[serde(default)]
    pub network: Vec<String>,
    #[serde(default)]
    pub permission_descriptors: Vec<PermissionDescriptor>,
    pub permission_reasons: HashMap<String, String>,
    #[serde(default)]
    pub has_custom_page: bool,
    #[serde(default)]
    pub custom_page_path: Option<String>,
    #[serde(default)]
    pub sidebar_label: Option<String>,
    #[serde(default)]
    pub sidebar_icon_svg: Option<String>,
    #[serde(default)]
    pub sidebar_badge: Option<String>,
    #[serde(default)]
    pub sidebar_badge_color: Option<String>,
    #[serde(default)]
    pub overlay: Option<PluginOverlayState>,
    #[serde(default)]
    pub theme_tokens: Option<HashMap<String, String>>,
    #[serde(default)]
    pub crashed_reason: Option<String>,
    pub is_enabled: bool,
    pub is_running: bool,
}

enum PluginInstanceCommand {
    DispatchEvent {
        event_name: String,
        payload_json: String,
    },
    GetLiveUi {
        respond_to: mpsc::Sender<Option<String>>,
    },
    DispatchUiEvent {
        event_json: String,
        respond_to: mpsc::Sender<Result<Option<String>>>,
    },
    DispatchCustomMessage {
        payload_json: String,
        respond_to: mpsc::Sender<Result<Option<String>>>,
    },
    GetLogs {
        respond_to: mpsc::Sender<Vec<PluginLogEntry>>,
    },
    CloseOverlay,
    SetEnabled(bool),
    Shutdown,
}

struct PluginHandle {
    manifest: PluginManifest,
    plugin_dir: PathBuf,
    sender: mpsc::Sender<PluginInstanceCommand>,
    snapshot: Arc<Mutex<PluginInfo>>,
}

/// Thread-safe manager for plugins. Each plugin runs inside its own dedicated OS thread,
/// completely isolating QuickJS execution, preventing cross-thread pointer issues,
/// and ensuring an unresponsive plugin cannot block the host application.
#[derive(Clone)]
pub struct PluginManager {
    host: Arc<dyn HostApi>,
    plugins_dir: PathBuf,
    handles: Arc<Mutex<HashMap<String, PluginHandle>>>,
}

impl PluginManager {
    pub fn new<P: AsRef<Path>>(host: Arc<dyn HostApi>, plugins_dir: P) -> Self {
        Self {
            host,
            plugins_dir: plugins_dir.as_ref().to_path_buf(),
            handles: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Discover and load all plugins found in the plugins directory.
    pub fn discover_and_load_all(&self) -> Result<()> {
        if !self.plugins_dir.exists() {
            let _ = std::fs::create_dir_all(&self.plugins_dir);
            return Ok(());
        }

        let entries = std::fs::read_dir(&self.plugins_dir)?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let dir_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if dir_name.starts_with('.') {
                    continue;
                }
                let manifest_path = if path.join("manifest.json").exists() {
                    path.join("manifest.json")
                } else if path.join("plugin.json").exists() {
                    path.join("plugin.json")
                } else {
                    continue;
                };

                if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                    if let Ok(manifest) = PluginManifest::parse_str(&content) {
                        let granted = self.resolve_granted_permissions(&manifest.id);
                        let _ = self.load_plugin_with_permissions(manifest, &path, granted);
                    }
                }
            }
        }

        Ok(())
    }

    /// Read a declarative UI file for a plugin (e.g. "settings").
    /// For "settings", prefers a live `Create.SettingMenu` registered in QuickJS if present.
    pub fn get_plugin_ui(&self, id: &str, ui_name: &str) -> Result<String> {
        let (p_dir, sender_opt) = {
            let handles = self.handles.lock().unwrap();
            match handles.get(id) {
                Some(h) => (h.plugin_dir.clone(), Some(h.sender.clone())),
                None => (self.plugins_dir.join(id), None),
            }
        };

        if ui_name == "settings" {
            if let Some(sender) = sender_opt {
                let (tx, rx) = mpsc::channel();
                if sender.send(PluginInstanceCommand::GetLiveUi { respond_to: tx }).is_ok() {
                    if let Ok(Some(live_json)) = rx.recv_timeout(Duration::from_millis(300)) {
                        return Ok(live_json);
                    }
                }
            }
        }

        let path1 = p_dir.join("ui").join(format!("{}.json", ui_name));
        let path2 = p_dir.join(format!("{}.json", ui_name));

        let final_path = if path1.exists() {
            path1
        } else if path2.exists() {
            path2
        } else {
            return Err(anyhow!("UI файл {}.json для плагина {} не найден в {:?}", ui_name, id, p_dir));
        };

        let content = std::fs::read_to_string(final_path)?;
        Ok(content)
    }

    /// Dispatch a live UI interaction event into a running plugin's `Create.SettingMenu`.
    pub fn dispatch_ui_event(&self, id: &str, event_json: &str) -> Result<Option<String>> {
        let sender = {
            let handles = self.handles.lock().unwrap();
            handles
                .get(id)
                .map(|h| h.sender.clone())
                .ok_or_else(|| anyhow!("Плагин '{}' не загружен", id))?
        };

        let (tx, rx) = mpsc::channel();
        sender
            .send(PluginInstanceCommand::DispatchUiEvent {
                event_json: event_json.to_string(),
                respond_to: tx,
            })
            .map_err(|_| anyhow!("Поток плагина '{}' остановлен", id))?;

        rx.recv_timeout(Duration::from_millis(16000))
            .map_err(|_| anyhow!("Превышено время ожидания ответа от плагина '{}'", id))?
    }

    /// Dispatch a message from the plugin's isolated `<iframe>` into QuickJS `noc.ui.onCustomMessage`.
    pub fn dispatch_custom_message(&self, id: &str, payload_json: &str) -> Result<Option<String>> {
        let sender = {
            let handles = self.handles.lock().unwrap();
            let handle = handles
                .get(id)
                .ok_or_else(|| anyhow!("Плагин '{}' не загружен", id))?;
            let snap = handle.snapshot.lock().unwrap();
            if !snap.is_enabled {
                return Err(anyhow!("Плагин '{}' отключён", id));
            }
            handle.sender.clone()
        };

        let (tx, rx) = mpsc::channel();
        sender
            .send(PluginInstanceCommand::DispatchCustomMessage {
                payload_json: payload_json.to_string(),
                respond_to: tx,
            })
            .map_err(|_| anyhow!("Поток плагина '{}' остановлен", id))?;

        rx.recv_timeout(Duration::from_millis(18000))
            .map_err(|_| anyhow!("Превышено время ожидания ответа от плагина '{}'", id))?
    }

    /// Retrieve recent DevTools log entries for a plugin.
    pub fn get_plugin_logs(&self, id: &str) -> Result<Vec<PluginLogEntry>> {
        let sender = {
            let handles = self.handles.lock().unwrap();
            handles
                .get(id)
                .map(|h| h.sender.clone())
                .ok_or_else(|| anyhow!("Плагин '{}' не загружен", id))?
        };
        let (tx, rx) = mpsc::channel();
        sender
            .send(PluginInstanceCommand::GetLogs { respond_to: tx })
            .map_err(|_| anyhow!("Поток плагина '{}' остановлен", id))?;
        rx.recv_timeout(Duration::from_millis(300))
            .map_err(|_| anyhow!("Таймаут чтения логов плагина '{}'", id))
    }

    /// Close floating overlay for a plugin.
    pub fn close_overlay(&self, id: &str) -> Result<()> {
        let sender = {
            let handles = self.handles.lock().unwrap();
            handles
                .get(id)
                .map(|h| h.sender.clone())
                .ok_or_else(|| anyhow!("Плагин '{}' не загружен", id))?
        };
        let _ = sender.send(PluginInstanceCommand::CloseOverlay);
        Ok(())
    }

    /// Hot-reload a plugin from disk (re-reads manifest.json and entry script).
    pub fn reload_plugin(&self, id: &str) -> Result<PluginInfo> {
        let plugin_dir = {
            let mut handles = self.handles.lock().unwrap();
            let old = handles
                .remove(id)
                .ok_or_else(|| anyhow!("Плагин '{}' не найден", id))?;
            let _ = old.sender.send(PluginInstanceCommand::Shutdown);
            old.plugin_dir
        };

        let manifest_path = if plugin_dir.join("manifest.json").exists() {
            plugin_dir.join("manifest.json")
        } else if plugin_dir.join("plugin.json").exists() {
            plugin_dir.join("plugin.json")
        } else {
            return Err(anyhow!("manifest.json не найден в {:?}", plugin_dir));
        };

        let raw = std::fs::read_to_string(&manifest_path)?;
        let manifest = PluginManifest::parse_str(&raw)?;
        let granted = self.resolve_granted_permissions(&manifest.id);
        self.load_plugin_with_permissions(manifest, &plugin_dir, granted)?;

        let handles = self.handles.lock().unwrap();
        let snap = handles
            .get(id)
            .map(|h| h.snapshot.lock().unwrap().clone())
            .ok_or_else(|| anyhow!("Не удалось перезагрузить плагин '{}'", id))?;
        Ok(snap)
    }

    /// Resolve an asset for the `noc-plugin://<id>/<rel_path>` custom protocol handler.
    /// Enforces path traversal protection (`canonicalize` inside plugin_dir) and builds strict CSP.
    pub fn resolve_plugin_asset(
        &self,
        plugin_id: &str,
        rel_path: &str,
    ) -> Result<(Vec<u8>, String, String)> {
        let (plugin_dir, custom_csp) = {
            let handles = self.handles.lock().unwrap();
            if let Some(h) = handles.get(plugin_id) {
                (h.plugin_dir.clone(), h.manifest.ui.custom_csp.clone())
            } else {
                return Err(anyhow!("Плагин '{}' не найден", plugin_id));
            }
        };

        let clean_rel = rel_path.trim().trim_start_matches(['/', '\\']);
        if clean_rel.is_empty() || clean_rel.contains("..") || clean_rel.contains(':') {
            return Err(anyhow!("Недопустимый путь к ресурсу плагина"));
        }

        let canon_root = std::fs::canonicalize(&plugin_dir)?;
        let candidate = plugin_dir.join(clean_rel);
        let canon_target = std::fs::canonicalize(&candidate)?;
        if !canon_target.starts_with(&canon_root) || !canon_target.is_file() {
            return Err(anyhow!("Доступ к файлу за пределами каталога плагина запрещён"));
        }

        let bytes = std::fs::read(&canon_target)?;
        let ext = canon_target
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        let mime = match ext.as_str() {
            "html" | "htm" => "text/html; charset=utf-8",
            "js" | "mjs" => "application/javascript; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "json" => "application/json; charset=utf-8",
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "woff2" => "font/woff2",
            "mp4" => "video/mp4",
            "webm" => "video/webm",
            _ => "application/octet-stream",
        }
        .to_string();

        let csp = build_plugin_csp(custom_csp.as_deref())?;
        Ok((bytes, mime, csp))
    }

    fn resolve_granted_permissions(&self, plugin_id: &str) -> Option<HashSet<String>> {
        let host = self.host.clone();
        let pid = plugin_id.to_string();
        let res = if let Ok(handle) = tokio::runtime::Handle::try_current() {
            tokio::task::block_in_place(|| handle.block_on(host.get_granted_permissions(&pid)))
        } else if let Ok(rt) = tokio::runtime::Runtime::new() {
            rt.block_on(host.get_granted_permissions(&pid))
        } else {
            return None;
        };
        res.ok().flatten().map(|v| v.into_iter().collect())
    }

    fn build_plugin_info(
        manifest: &PluginManifest,
        ui: Option<&crate::sandbox::SandboxUiState>,
        is_enabled: bool,
        is_running: bool,
        crashed_reason: Option<String>,
    ) -> PluginInfo {
        let custom_page_path = ui
            .and_then(|u| u.custom_page.clone())
            .or_else(|| {
                manifest
                    .ui
                    .custom_page
                    .as_ref()
                    .filter(|s| !s.trim().is_empty())
                    .cloned()
            });
        let sidebar_label = ui
            .and_then(|u| u.sidebar_label.clone())
            .or_else(|| manifest.ui.sidebar.as_ref().map(|s| s.label.clone()));

        PluginInfo {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            description: manifest.description.clone(),
            author: manifest.author.clone(),
            permissions: manifest.permissions.required.clone(),
            network: manifest.permissions.network.clone(),
            permission_descriptors: manifest.describe_permissions(),
            permission_reasons: manifest.permission_reasons.clone(),
            has_custom_page: custom_page_path.is_some(),
            custom_page_path,
            sidebar_label,
            sidebar_icon_svg: ui.and_then(|u| u.sidebar_icon_svg.clone()),
            sidebar_badge: ui.and_then(|u| u.sidebar_badge.clone()),
            sidebar_badge_color: ui
                .and_then(|u| u.sidebar_badge_color.clone())
                .or_else(|| manifest.ui.sidebar.as_ref().and_then(|s| s.badge_color.clone())),
            overlay: ui.and_then(|u| u.overlay.clone()),
            theme_tokens: ui.and_then(|u| u.theme_tokens.clone()),
            crashed_reason,
            is_enabled,
            is_running,
        }
    }

    /// Inspect a `.nocpl` archive in memory without extracting files or running code.
    pub fn inspect_package(&self, bytes: &[u8]) -> Result<PluginPackageInspection> {
        let existing_manifest = {
            let handles = self.handles.lock().unwrap();
            // First inspect to discover ID, then compare against installed manifest if present
            let preview = PluginInstaller::inspect_bytes(bytes, None)?;
            handles.get(&preview.manifest.id).map(|h| h.manifest.clone())
        };
        PluginInstaller::inspect_bytes(bytes, existing_manifest.as_ref())
    }

    /// Install (or upgrade) a `.nocpl` archive after the user reviewed and approved permissions.
    pub fn install_package(
        &self,
        bytes: &[u8],
        granted_permissions: Vec<String>,
    ) -> Result<PluginInfo> {
        let inspection = self.inspect_package(bytes)?;
        let granted_set: HashSet<String> = granted_permissions.into_iter().collect();

        // Enforce that all required & network permissions declared in manifest were approved
        for req in &inspection.manifest.permissions.required {
            if !granted_set.contains(req) {
                return Err(anyhow!(
                    "Обязательное разрешение '{}' не было подтверждено пользователем",
                    req
                ));
            }
        }
        for net in &inspection.manifest.permissions.network {
            let key = format!("network:{}", net.trim());
            if !granted_set.contains(&key) {
                return Err(anyhow!(
                    "Сетевое разрешение '{}' не было подтверждено пользователем",
                    key
                ));
            }
        }

        // Stop previous instance if upgrading
        if let Some(old_handle) = self.handles.lock().unwrap().remove(&inspection.manifest.id) {
            let _ = old_handle.sender.send(PluginInstanceCommand::Shutdown);
        }

        let manifest = PluginInstaller::install_bytes(bytes, &self.plugins_dir)?;
        let plugin_dir = self.plugins_dir.join(&manifest.id);
        let info = Self::build_plugin_info(&manifest, None, true, true, None);
        self.load_plugin_with_permissions(manifest, &plugin_dir, Some(granted_set))?;
        Ok(info)
    }

    /// Uninstall a plugin: stop its thread and remove its files from disk.
    pub fn uninstall_plugin(&self, id: &str) -> Result<()> {
        if id.trim().is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
            return Err(anyhow!("Invalid plugin id"));
        }

        let removed_dir = {
            let mut handles = self.handles.lock().unwrap();
            if let Some(handle) = handles.remove(id) {
                let _ = handle.sender.send(PluginInstanceCommand::Shutdown);
                Some(handle.plugin_dir)
            } else {
                None
            }
        };

        let target_dir = removed_dir.unwrap_or_else(|| self.plugins_dir.join(id));
        if target_dir.exists() {
            std::fs::remove_dir_all(&target_dir)?;
        }
        Ok(())
    }

    /// Load a plugin and launch it inside its own dedicated OS worker thread.
    pub fn load_plugin(&self, manifest: PluginManifest, plugin_dir: &Path) -> Result<()> {
        self.load_plugin_with_permissions(manifest, plugin_dir, None)
    }

    pub fn load_plugin_with_permissions(
        &self,
        manifest: PluginManifest,
        plugin_dir: &Path,
        granted: Option<HashSet<String>>,
    ) -> Result<()> {
        let entry_path = plugin_dir.join(&manifest.entry);
        if !entry_path.exists() {
            return Err(anyhow!("Entry script {:?} not found", entry_path));
        }

        let script = std::fs::read_to_string(&entry_path)?;
        let id = manifest.id.clone();
        let (tx, rx) = mpsc::channel::<PluginInstanceCommand>();

        let initial_snapshot = Self::build_plugin_info(&manifest, None, true, true, None);
        let snapshot = Arc::new(Mutex::new(initial_snapshot));

        let thread_manifest = manifest.clone();
        let thread_dir = plugin_dir.to_path_buf();
        let thread_host = self.host.clone();
        let thread_id = id.clone();
        let thread_snapshot = snapshot.clone();

        // Spawn dedicated thread per plugin
        std::thread::Builder::new()
            .name(format!("plugin-{}", thread_id))
            .spawn(move || {
                let sandbox_res = PluginSandbox::new_with_dir(
                    thread_manifest.clone(),
                    Some(thread_dir),
                    granted,
                    thread_host.clone(),
                    crate::sandbox::DEFAULT_CPU_BUDGET_MS,
                );
                let sandbox = match sandbox_res {
                    Ok(s) => s,
                    Err(e) => {
                        tracing::error!("Failed to initialize sandbox for plugin {}: {:?}", thread_id, e);
                        let mut snap = thread_snapshot.lock().unwrap();
                        snap.is_enabled = false;
                        snap.is_running = false;
                        snap.crashed_reason = Some(e.to_string());
                        return;
                    }
                };

                let mut enabled = true;
                let mut crashed_reason: Option<String> = None;

                if let Err(e) = sandbox.run_entry(&script) {
                    tracing::error!("Failed to run entry script for plugin {}: {:?}", thread_id, e);
                    sandbox.record_host_error(&e.to_string());
                    enabled = false;
                    crashed_reason = Some(e.to_string());
                }

                {
                    let ui = sandbox.ui_state();
                    *thread_snapshot.lock().unwrap() = Self::build_plugin_info(
                        &thread_manifest,
                        Some(&ui),
                        enabled,
                        crashed_reason.is_none(),
                        crashed_reason.clone(),
                    );
                }

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        PluginInstanceCommand::DispatchEvent {
                            event_name,
                            payload_json,
                        } => {
                            if enabled {
                                if let Err(e) = sandbox.dispatch_event(&event_name, &payload_json) {
                                    tracing::error!("Plugin {} event error: {:?}", thread_id, e);
                                    sandbox.record_host_error(&e.to_string());
                                    if sandbox.was_watchdog_tripped() {
                                        enabled = false;
                                        crashed_reason = Some(e.to_string());
                                    }
                                }
                                let ui = sandbox.ui_state();
                                *thread_snapshot.lock().unwrap() = Self::build_plugin_info(
                                    &thread_manifest,
                                    Some(&ui),
                                    enabled,
                                    crashed_reason.is_none(),
                                    crashed_reason.clone(),
                                );
                            }
                        }
                        PluginInstanceCommand::GetLiveUi { respond_to } => {
                            let _ = respond_to.send(sandbox.live_settings_schema());
                        }
                        PluginInstanceCommand::DispatchUiEvent {
                            event_json,
                            respond_to,
                        } => {
                            let res = if !enabled && crashed_reason.is_some() {
                                Err(anyhow!("Плагин остановлен: {}", crashed_reason.as_deref().unwrap_or("")))
                            } else {
                                sandbox.dispatch_ui_event(&event_json)
                            };
                            if let Err(ref e) = res {
                                sandbox.record_host_error(&e.to_string());
                                if sandbox.was_watchdog_tripped() {
                                    enabled = false;
                                    crashed_reason = Some(e.to_string());
                                }
                            }
                            let ui = sandbox.ui_state();
                            *thread_snapshot.lock().unwrap() = Self::build_plugin_info(
                                &thread_manifest,
                                Some(&ui),
                                enabled,
                                crashed_reason.is_none(),
                                crashed_reason.clone(),
                            );
                            let _ = respond_to.send(res);
                        }
                        PluginInstanceCommand::DispatchCustomMessage {
                            payload_json,
                            respond_to,
                        } => {
                            let res = if !enabled {
                                Err(anyhow!("Плагин '{}' отключён", thread_id))
                            } else {
                                sandbox.dispatch_custom_message(&payload_json)
                            };
                            if let Err(ref e) = res {
                                sandbox.record_host_error(&e.to_string());
                                if sandbox.was_watchdog_tripped() {
                                    enabled = false;
                                    crashed_reason = Some(e.to_string());
                                }
                            }
                            let ui = sandbox.ui_state();
                            *thread_snapshot.lock().unwrap() = Self::build_plugin_info(
                                &thread_manifest,
                                Some(&ui),
                                enabled,
                                crashed_reason.is_none(),
                                crashed_reason.clone(),
                            );
                            let _ = respond_to.send(res);
                        }
                        PluginInstanceCommand::GetLogs { respond_to } => {
                            let _ = respond_to.send(sandbox.logs_snapshot());
                        }
                        PluginInstanceCommand::CloseOverlay => {
                            let _ = sandbox.eval::<()>("if (noc && noc.ui && noc.ui.closeOverlay) { noc.ui.closeOverlay(); }");
                            let ui = sandbox.ui_state();
                            *thread_snapshot.lock().unwrap() = Self::build_plugin_info(
                                &thread_manifest,
                                Some(&ui),
                                enabled,
                                crashed_reason.is_none(),
                                crashed_reason.clone(),
                            );
                        }
                        PluginInstanceCommand::SetEnabled(val) => {
                            enabled = val;
                            if val {
                                crashed_reason = None;
                            }
                            let ui = sandbox.ui_state();
                            *thread_snapshot.lock().unwrap() = Self::build_plugin_info(
                                &thread_manifest,
                                Some(&ui),
                                enabled,
                                crashed_reason.is_none(),
                                crashed_reason.clone(),
                            );
                        }
                        PluginInstanceCommand::Shutdown => break,
                    }
                }
            })
            .map_err(|e| anyhow!("Failed to spawn worker thread for plugin {}: {}", id, e))?;

        let mut handles = self.handles.lock().unwrap();
        handles.insert(
            id,
            PluginHandle {
                manifest,
                plugin_dir: plugin_dir.to_path_buf(),
                sender: tx,
                snapshot,
            },
        );

        Ok(())
    }

    /// Dispatch event (e.g. "chat.message") to all active plugin threads.
    pub fn dispatch_event(&self, event_name: &str, payload_json: &str) {
        let handles = self.handles.lock().unwrap();
        for handle in handles.values() {
            let _ = handle.sender.send(PluginInstanceCommand::DispatchEvent {
                event_name: event_name.to_string(),
                payload_json: payload_json.to_string(),
            });
        }
    }

    /// Dispatch event (e.g. "settings.changed") strictly to a single plugin by ID.
    pub fn dispatch_event_to(&self, plugin_id: &str, event_name: &str, payload_json: &str) {
        let handles = self.handles.lock().unwrap();
        if let Some(handle) = handles.get(plugin_id) {
            let _ = handle.sender.send(PluginInstanceCommand::DispatchEvent {
                event_name: event_name.to_string(),
                payload_json: payload_json.to_string(),
            });
        }
    }

    /// Get plugin manifest by ID.
    pub fn get_manifest(&self, id: &str) -> Option<PluginManifest> {
        let handles = self.handles.lock().unwrap();
        handles.get(id).map(|h| h.manifest.clone())
    }

    /// Toggle plugin on/off.
    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<bool> {
        let handles = self.handles.lock().unwrap();
        if let Some(handle) = handles.get(id) {
            {
                let mut snap = handle.snapshot.lock().unwrap();
                snap.is_enabled = enabled;
                if enabled {
                    snap.crashed_reason = None;
                    snap.is_running = true;
                }
            }
            let _ = handle.sender.send(PluginInstanceCommand::SetEnabled(enabled));
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// List all registered plugins with their up-to-date runtime snapshots (non-blocking).
    pub fn list_plugins(&self) -> Vec<PluginInfo> {
        let handles = self.handles.lock().unwrap();
        let mut list: Vec<PluginInfo> = handles
            .values()
            .map(|h| h.snapshot.lock().unwrap().clone())
            .collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;

    struct DummyHost;

    #[async_trait]
    impl HostApi for DummyHost {
        async fn send_chat_message(&self, _chat_id: &str, _text: &str) -> Result<()> {
            Ok(())
        }
        async fn show_notification(&self, _title: &str, _body: &str) -> Result<()> {
            Ok(())
        }
        async fn storage_get(&self, _plugin_id: &str, _key: &str) -> Result<Option<String>> {
            Ok(None)
        }
        async fn storage_set(&self, _plugin_id: &str, _key: &str, _value: &str) -> Result<()> {
            Ok(())
        }
        async fn register_shortcut(&self, _shortcut: &str) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn test_plugin_manager_lifecycle() {
        let host = Arc::new(DummyHost);
        let temp_dir = std::env::temp_dir().join(format!("foxen_test_mgr_{}", std::process::id()));
        let plugin_dir = temp_dir.join("test-plug");
        std::fs::create_dir_all(&plugin_dir).unwrap();

        let manifest_json = r#"{
            "id": "com.test.plug",
            "name": "Test Plugin",
            "version": "1.0.0",
            "description": "Test plugin description",
            "author": "Tester",
            "license": "MIT",
            "api_version": "1.0",
            "min_app_version": "0.1.0",
            "entry": "main.js",
            "permissions": {
                "required": ["chat.read"],
                "optional": []
            }
        }"#;

        std::fs::write(plugin_dir.join("plugin.json"), manifest_json).unwrap();
        std::fs::write(
            plugin_dir.join("main.js"),
            r#"
            foxen.on("chat.message", (msg) => {
                foxen.log("Got message: " + JSON.stringify(msg));
            });
            "#,
        )
        .unwrap();

        let mgr = PluginManager::new(host, &temp_dir);
        mgr.discover_and_load_all().unwrap();

        let plugins = mgr.list_plugins();
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].id, "com.test.plug");
        assert!(plugins[0].is_enabled);
        assert!(plugins[0].is_running);

        mgr.dispatch_event("chat.message", r#"{"text":"hello"}"#);
        assert!(mgr.set_enabled("com.test.plug", false).unwrap());

        let plugins_after = mgr.list_plugins();
        assert!(!plugins_after[0].is_enabled);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_resolve_plugin_asset_blocks_traversal() {
        let host = Arc::new(DummyHost);
        let temp_dir = std::env::temp_dir().join(format!("foxen_test_assets_{}", std::process::id()));
        let plugin_dir = temp_dir.join("com.test.assets");
        std::fs::create_dir_all(plugin_dir.join("ui")).unwrap();
        std::fs::write(temp_dir.join("secret.txt"), "TOP_SECRET").unwrap();

        let manifest_json = r#"{
            "manifest_version": 2,
            "id": "com.test.assets",
            "name": "Assets Test",
            "version": "1.0.0",
            "description": "Test",
            "author": "QA",
            "api_version": "2.0",
            "min_app_version": "0.1.0",
            "entry": "main.js",
            "ui": {
                "custom_page": "ui/index.html",
                "custom_csp": "default-src 'self'; media-src https:"
            },
            "permissions": { "required": ["ui.custom_page"] }
        }"#;

        std::fs::write(plugin_dir.join("manifest.json"), manifest_json).unwrap();
        std::fs::write(plugin_dir.join("main.js"), "noc.log('ok');").unwrap();
        std::fs::write(plugin_dir.join("ui").join("index.html"), "<h1>Hello</h1>").unwrap();

        let mgr = PluginManager::new(host, &temp_dir);
        mgr.discover_and_load_all().unwrap();

        let (bytes, mime, csp) = mgr.resolve_plugin_asset("com.test.assets", "ui/index.html").unwrap();
        assert_eq!(String::from_utf8(bytes).unwrap(), "<h1>Hello</h1>");
        assert!(mime.contains("text/html"));
        assert!(csp.contains("object-src 'none'"));

        // Path traversal must fail
        assert!(mgr.resolve_plugin_asset("com.test.assets", "../secret.txt").is_err());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
