use crate::protocol::{McpToolInfo, McpToolRisk};
use anyhow::{anyhow, Result};
use async_trait::async_trait;
use foxen_core::{OrderRecord, SalesStats, Storage};
use foxen_plugin_host::{HostApi, PluginInfo, PluginLogEntry, PluginManager, PluginManifest, PluginSandbox};
use serde_json::{json, Value};
use std::sync::Arc;

#[async_trait]
pub trait McpHostBridge: Send + Sync {
    async fn active_account_summary(&self) -> Result<Value>;
    async fn get_chats(&self, limit: usize) -> Result<Value>;
    async fn get_chat_history(&self, chat_id: &str, limit: usize) -> Result<Value>;
    async fn send_chat_message(&self, chat_id: &str, text: &str) -> Result<Value>;
    async fn get_lots(&self, limit: usize) -> Result<Value>;
    async fn get_reviews(&self, limit: usize) -> Result<Value>;
    async fn reply_review(&self, order_id: &str, text: &str, rating: Option<u8>) -> Result<Value>;
    fn get_orders(&self, limit: usize) -> Result<Vec<OrderRecord>>;
    fn search_orders(
        &self,
        query: Option<&str>,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OrderRecord>>;
    fn get_sales_stats(&self) -> Result<SalesStats>;
    fn list_plugins(&self) -> Vec<PluginInfo>;
    fn toggle_plugin(&self, plugin_id: &str, enabled: bool) -> Result<bool>;
    fn reload_plugin(&self, plugin_id: &str) -> Result<PluginInfo>;
    fn get_plugin_logs(&self, plugin_id: &str) -> Result<Vec<PluginLogEntry>>;
    fn get_plugin_settings(&self, plugin_id: &str) -> Result<Value>;
    fn set_plugin_setting(&self, plugin_id: &str, key: &str, value: Value) -> Result<Value>;
}

/// Host bridge for standalone `noctilun-mcp` stdio process operating directly against SQLite + plugins dir.
pub struct StandaloneMcpBridge {
    storage: Storage,
    plugin_mgr: PluginManager,
}

struct EphemeralValidateHost;

#[async_trait]
impl HostApi for EphemeralValidateHost {
    async fn send_chat_message(&self, _chat_id: &str, _text: &str) -> Result<()> {
        Err(anyhow!("Validation dry-run: chat.send is blocked in preview"))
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

impl StandaloneMcpBridge {
    pub fn new(storage: Storage, plugins_dir: impl AsRef<std::path::Path>) -> Self {
        let host: Arc<dyn HostApi> = Arc::new(EphemeralValidateHost);
        let plugin_mgr = PluginManager::new(host, plugins_dir);
        let _ = plugin_mgr.discover_and_load_all();
        Self { storage, plugin_mgr }
    }
}

#[async_trait]
impl McpHostBridge for StandaloneMcpBridge {
    async fn active_account_summary(&self) -> Result<Value> {
        let plugins = self.plugin_mgr.list_plugins();
        let active_plugins = plugins.iter().filter(|p| p.is_enabled && p.is_running).count();
        Ok(json!({
            "mode": "standalone_mcp",
            "active_plugins": active_plugins,
            "total_plugins": plugins.len(),
        }))
    }

    async fn get_chats(&self, _limit: usize) -> Result<Value> {
        match self.storage.get_kv("cache:chats:snapshot")? {
            Some(raw) => Ok(serde_json::from_str(&raw).unwrap_or_else(|_| json!([]))),
            None => Ok(json!([])),
        }
    }

    async fn get_chat_history(&self, chat_id: &str, _limit: usize) -> Result<Value> {
        match self.storage.get_kv(&format!("cache:chat:{}", chat_id))? {
            Some(raw) => Ok(serde_json::from_str(&raw).unwrap_or_else(|_| json!([]))),
            None => Ok(json!([])),
        }
    }

    async fn send_chat_message(&self, _chat_id: &str, _text: &str) -> Result<Value> {
        Err(anyhow!(
            "Standalone MCP mode cannot send live FunPay messages (requires running Noctilun Desktop)"
        ))
    }

    async fn get_lots(&self, limit: usize) -> Result<Value> {
        match self.storage.get_kv("cache:lots:snapshot")? {
            Some(raw) => {
                let mut arr: Vec<Value> = serde_json::from_str(&raw).unwrap_or_default();
                arr.truncate(limit);
                Ok(Value::Array(arr))
            }
            None => Ok(json!([])),
        }
    }

    async fn get_reviews(&self, limit: usize) -> Result<Value> {
        match self.storage.get_kv("cache:reviews:snapshot")? {
            Some(raw) => {
                let mut arr: Vec<Value> = serde_json::from_str(&raw).unwrap_or_default();
                arr.truncate(limit);
                Ok(Value::Array(arr))
            }
            None => Ok(json!([])),
        }
    }

    async fn reply_review(&self, _order_id: &str, _text: &str, _rating: Option<u8>) -> Result<Value> {
        Err(anyhow!(
            "Standalone MCP mode cannot post review replies (requires running Noctilun Desktop)"
        ))
    }

    fn get_orders(&self, limit: usize) -> Result<Vec<OrderRecord>> {
        self.storage.get_orders(limit)
    }

    fn search_orders(
        &self,
        query: Option<&str>,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OrderRecord>> {
        filter_orders_local(&self.storage.get_orders(500)?, query, status, limit)
    }

    fn get_sales_stats(&self) -> Result<SalesStats> {
        self.storage.get_sales_stats()
    }

    fn list_plugins(&self) -> Vec<PluginInfo> {
        self.plugin_mgr.list_plugins()
    }

    fn toggle_plugin(&self, plugin_id: &str, enabled: bool) -> Result<bool> {
        self.plugin_mgr.set_enabled(plugin_id, enabled)
    }

    fn reload_plugin(&self, plugin_id: &str) -> Result<PluginInfo> {
        self.plugin_mgr.reload_plugin(plugin_id)
    }

    fn get_plugin_logs(&self, plugin_id: &str) -> Result<Vec<PluginLogEntry>> {
        self.plugin_mgr.get_plugin_logs(plugin_id)
    }

    fn get_plugin_settings(&self, plugin_id: &str) -> Result<Value> {
        read_plugin_settings_kv(&self.storage, plugin_id)
    }

    fn set_plugin_setting(&self, plugin_id: &str, key: &str, value: Value) -> Result<Value> {
        write_plugin_setting_kv(&self.storage, Some(&self.plugin_mgr), plugin_id, key, value)
    }
}

pub fn filter_orders_local(
    orders: &[OrderRecord],
    query: Option<&str>,
    status: Option<&str>,
    limit: usize,
) -> Result<Vec<OrderRecord>> {
    let q = query.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty());
    let st = status.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty());

    let mut out: Vec<OrderRecord> = orders
        .iter()
        .filter(|o| {
            if let Some(ref target_st) = st {
                let order_st = o.status.to_ascii_lowercase();
                if !order_st.contains(target_st) {
                    return false;
                }
            }
            if let Some(ref needle) = q {
                let hay = format!(
                    "{} {} {} {}",
                    o.order_id,
                    o.buyer_name,
                    o.description,
                    o.currency
                )
                .to_ascii_lowercase();
                if !hay.contains(needle) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();
    out.truncate(limit);
    Ok(out)
}

pub fn read_plugin_settings_kv(storage: &Storage, plugin_id: &str) -> Result<Value> {
    let key = format!("plugin:{}:settings", plugin_id);
    match storage.get_kv(&key)? {
        Some(raw) => Ok(serde_json::from_str(&raw).unwrap_or_else(|_| json!({}))),
        None => Ok(json!({})),
    }
}

pub fn write_plugin_setting_kv(
    storage: &Storage,
    plugin_mgr: Option<&PluginManager>,
    plugin_id: &str,
    setting_key: &str,
    value: Value,
) -> Result<Value> {
    let mut map = match read_plugin_settings_kv(storage, plugin_id)? {
        Value::Object(m) => m,
        _ => serde_json::Map::new(),
    };
    map.insert(setting_key.to_string(), value);
    let updated = Value::Object(map);
    let serialized = serde_json::to_string(&updated)?;
    storage.set_kv(&format!("plugin:{}:settings", plugin_id), &serialized)?;
    if let Some(pm) = plugin_mgr {
        pm.dispatch_event_to(plugin_id, "settings.changed", &serialized);
    }
    Ok(json!({ "ok": true, "plugin_id": plugin_id, "settings": updated }))
}

pub fn builtin_servers_metadata() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "funpay_api",
            "FunPay API (Safe Bridge)",
            "Чтение диалогов, истории, заказов и защищённая отправка сообщений без раскрытия golden_key",
        ),
        (
            "quickjs_sandbox",
            "QuickJS Plugin Sandbox",
            "Управление плагинами Noctilun, чтение логов DevTools, Hot Reload и проверка JS-кода в песочнице",
        ),
        (
            "noctilun_core",
            "Noctilun Core & Stats",
            "Локальная статистика продаж, сводка системы и диагностика MCP",
        ),
    ]
}

pub fn builtin_tools() -> Vec<McpToolInfo> {
    vec![
        McpToolInfo {
            name: "funpay_get_status".to_string(),
            server_id: "funpay_api".to_string(),
            description: "Получить статус активного аккаунта FunPay, число активных плагинов и сводку сессии (без секретов).".to_string(),
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "funpay_get_chats".to_string(),
            server_id: "funpay_api".to_string(),
            description: "Получить список последних диалогов с покупателями FunPay.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "Максимум диалогов (по умолчанию 15)" }
                }
            }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "funpay_get_chat_history".to_string(),
            server_id: "funpay_api".to_string(),
            description: "Получить историю сообщений конкретного чата FunPay по chat_id.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "chat_id": { "type": "string", "description": "ID диалога FunPay" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "Максимум сообщений" }
                },
                "required": ["chat_id"]
            }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "funpay_get_orders".to_string(),
            server_id: "funpay_api".to_string(),
            description: "Получить список последних заказов и покупателей из локальной базы Noctilun.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Сколько заказов вернуть (по умолчанию 20)" }
                }
            }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "funpay_send_message".to_string(),
            server_id: "funpay_api".to_string(),
            description: "Отправить сообщение в чат покупателю FunPay от имени активного аккаунта.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "chat_id": { "type": "string", "description": "ID диалога FunPay" },
                    "text": { "type": "string", "description": "Текст сообщения" }
                },
                "required": ["chat_id", "text"]
            }),
            risk: McpToolRisk::Write,
            requires_confirmation: true,
            enabled: true,
        },
        McpToolInfo {
            name: "plugins_list".to_string(),
            server_id: "quickjs_sandbox".to_string(),
            description: "Получить список установленных плагинов Noctilun, их статусы, права и ошибки Watchdog.".to_string(),
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "plugins_toggle".to_string(),
            server_id: "quickjs_sandbox".to_string(),
            description: "Включить или отключить установленный плагин по plugin_id.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "plugin_id": { "type": "string" },
                    "enabled": { "type": "boolean" }
                },
                "required": ["plugin_id", "enabled"]
            }),
            risk: McpToolRisk::Write,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "plugins_reload".to_string(),
            server_id: "quickjs_sandbox".to_string(),
            description: "Выполнить Hot Reload плагина с диска.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "plugin_id": { "type": "string" }
                },
                "required": ["plugin_id"]
            }),
            risk: McpToolRisk::Write,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "plugins_get_logs".to_string(),
            server_id: "quickjs_sandbox".to_string(),
            description: "Прочитать последние записи консоли DevTools указанного плагина.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "plugin_id": { "type": "string" }
                },
                "required": ["plugin_id"]
            }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "plugins_validate_js".to_string(),
            server_id: "quickjs_sandbox".to_string(),
            description: "Проверить JavaScript-код плагина в изолированной песочнице QuickJS (лимит CPU 500мс) и вернуть UI-схему Create.SettingMenu.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "code": { "type": "string", "description": "JS-код плагина для проверки" }
                },
                "required": ["code"]
            }),
            risk: McpToolRisk::Sandbox,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "storage_get_stats".to_string(),
            server_id: "noctilun_core".to_string(),
            description: "Получить официальную статистику продаж из SQLite (единую со вкладкой «Статистика»): total_revenue_rub, average_check_rub и completed_orders считаются строго по закрытым заказам (completed), а total_orders включает все заказы в базе.".to_string(),
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "mcp_ecosystem_status".to_string(),
            server_id: "noctilun_core".to_string(),
            description: "Показать все подключённые встроенные и внешние (stdio/HTTP) MCP-серверы, их инструменты, ресурсы, промпты и настройки политики подтверждения.".to_string(),
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "funpay_get_lots".to_string(),
            server_id: "funpay_api".to_string(),
            description: "Получить список активных лотов (предложений) продавца на FunPay.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Максимум лотов (по умолчанию 30)" }
                }
            }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "funpay_get_reviews".to_string(),
            server_id: "funpay_api".to_string(),
            description: "Получить последние отзывы покупателей и ответы продавца на FunPay.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "Максимум отзывов (по умолчанию 20)" }
                }
            }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "funpay_reply_review".to_string(),
            server_id: "funpay_api".to_string(),
            description: "Оставить или обновить ответ продавца на отзыв по заказу FunPay.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "order_id": { "type": "string", "description": "ID заказа FunPay (без или с #)" },
                    "text": { "type": "string", "description": "Текст ответа продавца" },
                    "rating": { "type": "integer", "minimum": 1, "maximum": 5, "description": "Оценка отзыва (опционально)" }
                },
                "required": ["order_id", "text"]
            }),
            risk: McpToolRisk::Write,
            requires_confirmation: true,
            enabled: true,
        },
        McpToolInfo {
            name: "funpay_search_orders".to_string(),
            server_id: "funpay_api".to_string(),
            description: "Поиск заказов в локальной базе Noctilun по ID, нику покупателя, названию лота или статусу (Paid, Closed, Refunded).".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Поисковая строка (ID, покупатель, товар)" },
                    "status": { "type": "string", "description": "Фильтр по статусу: paid, closed, refunded" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Максимум результатов (по умолчанию 20)" }
                }
            }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "plugins_get_settings".to_string(),
            server_id: "quickjs_sandbox".to_string(),
            description: "Прочитать текущие сохранённые настройки плагина по plugin_id.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "plugin_id": { "type": "string", "description": "ID плагина" }
                },
                "required": ["plugin_id"]
            }),
            risk: McpToolRisk::Read,
            requires_confirmation: false,
            enabled: true,
        },
        McpToolInfo {
            name: "plugins_set_setting".to_string(),
            server_id: "quickjs_sandbox".to_string(),
            description: "Обновить отдельный параметр настройки плагина по plugin_id и уведомить работающий QuickJS-скрипт.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "plugin_id": { "type": "string" },
                    "key": { "type": "string" },
                    "value": {}
                },
                "required": ["plugin_id", "key", "value"]
            }),
            risk: McpToolRisk::Write,
            requires_confirmation: false,
            enabled: true,
        },
    ]
}

