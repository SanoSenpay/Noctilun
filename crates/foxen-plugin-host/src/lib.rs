pub mod installer;
pub mod manager;
pub mod manifest;
pub mod net_proxy;
pub mod permissions;
pub mod sandbox;
pub mod sanitize;
pub mod signature;

pub use installer::{PluginInstaller, PluginPackageInspection};
pub use manager::{PluginInfo, PluginManager};
pub use manifest::{
    PermissionDescriptor, PermissionRisk, PluginManifest, PluginPermissions, PluginUiConfig,
    SidebarUiConfig,
};
pub use net_proxy::{NetProxy, ProxyFetchRequest, ProxyFetchResponse};
pub use permissions::{PermissionDiff, PermissionGuard};
pub use sandbox::PluginSandbox;
pub use signature::PluginSignature;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginLogEntry {
    pub timestamp_ms: u64,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginOverlayState {
    pub plugin_id: String,
    pub title: String,
    pub page: Option<String>,
    pub html: Option<String>,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
}

/// Abstract interface exposed by the host application to plugins.
/// Plugin host does not depend on foxen-core directly, honoring dependency inversion.
#[async_trait]
pub trait HostApi: Send + Sync {
    /// Send a chat message on behalf of the user/plugin.
    async fn send_chat_message(&self, chat_id: &str, text: &str) -> anyhow::Result<()>;

    /// Show a native system notification.
    async fn show_notification(&self, title: &str, body: &str) -> anyhow::Result<()>;

    /// Read key from isolated plugin storage.
    async fn storage_get(&self, plugin_id: &str, key: &str) -> anyhow::Result<Option<String>>;

    /// Write key into isolated plugin storage.
    async fn storage_set(&self, plugin_id: &str, key: &str, value: &str) -> anyhow::Result<()>;

    /// Register a global keyboard shortcut.
    async fn register_shortcut(&self, shortcut: &str) -> anyhow::Result<()>;

    /// Retrieve user-approved permissions for an installed plugin (None = manifest required defaults).
    async fn get_granted_permissions(
        &self,
        _plugin_id: &str,
    ) -> anyhow::Result<Option<Vec<String>>> {
        Ok(None)
    }

    /// Push a live declarative UI tree update from a running plugin to the frontend.
    async fn emit_plugin_ui_update(
        &self,
        _plugin_id: &str,
        _schema_json: &str,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    /// Emit a structured log entry from a plugin sandbox (`info`, `error`, `warn`).
    async fn emit_plugin_log(
        &self,
        _plugin_id: &str,
        _level: &str,
        _message: &str,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    /// Forward an RPC payload from QuickJS out to the plugin's isolated `<iframe>`.
    async fn emit_plugin_custom_message(
        &self,
        _plugin_id: &str,
        _payload_json: &str,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    /// Notify frontend that plugin UI metadata (sidebar badge, overlay, theme, status) changed.
    async fn emit_plugin_state_changed(&self, _plugin_id: &str) -> anyhow::Result<()> {
        Ok(())
    }
}
