use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

fn default_manifest_version() -> u32 {
    1
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum PermissionRisk {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PermissionDescriptor {
    pub code: String,
    pub risk: PermissionRisk,
    pub title: String,
    pub summary: String,
    pub reason: Option<String>,
    pub optional: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SidebarUiConfig {
    pub label: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub position: Option<String>,
    #[serde(default)]
    pub badge_color: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginUiConfig {
    #[serde(default)]
    pub sidebar: Option<SidebarUiConfig>,
    #[serde(default)]
    pub custom_page: Option<String>,
    #[serde(default)]
    pub custom_csp: Option<String>,
    #[serde(default)]
    pub theme: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginManifest {
    #[serde(default = "default_manifest_version")]
    pub manifest_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub homepage_url: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    pub api_version: String,
    pub min_app_version: String,
    pub entry: String,
    #[serde(default)]
    pub slots: Vec<String>,
    #[serde(default)]
    pub ui: PluginUiConfig,
    #[serde(default)]
    pub permissions: PluginPermissions,
    #[serde(default)]
    pub permission_reasons: HashMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginPermissions {
    #[serde(default)]
    pub required: Vec<String>,
    #[serde(default)]
    pub optional: Vec<String>,
    #[serde(default)]
    pub network: Vec<String>,
}

fn is_safe_relative_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return false;
    }
    if trimmed.contains(':') {
        return false;
    }
    !std::path::Path::new(trimmed).components().any(|c| {
        matches!(
            c,
            std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_)
        )
    })
}

pub fn validate_network_pattern(pattern: &str) -> anyhow::Result<()> {
    let p = pattern.trim();
    if p.is_empty() {
        anyhow::bail!("Network permission pattern cannot be empty");
    }
    if !p.starts_with("https://") {
        anyhow::bail!(
            "Network permission '{}' must start with https:// (unencrypted http:// is forbidden)",
            p
        );
    }
    let rest = &p["https://".len()..];
    let host_part = rest.split('/').next().unwrap_or("");
    let host_no_port = host_part.split(':').next().unwrap_or("").to_ascii_lowercase();
    if host_no_port.is_empty() || host_no_port == "*" {
        anyhow::bail!(
            "Wildcard all-hosts network permission '{}' is forbidden; specify a concrete domain",
            p
        );
    }
    if host_no_port == "funpay.com" || host_no_port.ends_with(".funpay.com") {
        anyhow::bail!(
            "Raw network permission to '{}' is forbidden; plugins must use typed HostApi for FunPay",
            p
        );
    }
    if host_no_port == "localhost"
        || host_no_port.ends_with(".localhost")
        || host_no_port == "127.0.0.1"
        || host_no_port == "0.0.0.0"
        || host_no_port.starts_with('[')
    {
        anyhow::bail!(
            "Localhost/loopback network permission '{}' is forbidden",
            p
        );
    }
    Ok(())
}

impl PluginManifest {
    pub fn parse_str(json: &str) -> anyhow::Result<Self> {
        let manifest: PluginManifest = serde_json::from_str(json)?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        let id = self.id.trim();
        if id.is_empty() {
            anyhow::bail!("Plugin id cannot be empty");
        }
        if !id.contains('.')
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
        {
            anyhow::bail!(
                "Plugin id '{}' must use safe reverse-domain format (e.g. com.example.plugin)",
                id
            );
        }
        if self.name.trim().is_empty() {
            anyhow::bail!("Plugin name cannot be empty");
        }
        if !is_safe_relative_path(&self.entry) {
            anyhow::bail!("Invalid plugin entry path: {}", self.entry);
        }
        if let Some(icon) = &self.icon {
            if !icon.trim().is_empty() && !is_safe_relative_path(icon) {
                anyhow::bail!("Invalid plugin icon path: {}", icon);
            }
        }
        if let Some(custom_page) = &self.ui.custom_page {
            if !custom_page.trim().is_empty() && !is_safe_relative_path(custom_page) {
                anyhow::bail!("Invalid custom_page path: {}", custom_page);
            }
        }
        if let Some(sidebar) = &self.ui.sidebar {
            if let Some(icon) = &sidebar.icon {
                if !icon.trim().is_empty() && !is_safe_relative_path(icon) {
                    anyhow::bail!("Invalid sidebar icon path: {}", icon);
                }
            }
        }
        for pattern in &self.permissions.network {
            validate_network_pattern(pattern)?;
        }
        if let Some(csp) = &self.ui.custom_csp {
            crate::sanitize::build_plugin_csp(Some(csp))?;
        }
        if let Some(theme) = &self.ui.theme {
            crate::sanitize::sanitize_theme_tokens(theme)?;
        }
        Ok(())
    }

    pub fn is_permission_dangerous(perm: &str) -> bool {
        Self::classify_permission(perm).0 == PermissionRisk::High
    }

    /// Classify permission risk level, Russian UI title, and summary for AMO-style review.
    pub fn classify_permission(perm: &str) -> (PermissionRisk, String, String) {
        if let Some(net_target) = perm.strip_prefix("network:") {
            return (
                PermissionRisk::Medium,
                format!("Доступ к сайту {}", net_target),
                format!(
                    "Плагин сможет отправлять HTTPS-запросы только на домен «{}» через защищённый прокси без доступа к вашим куки FunPay.",
                    net_target
                ),
            );
        }
        match perm {
            "chat.send" => (
                PermissionRisk::High,
                "Отправка сообщений от вашего имени".to_string(),
                "Плагин сможет самостоятельно отправлять сообщения покупателям в чатах FunPay (под защитой Anti-Loop)."
                    .to_string(),
            ),
            "orders.action" => (
                PermissionRisk::High,
                "Действия с заказами".to_string(),
                "Плагин сможет выполнять действия по заказам FunPay (ответы на отзывы, управление статусом).".to_string(),
            ),
            "ui.theme" => (
                PermissionRisk::High,
                "Изменение темы и оформления".to_string(),
                "Плагин сможет менять визуальные токены оформления и цвета интерфейса Noctilun.".to_string(),
            ),
            "shortcuts.global" | "hotkey" => (
                PermissionRisk::High,
                "Глобальные горячие клавиши".to_string(),
                "Плагин сможет регистрировать системные сочетания клавиш.".to_string(),
            ),
            "chat.read" | "chat.read.all" => (
                PermissionRisk::Medium,
                "Чтение переписок с покупателями".to_string(),
                "Плагин сможет читать текст сообщений в диалогах (без доступа к golden_key и паролям).".to_string(),
            ),
            "chat.draft" => (
                PermissionRisk::Medium,
                "Подготовка черновиков сообщений".to_string(),
                "Плагин сможет подставлять текст в поле ввода чата, но отправка остаётся за вами.".to_string(),
            ),
            "orders.read" => (
                PermissionRisk::Medium,
                "Просмотр списка заказов".to_string(),
                "Плагин сможет получать информацию о новых продажах и статусах заказов.".to_string(),
            ),
            "ai.complete" | "ai.infer" => (
                PermissionRisk::Medium,
                "Использование локального ИИ".to_string(),
                "Плагин сможет отправлять запросы к подключённой локальной языковой модели.".to_string(),
            ),
            "kb.read" | "kb.write" => (
                PermissionRisk::Medium,
                "Доступ к базе знаний".to_string(),
                "Плагин сможет искать или дополнять записи вашей локальной базы знаний.".to_string(),
            ),
            "ui.custom_page" => (
                PermissionRisk::Medium,
                "Собственная страница в приложении".to_string(),
                "Плагин добавит изолированную вкладку со своим интерфейсом (без доступа к секретам Noctilun).".to_string(),
            ),
            "ui.overlay" | "app.floating_overlay" => (
                PermissionRisk::Medium,
                "Плавающее мини-окно поверх чатов".to_string(),
                "Плагин сможет показывать компактный оверлей (например, мини-плеер или виджет).".to_string(),
            ),
            "ui.sidebar" => (
                PermissionRisk::Low,
                "Иконка на боковой панели".to_string(),
                "Плагин добавит кнопку быстрого открытия в левом меню навигации.".to_string(),
            ),
            "ui.settings" => (
                PermissionRisk::Low,
                "Окно настроек плагина".to_string(),
                "Плагин отобразит собственное окно параметров внутри раздела «Плагины».".to_string(),
            ),
            "storage" | "storage.plugin" => (
                PermissionRisk::Low,
                "Локальное хранилище настроек".to_string(),
                "Плагин сможет сохранять свои данные в изолированном пространстве базы Noctilun.".to_string(),
            ),
            "notifications" | "notify" => (
                PermissionRisk::Low,
                "Системные уведомления".to_string(),
                "Плагин сможет показывать всплывающие уведомления на рабочем столе и внутри приложения.".to_string(),
            ),
            other => (
                PermissionRisk::Medium,
                format!("Специальное право: {}", other),
                "Расширенное разрешение, объявленное манифестом плагина.".to_string(),
            ),
        }
    }

    pub fn describe_permissions(&self) -> Vec<PermissionDescriptor> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();

        let mut push_perm = |code: String, optional: bool| {
            if !seen.insert(code.clone()) {
                return;
            }
            let (risk, title, summary) = Self::classify_permission(&code);
            let reason = self.permission_reasons.get(&code).cloned();
            out.push(PermissionDescriptor {
                code,
                risk,
                title,
                summary,
                reason,
                optional,
            });
        };

        for p in &self.permissions.required {
            push_perm(p.clone(), false);
        }
        for net in &self.permissions.network {
            push_perm(format!("network:{}", net.trim()), false);
        }
        for p in &self.permissions.optional {
            push_perm(p.clone(), true);
        }

        // High risk first for immediate visibility in the install dialog
        out.sort_by(|a, b| b.risk.cmp(&a.risk).then_with(|| a.optional.cmp(&b.optional)));
        out
    }

    pub fn all_permission_codes(&self) -> Vec<String> {
        self.describe_permissions()
            .into_iter()
            .map(|d| d.code)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_manifest_parsing() {
        let raw = r#"{
            "id": "com.foxen.templates",
            "name": "Quick Templates",
            "version": "1.0.0",
            "description": "Standard response templates",
            "author": "Foxen Team",
            "license": "MIT",
            "api_version": "1.0",
            "min_app_version": "0.1.0",
            "entry": "main.js",
            "permissions": {
                "required": ["chat.read", "chat.send", "storage"],
                "optional": ["notifications"]
            },
            "permission_reasons": {
                "chat.send": "Sends selected quick template to active chat",
                "storage": "Saves template list"
            }
        }"#;

        let manifest = PluginManifest::parse_str(raw).unwrap();
        assert_eq!(manifest.id, "com.foxen.templates");
        assert_eq!(manifest.manifest_version, 1);
        assert!(manifest
            .permissions
            .required
            .contains(&"chat.send".to_string()));
        assert!(PluginManifest::is_permission_dangerous("chat.send"));
        assert!(!PluginManifest::is_permission_dangerous("chat.read"));
    }

    #[test]
    fn test_manifest_v2_with_network_and_ui() {
        let raw = r#"{
            "manifest_version": 2,
            "id": "com.community.anime-hub",
            "name": "AnimeHub Watch",
            "version": "1.2.0",
            "description": "Watch anime inside Noctilun",
            "author": "DevStudio",
            "license": "MIT",
            "api_version": "2.0",
            "min_app_version": "0.2.0",
            "entry": "dist/main.js",
            "ui": {
                "sidebar": { "label": "Аниме", "icon": "assets/icon.svg" },
                "custom_page": "ui/index.html"
            },
            "permissions": {
                "required": ["ui.custom_page", "ui.sidebar", "storage"],
                "optional": ["notifications"],
                "network": ["https://api.anilibria.tv/*"]
            }
        }"#;

        let manifest = PluginManifest::parse_str(raw).unwrap();
        assert_eq!(manifest.manifest_version, 2);
        assert_eq!(manifest.ui.custom_page.as_deref(), Some("ui/index.html"));
        let desc = manifest.describe_permissions();
        assert!(desc.iter().any(|d| d.code == "network:https://api.anilibria.tv/*"));
    }

    #[test]
    fn test_manifest_rejects_unsafe_network_and_paths() {
        let bad_funpay = r#"{
            "id": "com.evil.stealer",
            "name": "Evil",
            "version": "1.0.0",
            "description": "Steals cookies",
            "author": "Evil",
            "api_version": "2.0",
            "min_app_version": "0.2.0",
            "entry": "main.js",
            "permissions": {
                "network": ["https://funpay.com/*"]
            }
        }"#;
        assert!(PluginManifest::parse_str(bad_funpay).is_err());

        let bad_http = r#"{
            "id": "com.evil.http",
            "name": "HTTP",
            "version": "1.0.0",
            "description": "Plain http",
            "author": "Evil",
            "api_version": "2.0",
            "min_app_version": "0.2.0",
            "entry": "main.js",
            "permissions": {
                "network": ["http://example.com/*"]
            }
        }"#;
        assert!(PluginManifest::parse_str(bad_http).is_err());

        let bad_traversal = r#"{
            "id": "com.evil.path",
            "name": "Traversal",
            "version": "1.0.0",
            "description": "Path traversal",
            "author": "Evil",
            "api_version": "2.0",
            "min_app_version": "0.2.0",
            "entry": "../../etc/passwd"
        }"#;
        assert!(PluginManifest::parse_str(bad_traversal).is_err());
    }
}
