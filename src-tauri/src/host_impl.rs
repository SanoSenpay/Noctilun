use async_trait::async_trait;
use foxen_core::{AccountManager, Storage};
use foxen_plugin_host::HostApi;
use foxen_secrets::SecretStore;
use funpay_client::FunPayClient;
use secrecy::ExposeSecret;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

pub struct TauriHostApi {
    pub app: AppHandle,
    pub storage: Storage,
    pub secret_store: Arc<dyn SecretStore>,
    pub account_mgr: AccountManager,
    pub funpay_client: Arc<FunPayClient>,
}

#[async_trait]
impl HostApi for TauriHostApi {
    async fn send_chat_message(&self, chat_id: &str, text: &str) -> anyhow::Result<()> {
        let active = self
            .account_mgr
            .active_account()
            .ok_or_else(|| anyhow::anyhow!("Нет активного аккаунта FunPay"))?;

        let secret_key = format!("account_{}", active.id);
        let secret = self
            .secret_store
            .get_secret(&secret_key)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Секрет не найден в Windows Credential Manager"))?;

        let message = self.funpay_client.send_message(secret.expose_secret(), chat_id, text).await?;

        let _ = self.app.emit("chat://message", &message);
        Ok(())
    }

    async fn show_notification(&self, title: &str, body: &str) -> anyhow::Result<()> {
        crate::notifications::send_desktop_notification(&self.app, title, body);
        Ok(())
    }

    async fn storage_get(&self, plugin_id: &str, key: &str) -> anyhow::Result<Option<String>> {
        let storage_key = format!("plugin_{}:{}", plugin_id, key);
        self.storage.get_kv(&storage_key)
    }

    async fn storage_set(&self, plugin_id: &str, key: &str, value: &str) -> anyhow::Result<()> {
        let storage_key = format!("plugin_{}:{}", plugin_id, key);
        self.storage.set_kv(&storage_key, value)
    }

    async fn register_shortcut(&self, _shortcut: &str) -> anyhow::Result<()> {
        Ok(())
    }

    async fn get_granted_permissions(
        &self,
        plugin_id: &str,
    ) -> anyhow::Result<Option<Vec<String>>> {
        let key = format!("plugin:{}:granted_permissions", plugin_id);
        match self.storage.get_kv(&key)? {
            Some(raw) if !raw.trim().is_empty() => {
                let parsed: Vec<String> = serde_json::from_str(&raw)?;
                Ok(Some(parsed))
            }
            _ => Ok(None),
        }
    }

    async fn emit_plugin_ui_update(
        &self,
        plugin_id: &str,
        schema_json: &str,
    ) -> anyhow::Result<()> {
        let schema: serde_json::Value = serde_json::from_str(schema_json)?;
        let _ = self.app.emit(
            "plugin://ui_updated",
            serde_json::json!({
                "plugin_id": plugin_id,
                "schema": schema,
            }),
        );
        Ok(())
    }

    async fn emit_plugin_log(
        &self,
        plugin_id: &str,
        level: &str,
        message: &str,
    ) -> anyhow::Result<()> {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let _ = self.app.emit(
            "plugin://log",
            serde_json::json!({
                "plugin_id": plugin_id,
                "level": level,
                "message": message,
                "timestamp_ms": ts,
            }),
        );
        Ok(())
    }

    async fn emit_plugin_custom_message(
        &self,
        plugin_id: &str,
        payload_json: &str,
    ) -> anyhow::Result<()> {
        let payload: serde_json::Value =
            serde_json::from_str(payload_json).unwrap_or_else(|_| serde_json::Value::String(payload_json.to_string()));
        let _ = self.app.emit(
            "plugin://custom_message",
            serde_json::json!({
                "plugin_id": plugin_id,
                "payload": payload,
            }),
        );
        Ok(())
    }

    async fn emit_plugin_state_changed(&self, plugin_id: &str) -> anyhow::Result<()> {
        let _ = self.app.emit(
            "plugin://state_changed",
            serde_json::json!({
                "plugin_id": plugin_id,
            }),
        );
        Ok(())
    }
}
