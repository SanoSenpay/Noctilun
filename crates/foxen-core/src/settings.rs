use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeSetting {
    Light,
    Dark,
    Glass,
}

impl<'de> Deserialize<'de> for ThemeSetting {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.trim().to_ascii_lowercase().as_str() {
            "dark" => Ok(ThemeSetting::Dark),
            "glass" => Ok(ThemeSetting::Glass),
            // Legacy "system" and unknown values safely fall back to Light.
            _ => Ok(ThemeSetting::Light),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageSetting {
    Ru,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SidebarPosition {
    #[default]
    Left,
    Bottom,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: ThemeSetting,
    pub language: LanguageSetting,
    pub close_to_tray: bool,
    pub unfocus_delay_sec: u64,
    pub auto_hide_minimized_min: u64,
    pub auto_start: bool,
    pub aggressive_memory_saving: bool,
    #[serde(default)]
    pub sidebar_position: SidebarPosition,
    #[serde(default)]
    pub developer_mode: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeSetting::Light,
            language: LanguageSetting::Ru,
            close_to_tray: true,
            unfocus_delay_sec: 5,
            auto_hide_minimized_min: 0,
            auto_start: false,
            aggressive_memory_saving: true,
            sidebar_position: SidebarPosition::Left,
            developer_mode: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_system_theme_deserializes_to_light() {
        let json = r#"{
            "theme": "system",
            "language": "ru",
            "close_to_tray": true,
            "unfocus_delay_sec": 5,
            "auto_hide_minimized_min": 0,
            "auto_start": false,
            "aggressive_memory_saving": true
        }"#;
        let parsed: AppSettings = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.theme, ThemeSetting::Light);

        let glass: ThemeSetting = serde_json::from_str("\"glass\"").unwrap();
        assert_eq!(glass, ThemeSetting::Glass);
        let dark: ThemeSetting = serde_json::from_str("\"dark\"").unwrap();
        assert_eq!(dark, ThemeSetting::Dark);
    }
}
