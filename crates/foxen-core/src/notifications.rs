use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppNotification {
    pub id: String,
    pub title: String,
    pub body: String,
    pub action_url: Option<String>,
    pub account_id: Option<String>,
    pub created_at: u64,
}

impl AppNotification {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        Self {
            id: format!("notif_{}", now),
            title: title.into(),
            body: body.into(),
            action_url: None,
            account_id: None,
            created_at: now,
        }
    }
}
