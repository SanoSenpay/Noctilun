use anyhow::Result;
use async_trait::async_trait;
use foxen_core::{AccountManager, OrderRecord, SalesStats, Storage};
use foxen_mcp::{
    builtin::{filter_orders_local, read_plugin_settings_kv, write_plugin_setting_kv},
    ExternalMcpServerConfig, McpHostBridge, NoctilunMcpHub,
};
use foxen_plugin_host::{PluginInfo, PluginLogEntry, PluginManager};
use foxen_secrets::SecretStore;
use funpay_client::FunPayClient;
use secrecy::ExposeSecret;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct TauriMcpBridge {
    pub storage: Storage,
    pub account_mgr: AccountManager,
    pub secret_store: Arc<dyn SecretStore>,
    pub funpay_client: Arc<FunPayClient>,
    pub plugin_mgr: PluginManager,
}

impl TauriMcpBridge {
    async fn resolve_active_credentials(&self) -> Result<(String, String)> {
        let active = self
            .account_mgr
            .active_account()
            .ok_or_else(|| anyhow::anyhow!("Нет активного аккаунта FunPay"))?;
        let secret_key = format!("account_{}", active.id);
        let secret = self
            .secret_store
            .get_secret(&secret_key)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Секрет аккаунта не найден в DPAPI/Keyring"))?;
        Ok((active.id, secret.expose_secret().to_string()))
    }
}

#[async_trait]
impl McpHostBridge for TauriMcpBridge {
    async fn active_account_summary(&self) -> Result<Value> {
        let active = self.account_mgr.active_account();
        let plugins = self.plugin_mgr.list_plugins();
        let active_plugins = plugins.iter().filter(|p| p.is_enabled && p.is_running).count();

        Ok(json!({
            "mode": "noctilun_desktop",
            "account": active.map(|a| json!({
                "id": a.id,
                "username": a.username,
                "balance_rub": a.balance_rub,
                "active_orders_count": a.active_orders_count,
            })),
            "active_plugins": active_plugins,
            "total_plugins": plugins.len(),
        }))
    }

    async fn get_chats(&self, limit: usize) -> Result<Value> {
        let (_id, key) = self.resolve_active_credentials().await?;
        let mut chats = self.funpay_client.get_chats(&key).await?;
        chats.truncate(limit);
        Ok(serde_json::to_value(chats)?)
    }

    async fn get_chat_history(&self, chat_id: &str, limit: usize) -> Result<Value> {
        let (_id, key) = self.resolve_active_credentials().await?;
        let details = self.funpay_client.get_chat_details(&key, chat_id).await?;
        let mut msgs = details.messages;
        if msgs.len() > limit {
            let start = msgs.len() - limit;
            msgs = msgs.split_off(start);
        }
        Ok(serde_json::to_value(msgs)?)
    }

    async fn send_chat_message(&self, chat_id: &str, text: &str) -> Result<Value> {
        let (_id, key) = self.resolve_active_credentials().await?;
        let msg = self.funpay_client.send_message(&key, chat_id, text).await?;
        Ok(serde_json::to_value(msg)?)
    }

    async fn get_lots(&self, limit: usize) -> Result<Value> {
        let (account_id, key) = self.resolve_active_credentials().await?;
        let mut lots = self.funpay_client.get_user_lots(&key, &account_id).await?;
        lots.truncate(limit);
        Ok(serde_json::to_value(lots)?)
    }

    async fn get_reviews(&self, limit: usize) -> Result<Value> {
        let (account_id, key) = self.resolve_active_credentials().await?;
        let mut reviews = self.funpay_client.get_user_reviews(&key, &account_id).await?;
        reviews.truncate(limit);
        Ok(serde_json::to_value(reviews)?)
    }

    async fn reply_review(&self, order_id: &str, text: &str, rating: Option<u8>) -> Result<Value> {
        let (_id, key) = self.resolve_active_credentials().await?;
        self.funpay_client
            .send_review_reply(&key, order_id, text, rating)
            .await?;
        Ok(json!({ "ok": true, "order_id": order_id, "text": text }))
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

pub fn load_mcp_settings_into_hub(storage: &Storage, hub: &NoctilunMcpHub) {
    if let Ok(Some(raw)) = storage.get_kv("mcp:external_servers") {
        if let Ok(cfgs) = serde_json::from_str::<Vec<ExternalMcpServerConfig>>(&raw) {
            hub.set_external_servers(cfgs);
        }
    }
    if let Ok(Some(raw)) = storage.get_kv("mcp:require_write_confirmation") {
        if let Ok(req) = serde_json::from_str::<bool>(&raw) {
            hub.set_require_write_confirmation(req);
        }
    }
}

pub fn save_mcp_external_servers(storage: &Storage, hub: &NoctilunMcpHub) -> Result<()> {
    let raw = serde_json::to_string(&hub.get_external_servers())?;
    storage.set_kv("mcp:external_servers", &raw)
}
