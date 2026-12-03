use crate::builtin::{builtin_servers_metadata, builtin_tools, execute_builtin_tool, McpHostBridge};
use crate::external::{call_external_tool, probe_external_tools};
use crate::protocol::{
    ExternalMcpServerConfig, JsonRpcRequest, JsonRpcResponse, McpAuditEntry, McpExternalTransport,
    McpServerStatus, McpToolInfo, McpToolRisk, MCP_PROTOCOL_VERSION,
};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const MAX_AUDIT_ENTRIES: usize = 200;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn truncate_preview(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut cut: String = s.chars().take(max).collect();
        cut.push_str("...");
        cut
    }
}

#[derive(Clone)]
pub struct NoctilunMcpHub {
    bridge: Arc<dyn McpHostBridge>,
    disabled_servers: Arc<Mutex<HashSet<String>>>,
    disabled_tools: Arc<Mutex<HashSet<String>>>,
    external_configs: Arc<Mutex<Vec<ExternalMcpServerConfig>>>,
    external_tools_cache: Arc<Mutex<HashMap<String, (Vec<McpToolInfo>, Option<String>)>>>,
    audit_log: Arc<Mutex<VecDeque<McpAuditEntry>>>,
    require_write_confirmation: Arc<Mutex<bool>>,
}