pub async fn execute_builtin_tool(
    bridge: &Arc<dyn McpHostBridge>,
    name: &str,
    args: &Value,
) -> Result<Value> {
    match name {
        "funpay_get_status" => bridge.active_account_summary().await,
        "funpay_get_chats" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(15) as usize;
            let chats = bridge.get_chats(limit.clamp(1, 50)).await?;
            Ok(chats)
        }
        "funpay_get_chat_history" => {
            let chat_id = args
                .get("chat_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing required argument 'chat_id'"))?;
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            bridge.get_chat_history(chat_id, limit.clamp(1, 50)).await
        }
        "funpay_get_orders" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            let orders = bridge.get_orders(limit.clamp(1, 100))?;
            Ok(serde_json::to_value(orders)?)
        }
        "funpay_send_message" => {
            let chat_id = args
                .get("chat_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing required argument 'chat_id'"))?;
            let text = args
                .get("text")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing required argument 'text'"))?;
            bridge.send_chat_message(chat_id, text).await
        }
        "plugins_list" => {
            let list = bridge.list_plugins();
            Ok(serde_json::to_value(list)?)
        }
        "plugins_toggle" => {
            let plugin_id = args
                .get("plugin_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing 'plugin_id'"))?;
            let enabled = args
                .get("enabled")
                .and_then(|v| v.as_bool())
                .ok_or_else(|| anyhow!("Missing 'enabled'"))?;
            let ok = bridge.toggle_plugin(plugin_id, enabled)?;
            Ok(json!({ "ok": ok, "plugin_id": plugin_id, "enabled": enabled }))
        }
        "plugins_reload" => {
            let plugin_id = args
                .get("plugin_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing 'plugin_id'"))?;
            let info = bridge.reload_plugin(plugin_id)?;
            Ok(serde_json::to_value(info)?)
        }
        "plugins_get_logs" => {
            let plugin_id = args
                .get("plugin_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing 'plugin_id'"))?;
            let logs = bridge.get_plugin_logs(plugin_id)?;
            Ok(serde_json::to_value(logs)?)
        }
        "plugins_validate_js" => {
            let code = args
                .get("code")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing 'code'"))?
                .to_string();
            let result = tokio::task::spawn_blocking(move || -> Result<Value> {
                let manifest = PluginManifest {
                    manifest_version: 2,
                    id: "com.noctilun.dryrun".to_string(),
                    name: "DryRun".to_string(),
                    version: "1.0.0".to_string(),
                    description: "MCP dry-run".to_string(),
                    author: "MCP".to_string(),
                    api_version: "2.0".to_string(),
                    min_app_version: "0.1.0".to_string(),
                    entry: "index.js".to_string(),
                    ..Default::default()
                };
                let host: Arc<dyn HostApi> = Arc::new(EphemeralValidateHost);
                let sandbox = PluginSandbox::new(manifest, host)?;
                match sandbox.run_entry(&code) {
                    Ok(()) => {
                        let schema = sandbox
                            .live_settings_schema()
                            .and_then(|s| serde_json::from_str::<Value>(&s).ok());
                        let logs = sandbox.logs_snapshot();
                        Ok(json!({
                            "valid": true,
                            "ui_schema": schema,
                            "logs": logs,
                        }))
                    }
                    Err(e) => Ok(json!({
                        "valid": false,
                        "error": e.to_string(),
                        "watchdog_tripped": sandbox.was_watchdog_tripped(),
                    })),
                }
            })
            .await??;
            Ok(result)
        }
        "storage_get_stats" => {
            let stats = bridge.get_sales_stats()?;
            Ok(serde_json::to_value(stats)?)
        }
        "funpay_get_lots" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(30) as usize;
            bridge.get_lots(limit.clamp(1, 100)).await
        }
        "funpay_get_reviews" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            bridge.get_reviews(limit.clamp(1, 50)).await
        }
        "funpay_reply_review" => {
            let order_id = args
                .get("order_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing required argument 'order_id'"))?;
            let text = args
                .get("text")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing required argument 'text'"))?;
            let rating = args.get("rating").and_then(|v| v.as_u64()).map(|n| n as u8);
            bridge.reply_review(order_id, text, rating).await
        }
        "funpay_search_orders" => {
            let query = args.get("query").and_then(|v| v.as_str());
            let status = args.get("status").and_then(|v| v.as_str());
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            let orders = bridge.search_orders(query, status, limit.clamp(1, 100))?;
            Ok(serde_json::to_value(orders)?)
        }
        "plugins_get_settings" => {
            let plugin_id = args
                .get("plugin_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing 'plugin_id'"))?;
            bridge.get_plugin_settings(plugin_id)
        }
        "plugins_set_setting" => {
            let plugin_id = args
                .get("plugin_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing 'plugin_id'"))?;
            let key = args
                .get("key")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("Missing 'key'"))?;
            let value = args.get("value").cloned().unwrap_or(Value::Null);
            bridge.set_plugin_setting(plugin_id, key, value)
        }
        other => Err(anyhow!("Unknown built-in MCP tool '{}'", other)),
    }
}