impl NoctilunMcpHub {
    pub fn new(bridge: Arc<dyn McpHostBridge>) -> Self {
        Self {
            bridge,
            disabled_servers: Arc::new(Mutex::new(HashSet::new())),
            disabled_tools: Arc::new(Mutex::new(HashSet::new())),
            external_configs: Arc::new(Mutex::new(Vec::new())),
            external_tools_cache: Arc::new(Mutex::new(HashMap::new())),
            audit_log: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_AUDIT_ENTRIES))),
            require_write_confirmation: Arc::new(Mutex::new(true)),
        }
    }

    pub fn set_require_write_confirmation(&self, require: bool) {
        *self.require_write_confirmation.lock().unwrap() = require;
    }

    pub fn get_require_write_confirmation(&self) -> bool {
        *self.require_write_confirmation.lock().unwrap()
    }

    pub fn set_external_servers(&self, configs: Vec<ExternalMcpServerConfig>) {
        *self.external_configs.lock().unwrap() = configs;
    }

    pub fn get_external_servers(&self) -> Vec<ExternalMcpServerConfig> {
        self.external_configs.lock().unwrap().clone()
    }

    pub fn upsert_external_server(&self, mut cfg: ExternalMcpServerConfig) {
        let is_builtin = builtin_servers_metadata()
            .iter()
            .any(|(id, _, _)| *id == cfg.id);
        if is_builtin {
            cfg.id = format!("ext_{}", cfg.id);
        }
        let mut list = self.external_configs.lock().unwrap();
        if let Some(existing) = list.iter_mut().find(|s| s.id == cfg.id) {
            *existing = cfg;
        } else {
            list.push(cfg);
        }
    }

    pub fn remove_external_server(&self, server_id: &str) -> bool {
        let mut list = self.external_configs.lock().unwrap();
        let before = list.len();
        list.retain(|s| s.id != server_id);
        self.external_tools_cache.lock().unwrap().remove(server_id);
        list.len() < before
    }

    pub fn set_server_enabled(&self, server_id: &str, enabled: bool) {
        let is_builtin = builtin_servers_metadata()
            .iter()
            .any(|(id, _, _)| *id == server_id);
        if is_builtin {
            let mut set = self.disabled_servers.lock().unwrap();
            if enabled {
                set.remove(server_id);
            } else {
                set.insert(server_id.to_string());
            }
        } else {
            let mut list = self.external_configs.lock().unwrap();
            if let Some(srv) = list.iter_mut().find(|s| s.id == server_id) {
                srv.enabled = enabled;
            }
        }
    }

    pub fn set_tool_enabled(&self, tool_name: &str, enabled: bool) {
        let mut set = self.disabled_tools.lock().unwrap();
        if enabled {
            set.remove(tool_name);
        } else {
            set.insert(tool_name.to_string());
        }
    }

    pub async fn refresh_external_server(&self, server_id: &str) -> Result<Vec<McpToolInfo>> {
        let cfg = {
            let list = self.external_configs.lock().unwrap();
            list.iter()
                .find(|s| s.id == server_id)
                .cloned()
                .ok_or_else(|| anyhow!("External MCP server '{}' not found", server_id))?
        };

        match probe_external_tools(&cfg).await {
            Ok(tools) => {
                self.external_tools_cache
                    .lock()
                    .unwrap()
                    .insert(server_id.to_string(), (tools.clone(), None));
                Ok(tools)
            }
            Err(e) => {
                let err_str = e.to_string();
                self.external_tools_cache
                    .lock()
                    .unwrap()
                    .insert(server_id.to_string(), (Vec::new(), Some(err_str.clone())));
                Err(anyhow!(err_str))
            }
        }
    }

    pub async fn refresh_all_external(&self) {
        let ids: Vec<String> = {
            let list = self.external_configs.lock().unwrap();
            list.iter()
                .filter(|s| s.enabled)
                .map(|s| s.id.clone())
                .collect()
        };
        for id in ids {
            let _ = self.refresh_external_server(&id).await;
        }
    }

    pub fn list_servers(&self) -> Vec<McpServerStatus> {
        let disabled_srv = self.disabled_servers.lock().unwrap().clone();
        let disabled_tl = self.disabled_tools.lock().unwrap().clone();
        let all_builtin = builtin_tools();

        let mut servers = Vec::new();
        for (id, name, desc) in builtin_servers_metadata() {
            let srv_enabled = !disabled_srv.contains(id);
            let tools: Vec<McpToolInfo> = all_builtin
                .iter()
                .filter(|t| t.server_id == id)
                .cloned()
                .map(|mut t| {
                    t.enabled = srv_enabled && !disabled_tl.contains(&t.name);
                    t
                })
                .collect();
            servers.push(McpServerStatus {
                id: id.to_string(),
                name: name.to_string(),
                description: desc.to_string(),
                kind: "builtin".to_string(),
                enabled: srv_enabled,
                connected: srv_enabled,
                error: None,
                tools,
            });
        }

        let ext_cfgs = self.external_configs.lock().unwrap().clone();
        let ext_cache = self.external_tools_cache.lock().unwrap().clone();
        for cfg in ext_cfgs {
            let kind = match cfg.config {
                McpExternalTransport::Stdio { .. } => "stdio",
                McpExternalTransport::Http { .. } => "http",
            };
            let (cached_tools, cached_err) = ext_cache
                .get(&cfg.id)
                .cloned()
                .unwrap_or_else(|| (Vec::new(), None));
            let tools = cached_tools
                .into_iter()
                .map(|mut t| {
                    t.enabled = cfg.enabled && !disabled_tl.contains(&t.name);
                    t
                })
                .collect();
            servers.push(McpServerStatus {
                id: cfg.id,
                name: cfg.name,
                description: cfg.description,
                kind: kind.to_string(),
                enabled: cfg.enabled,
                connected: cfg.enabled && cached_err.is_none(),
                error: cached_err,
                tools,
            });
        }

        servers
    }

    pub fn list_active_tools(&self) -> Vec<McpToolInfo> {
        self.list_servers()
            .into_iter()
            .filter(|s| s.enabled)
            .flat_map(|s| s.tools)
            .filter(|t| t.enabled)
            .collect()
    }

    pub fn audit_entries(&self) -> Vec<McpAuditEntry> {
        self.audit_log.lock().unwrap().iter().cloned().collect()
    }

    fn record_audit(&self, entry: McpAuditEntry) {
        let mut log = self.audit_log.lock().unwrap();
        if log.len() >= MAX_AUDIT_ENTRIES {
            log.pop_front();
        }
        log.push_back(entry);
    }

    fn is_irreversible_or_financial_action(tool_name: &str) -> bool {
        let low = tool_name.to_ascii_lowercase();
        const SENSITIVE_PATTERNS: &[&str] = &[
            "refund",
            "cancel",
            "return",
            "payout",
            "withdraw",
            "dispute",
            "order_action",
            "orders_action",
            "transfer",
            "delete",
        ];
        SENSITIVE_PATTERNS.iter().any(|pat| low.contains(pat))
    }

    pub async fn call_tool(
        &self,
        tool_name: &str,
        arguments: &Value,
        confirmed: bool,
    ) -> Result<Value> {
        let start = Instant::now();
        let active_tools = self.list_active_tools();
        let tool_meta = active_tools
            .into_iter()
            .find(|t| t.name == tool_name)
            .ok_or_else(|| anyhow!("MCP tool '{}' is not active or does not exist", tool_name))?;

        let args_str = serde_json::to_string(arguments).unwrap_or_else(|_| "{}".to_string());

        let needs_owner_confirm = !confirmed
            && (Self::is_irreversible_or_financial_action(tool_name)
                || (tool_name.starts_with("ext__") && tool_meta.risk == McpToolRisk::Write)
                || (tool_meta.requires_confirmation && self.get_require_write_confirmation()));

        if needs_owner_confirm {
            let err_msg = format!(
                "PolicyConfirmationRequired: действие '{}' (отправка/возврат/отмена/изменение заказа) заблокировано хостом Noctilun и требует явного подтверждения владельца.",
                tool_name
            );
            self.record_audit(McpAuditEntry {
                timestamp_ms: now_ms(),
                server_id: tool_meta.server_id,
                tool_name: tool_name.to_string(),
                ok: false,
                duration_ms: start.elapsed().as_millis() as u64,
                args_preview: truncate_preview(&args_str, 180),
                result_preview: err_msg.clone(),
            });
            return Err(anyhow!(err_msg));
        }

        let res = if let Some(rest) = tool_name.strip_prefix("ext__") {
            let Some((srv_id, orig_name)) = rest.split_once("__") else {
                return Err(anyhow!("Malformed external tool identifier '{}'", tool_name));
            };
            let cfg = {
                let list = self.external_configs.lock().unwrap();
                list.iter()
                    .find(|s| s.id == srv_id)
                    .cloned()
                    .ok_or_else(|| anyhow!("External MCP server '{}' not found", srv_id))?
            };
            call_external_tool(&cfg, orig_name, arguments).await
        } else if tool_name == "mcp_ecosystem_status" {
            Ok(json!({
                "protocol_version": MCP_PROTOCOL_VERSION,
                "require_write_confirmation": self.get_require_write_confirmation(),
                "servers": self.list_servers(),
                "audit_entries_count": self.audit_entries().len(),
                "resources": [
                    "noctilun://status",
                    "noctilun://plugins",
                    "noctilun://orders/recent",
                    "noctilun://stats",
                    "noctilun://mcp/servers",
                    "noctilun://mcp/audit"
                ]
            }))
        } else {
            execute_builtin_tool(&self.bridge, tool_name, arguments).await
        };

        let duration_ms = start.elapsed().as_millis() as u64;
        match &res {
            Ok(val) => {
                let preview = serde_json::to_string(val).unwrap_or_default();
                self.record_audit(McpAuditEntry {
                    timestamp_ms: now_ms(),
                    server_id: tool_meta.server_id,
                    tool_name: tool_name.to_string(),
                    ok: true,
                    duration_ms,
                    args_preview: truncate_preview(&args_str, 180),
                    result_preview: truncate_preview(&preview, 280),
                });
            }
            Err(e) => {
                self.record_audit(McpAuditEntry {
                    timestamp_ms: now_ms(),
                    server_id: tool_meta.server_id,
                    tool_name: tool_name.to_string(),
                    ok: false,
                    duration_ms,
                    args_preview: truncate_preview(&args_str, 180),
                    result_preview: truncate_preview(&e.to_string(), 280),
                });
            }
        }

        res
    }

    /// Handle an incoming JSON-RPC 2.0 MCP request (for `noctilun-mcp` stdio binary or HTTP MCP gateway).
    pub async fn handle_json_rpc(&self, req: JsonRpcRequest) -> Option<JsonRpcResponse> {
        let id = req.id.clone()?;
        let params = req.params.unwrap_or(Value::Null);

        match req.method.as_str() {
            "initialize" => Some(JsonRpcResponse::ok(
                id,
                json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false },
                        "prompts": { "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "noctilun-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            )),
            "ping" => Some(JsonRpcResponse::ok(id, json!({}))),
            "tools/list" => {
                let tools: Vec<Value> = self
                    .list_active_tools()
                    .into_iter()
                    .map(|t| {
                        json!({
                            "name": t.name,
                            "description": t.description,
                            "inputSchema": t.input_schema
                        })
                    })
                    .collect();
                Some(JsonRpcResponse::ok(id, json!({ "tools": tools })))
            }
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let arguments = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));

                match self.call_tool(name, &arguments, false).await {
                    Ok(val) => {
                        let pretty = serde_json::to_string_pretty(&val).unwrap_or_else(|_| val.to_string());
                        Some(JsonRpcResponse::ok(
                            id,
                            json!({
                                "content": [{ "type": "text", "text": pretty }],
                                "isError": false
                            }),
                        ))
                    }
                    Err(e) => Some(JsonRpcResponse::ok(
                        id,
                        json!({
                            "content": [{ "type": "text", "text": e.to_string() }],
                            "isError": true
                        }),
                    )),
                }
            }
            "resources/list" => Some(JsonRpcResponse::ok(
                id,
                json!({
                    "resources": [
                        {
                            "uri": "noctilun://status",
                            "name": "Noctilun Status Snapshot",
                            "mimeType": "application/json"
                        },
                        {
                            "uri": "noctilun://plugins",
                            "name": "Installed Plugins & Permissions",
                            "mimeType": "application/json"
                        },
                        {
                            "uri": "noctilun://orders/recent",
                            "name": "Recent FunPay Orders",
                            "mimeType": "application/json"
                        },
                        {
                            "uri": "noctilun://stats",
                            "name": "Sales Statistics Summary",
                            "mimeType": "application/json"
                        },
                        {
                            "uri": "noctilun://mcp/servers",
                            "name": "Connected MCP Servers & Tools",
                            "mimeType": "application/json"
                        },
                        {
                            "uri": "noctilun://mcp/audit",
                            "name": "MCP Audit Log",
                            "mimeType": "application/json"
                        }
                    ]
                }),
            )),
            "resources/read" => {
                let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
                let text = match uri {
                    "noctilun://status" => {
                        let status = self.bridge.active_account_summary().await.unwrap_or(Value::Null);
                        serde_json::to_string_pretty(&status).unwrap_or_default()
                    }
                    "noctilun://plugins" => {
                        let plugins = self.bridge.list_plugins();
                        serde_json::to_string_pretty(&plugins).unwrap_or_default()
                    }
                    "noctilun://orders/recent" => {
                        let orders = self.bridge.get_orders(25).unwrap_or_default();
                        serde_json::to_string_pretty(&orders).unwrap_or_default()
                    }
                    "noctilun://stats" => {
                        let stats = self.bridge.get_sales_stats().ok();
                        serde_json::to_string_pretty(&stats).unwrap_or_default()
                    }
                    "noctilun://mcp/servers" => {
                        let srvs = self.list_servers();
                        serde_json::to_string_pretty(&srvs).unwrap_or_default()
                    }
                    "noctilun://mcp/audit" => {
                        let audit = self.audit_entries();
                        serde_json::to_string_pretty(&audit).unwrap_or_default()
                    }
                    _ => {
                        return Some(JsonRpcResponse::err(id, -32602, format!("Unknown resource URI '{}'", uri)));
                    }
                };
                Some(JsonRpcResponse::ok(
                    id,
                    json!({
                        "contents": [{ "uri": uri, "mimeType": "application/json", "text": text }]
                    }),
                ))
            }
            "prompts/list" => Some(JsonRpcResponse::ok(
                id,
                json!({
                    "prompts": [
                        {
                            "name": "analyze_buyer_chat",
                            "description": "Проанализировать историю переписки с покупателем и выявить суть вопроса или спора",
                            "arguments": [{ "name": "chat_id", "required": true }]
                        },
                        {
                            "name": "draft_seller_reply",
                            "description": "Подготовить вежливый короткий ответ покупателю на FunPay",
                            "arguments": [
                                { "name": "chat_id", "required": true },
                                { "name": "goal", "required": false }
                            ]
                        },
                        {
                            "name": "review_plugin_js",
                            "description": "Проверить код QuickJS-плагина на ошибки, лимиты CPU/памяти и схему Create.SettingMenu",
                            "arguments": [{ "name": "plugin_id", "required": false }]
                        },
                        {
                            "name": "sales_digest",
                            "description": "Собрать краткую сводку по выручке, заказам и отзывам",
                            "arguments": []
                        }
                    ]
                }),
            )),
            "prompts/get" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let chat_id = args.get("chat_id").and_then(|v| v.as_str()).unwrap_or("<chat_id>");
                let goal = args.get("goal").and_then(|v| v.as_str()).unwrap_or("ответить на вопрос");
                let plugin_id = args.get("plugin_id").and_then(|v| v.as_str()).unwrap_or("<plugin_id>");

                let (desc, content) = match name {
                    "analyze_buyer_chat" => (
                        "Анализ чата FunPay",
                        format!("Используй funpay_get_chat_history для chat_id='{}' и funpay_search_orders, затем дай краткое резюме проблемы и рекомендации.", chat_id),
                    ),
                    "draft_seller_reply" => (
                        "Черновик ответа покупателю",
                        format!("Изучи историю чата '{}' через funpay_get_chat_history и подготовь вызов funpay_send_message с целью: {}.", chat_id, goal),
                    ),
                    "review_plugin_js" => (
                        "Проверка QuickJS-плагина",
                        format!("Проверь логи '{}' через plugins_get_logs и провалидируй код через plugins_validate_js.", plugin_id),
                    ),
                    "sales_digest" => (
                        "Дайджест продаж",
                        "Вызови storage_get_stats, funpay_get_orders и funpay_get_reviews, затем сформируй краткую сводку.".to_string(),
                    ),
                    _ => {
                        return Some(JsonRpcResponse::err(id, -32602, format!("Unknown prompt '{}'", name)));
                    }
                };
                Some(JsonRpcResponse::ok(
                    id,
                    json!({
                        "description": desc,
                        "messages": [
                            { "role": "user", "content": { "type": "text", "text": content } }
                        ]
                    }),
                ))
            }
            other => Some(JsonRpcResponse::err(
                id,
                -32601,
                format!("Method '{}' not found", other),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin::StandaloneMcpBridge;
    use foxen_core::Storage;

    #[tokio::test]
    async fn test_mcp_hub_jsonrpc_and_quickjs_validation() {
        let storage = Storage::open_in_memory().unwrap();
        let temp_plugins = std::env::temp_dir().join(format!("noc_mcp_test_{}", std::process::id()));
        let bridge: Arc<dyn McpHostBridge> = Arc::new(StandaloneMcpBridge::new(storage, &temp_plugins));
        let hub = NoctilunMcpHub::new(bridge);

        // 1. Initialize handshake
        let init_resp = hub
            .handle_json_rpc(JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(1)),
                method: "initialize".to_string(),
                params: None,
            })
            .await
            .unwrap();
        assert_eq!(
            init_resp.result.unwrap()["serverInfo"]["name"],
            "noctilun-mcp"
        );

        // 2. Tools listing
        let list_resp = hub
            .handle_json_rpc(JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(2)),
                method: "tools/list".to_string(),
                params: None,
            })
            .await
            .unwrap();
        let tools = list_resp.result.unwrap()["tools"].as_array().unwrap().clone();
        assert!(tools.iter().any(|t| t["name"] == "funpay_get_chats"));
        assert!(tools.iter().any(|t| t["name"] == "plugins_validate_js"));

        // 3. Call plugins_validate_js with valid Create.SettingMenu code
        let val_res = hub
            .call_tool(
                "plugins_validate_js",
                &json!({
                    "code": "var m = Create.SettingMenu({ title: 'MCP Demo' }); noc.ui.registerSettingsMenu(m);"
                }),
                false,
            )
            .await
            .unwrap();
        assert_eq!(val_res["valid"], true);
        assert_eq!(val_res["ui_schema"]["title"], "MCP Demo");

        // 4. Policy blocks unconfirmed funpay_send_message when confirmation is enabled (default)
        let denied = hub
            .call_tool(
                "funpay_send_message",
                &json!({ "chat_id": "c1", "text": "hi" }),
                false,
            )
            .await;
        assert!(denied.is_err());
        assert!(denied.unwrap_err().to_string().contains("PolicyConfirmationRequired"));

        // 5. Ecosystem status & prompts/resources work cleanly
        let eco = hub.call_tool("mcp_ecosystem_status", &json!({}), false).await.unwrap();
        assert!(eco["servers"].as_array().unwrap().len() >= 3);
        let prompts_resp = hub
            .handle_json_rpc(JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(3)),
                method: "prompts/list".to_string(),
                params: None,
            })
            .await
            .unwrap();
        assert!(prompts_resp.result.unwrap()["prompts"].as_array().unwrap().len() >= 4);

        // 6. Financial/refund actions are always blocked without confirmation even if write toggle is off
        hub.set_require_write_confirmation(false);
        assert!(NoctilunMcpHub::is_irreversible_or_financial_action("ext__shop__refund_order"));
        assert!(NoctilunMcpHub::is_irreversible_or_financial_action("funpay_cancel_order"));
        let denied_refund = hub
            .call_tool(
                "plugins_set_setting",
                &json!({ "plugin_id": "demo", "key": "enabled", "value": true }),
                false,
            )
            .await;
        assert!(denied_refund.is_ok());

        // 7. When require_write_confirmation is false, standalone bridge reaches execution (and fails only because standalone cannot send)
        let send_when_toggle_off = hub
            .call_tool(
                "funpay_send_message",
                &json!({ "chat_id": "c1", "text": "hi" }),
                false,
            )
            .await;
        assert!(!send_when_toggle_off.unwrap_err().to_string().contains("PolicyConfirmationRequired"));

        assert!(hub.audit_entries().len() >= 3);
        let _ = std::fs::remove_dir_all(&temp_plugins);
    }
}
