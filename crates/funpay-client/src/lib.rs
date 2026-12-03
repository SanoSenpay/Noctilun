pub mod safety;

pub use safety::{
    ActionType, AntiLoopSuppressor, BucketConfig, ChallengeType, CircuitBreaker,
    CircuitState, CircuitStateSnapshot, GaussianJitter, SafetyConfig, SafetyError,
    SafetyGuardrails, TokenBucket, TokenBucketRateLimiter, TypingSimulator, WafInspector,
};

use anyhow::{anyhow, Result};
use chrono::{Datelike, Local, NaiveDate, NaiveTime, TimeZone};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

fn default_currency() -> String {
    "₽".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AccountProfile {
    pub id: String,
    pub username: String,
    pub avatar_url: Option<String>,
    pub balance_rub: f64,
    #[serde(default = "default_currency")]
    pub currency: String,
    pub active_orders_count: u32,
    pub unread_chats_count: u32,
    pub is_online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayChatSummary {
    pub id: String,
    pub peer_username: String,
    pub last_message: String,
    pub unread: bool,
    pub timestamp_str: String,
    pub peer_avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayMessage {
    pub id: String,
    pub chat_id: String,
    pub sender: String,
    pub text: String,
    pub timestamp: String,
    pub is_outgoing: bool,
    pub image_url: Option<String>,
    #[serde(default)]
    pub is_system: bool,
    #[serde(default)]
    pub is_autoreply: bool,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub badge: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatDetails {
    pub messages: Vec<FunPayMessage>,
    pub peer_status: String,
    pub is_online: bool,
    #[serde(default)]
    pub has_more_history: bool,
    #[serde(default)]
    pub oldest_message_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatHistoryPage {
    pub messages: Vec<FunPayMessage>,
    pub has_more: bool,
    pub oldest_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayOrderSummary {
    pub id: String,
    pub title: String,
    pub buyer: String,
    #[serde(default)]
    pub buyer_avatar_url: Option<String>,
    pub price_rub: f64,
    #[serde(default = "default_currency")]
    pub currency: String,
    pub status: String,
    pub date: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayLotRecord {
    pub id: String,
    pub category: String,
    #[serde(default)]
    pub node_id: Option<String>,
    pub title: String,
    pub price_text: String,
    pub amount_text: Option<String>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayLotFieldOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayLotFieldCondition {
    pub id: String,
    #[serde(default)]
    pub list: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayLotFormField {
    pub name: String,
    pub label: String,
    pub field_type: String,
    pub value: String,
    pub placeholder: Option<String>,
    pub options: Vec<FunPayLotFieldOption>,
    pub required: bool,
    #[serde(default)]
    pub field_id: Option<String>,
    #[serde(default)]
    pub conditions: Vec<FunPayLotFieldCondition>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayLotEditForm {
    pub offer_id: String,
    pub node_id: String,
    pub category_name: String,
    pub csrf_token: String,
    pub form_created_at: String,
    pub raw_fields: std::collections::BTreeMap<String, String>,
    pub fields: Vec<FunPayLotFormField>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayLotSaveResult {
    pub ok: bool,
    pub offer_id: Option<String>,
    pub url: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayReviewRecord {
    pub id: String,
    pub author: String,
    pub avatar_url: Option<String>,
    pub rating: u8,
    pub text: String,
    pub date_str: String,
    pub seller_reply: Option<String>,
    pub product_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunPayUserProfile {
    pub user_id: String,
    pub username: String,
    pub avatar_url: Option<String>,
    pub cover_url: Option<String>,
    pub status_text: String,
    pub is_online: bool,
    pub registered_at: Option<String>,
    pub registered_ago: Option<String>,
    pub rating_value: Option<f64>,
    pub reviews_count: Option<u32>,
    pub rating_distribution: Vec<u8>,
    pub lots: Vec<FunPayLotRecord>,
    pub reviews: Vec<FunPayReviewRecord>,
}

#[derive(Debug, Clone, Default)]
pub struct FunPaySession {
    pub user_id: u64,
    pub username: String,
    pub csrf_token: String,
    pub phpsessid: Option<String>,
    pub cookies: std::collections::BTreeMap<String, String>,
    pub last_chat_tag: Option<String>,
    pub last_order_tag: Option<String>,
    pub chat_node_tags: std::collections::HashMap<String, String>,
    pub last_refreshed: Option<std::time::Instant>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunnerUpdates {
    pub chats: Vec<FunPayChatSummary>,
    pub new_messages: Vec<FunPayMessage>,
    pub active_orders_count: Option<u32>,
}

static SESSIONS: std::sync::LazyLock<tokio::sync::RwLock<std::collections::HashMap<String, FunPaySession>>> =
    std::sync::LazyLock::new(|| tokio::sync::RwLock::new(std::collections::HashMap::new()));

static PEER_STATUS_CACHE: std::sync::LazyLock<
    tokio::sync::RwLock<std::collections::HashMap<String, (String, bool, std::time::Instant)>>,
> = std::sync::LazyLock::new(|| tokio::sync::RwLock::new(std::collections::HashMap::new()));

static PEER_USER_ID_CACHE: std::sync::LazyLock<
    tokio::sync::RwLock<std::collections::HashMap<String, (String, std::time::Instant)>>,
> = std::sync::LazyLock::new(|| tokio::sync::RwLock::new(std::collections::HashMap::new()));

pub struct FunPayClient {
    http: reqwest::Client,
    pub safety: Arc<SafetyGuardrails>,
    refresh_lock: Arc<tokio::sync::Mutex<()>>,
}

impl Default for FunPayClient {
    fn default() -> Self {
        Self::new()
    }
}

impl FunPayClient {
    pub fn new() -> Self {
        Self::with_safety(Arc::new(SafetyGuardrails::default()))
    }

    pub fn with_safety(safety: Arc<SafetyGuardrails>) -> Self {
        // A single long-lived client is intended to be shared process-wide
        // (managed Tauri state). HTTP/1.1 keep-alive with bounded idle timeout
        // avoids Cloudflare HTTP/2 idle stream resets on Windows (`error sending request for url`).
        let http = reqwest::Client::builder()
            .http1_only()
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(10))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36")
            .pool_max_idle_per_host(8)
            .pool_idle_timeout(std::time::Duration::from_secs(20))
            .tcp_keepalive(std::time::Duration::from_secs(30))
            .tcp_nodelay(true)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            http,
            safety,
            refresh_lock: Arc::new(tokio::sync::Mutex::new(())),
        }
    }

    fn is_transient_transport_err(err: &reqwest::Error) -> bool {
        err.is_connect() || err.is_request() || err.is_timeout() || err.is_body()
    }

    pub fn safety(&self) -> &SafetyGuardrails {
        &self.safety
    }

    /// Helper to extract account key identifier for per-account rate limiter buckets.
    fn account_key(golden_key: &str) -> &str {
        if golden_key.starts_with("mock_") || golden_key.starts_with("demo_") {
            golden_key
        } else {
            &golden_key[..golden_key.len().min(12)]
        }
    }

    /// Authenticate using golden_key cookie and fetch current user profile.
    pub async fn authenticate(&self, golden_key: &str) -> Result<AccountProfile> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.is_empty() {
            return Err(anyhow!("golden_key не может быть пустым"));
        }

        let account_key = Self::account_key(trimmed_key);

        // Pre-flight safety checks
        self.safety
            .circuit_breaker
            .check_permission()
            .await
            .map_err(|e| anyhow!("{e}"))?;

        self.safety
            .rate_limiter
            .acquire(account_key, ActionType::GeneralHttp)
            .await;

        // Support demo/mock keys for offline development and UI testing
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            let suffix = trimmed_key.trim_start_matches("mock_").trim_start_matches("demo_");
            let username = if suffix.is_empty() {
                "NoctilunSeller_Pro".to_string()
            } else {
                format!("Seller_{}", suffix)
            };

            return Ok(AccountProfile {
                id: format!("demo_{}", if suffix.is_empty() { "1001" } else { suffix }),
                username,
                avatar_url: Some("/avatar.png".to_string()),
                balance_rub: 14850.00,
                currency: "₽".to_string(),
                active_orders_count: 3,
                unread_chats_count: 2,
                is_online: true,
            });
        }

        let resp = self
            .http
            .get("https://funpay.com/")
            .header(reqwest::header::COOKIE, format!("golden_key={}; cookie_prefs=1", trimmed_key))
            .send()
            .await?;

        let status = resp.status();
        let mut resp_cookies = std::collections::BTreeMap::new();
        Self::extract_set_cookies(resp.headers(), &mut resp_cookies);
        let body = resp.text().await.unwrap_or_default();

        if let Some(challenge) = WafInspector::inspect_response(status, &body) {
            self.safety
                .circuit_breaker
                .trip(format!("Platform challenge/block: {:?}", challenge))
                .await;
            return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
        }

        if !status.is_success() {
            self.safety.handle_response_error(status.as_u16(), &body).await;
            return Err(anyhow!("Ошибка FunPay: HTTP status {}", status));
        }

        self.safety.circuit_breaker.record_success().await;
        let profile = Self::parse_profile_html(&body)?;

        // Seed session cache from the already-fetched homepage response so follow-up calls
        // don't hit funpay.com/ a second time.
        let (app_uid, csrf_token, app_username) = Self::extract_page_identity(&body);
        let resolved_uid = if app_uid > 0 {
            app_uid
        } else {
            profile.id.parse::<u64>().unwrap_or(0)
        };
        let resolved_name = if !profile.username.is_empty() && profile.username != "FunPay Seller" {
            profile.username.clone()
        } else {
            app_username
        };
        if resolved_uid > 0 && !csrf_token.is_empty() {
            let mut w = SESSIONS.write().await;
            let mut session = w.get(trimmed_key).cloned().unwrap_or_default();
            session.user_id = resolved_uid;
            if !resolved_name.is_empty() {
                session.username = resolved_name;
            }
            session.csrf_token = csrf_token;
            for (k, v) in resp_cookies {
                if k == "PHPSESSID" {
                    session.phpsessid = Some(v.clone());
                }
                session.cookies.insert(k, v);
            }
            session.last_refreshed = Some(std::time::Instant::now());
            w.insert(trimmed_key.to_string(), session);
        }

        Ok(profile)
    }

    /// Retrieve chat list for account.
    pub async fn get_chats(&self, golden_key: &str) -> Result<Vec<FunPayChatSummary>> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.is_empty() {
            return Err(anyhow!("golden_key не может быть пустым"));
        }

        let account_key = Self::account_key(trimmed_key);

        // Pre-flight safety checks
        self.safety
            .circuit_breaker
            .check_permission()
            .await
            .map_err(|e| anyhow!("{e}"))?;

        self.safety
            .rate_limiter
            .acquire(account_key, ActionType::PollChats)
            .await;

        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            return Ok(Self::mock_chats());
        }

        let session = self.ensure_session(trimmed_key).await.ok();
        let cookie_header = session
            .as_ref()
            .map(|s| Self::build_cookie_header(trimmed_key, s))
            .unwrap_or_else(|| format!("golden_key={}; cookie_prefs=1", trimmed_key));

        let mut resp_res = self
            .http
            .get("https://funpay.com/chat/")
            .header(reqwest::header::COOKIE, &cookie_header)
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .send()
            .await;
        if let Err(ref err) = resp_res {
            if Self::is_transient_transport_err(err) {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                resp_res = self
                    .http
                    .get("https://funpay.com/chat/")
                    .header(reqwest::header::COOKIE, &cookie_header)
                    .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
                    .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
                    .send()
                    .await;
            }
        }
        let resp = resp_res?;

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();

        if let Some(challenge) = WafInspector::inspect_response(status, &body) {
            self.safety
                .circuit_breaker
                .trip(format!("Platform challenge/block: {:?}", challenge))
                .await;
            return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
        }

        if !status.is_success() {
            self.safety.handle_response_error(status.as_u16(), &body).await;
            return Err(anyhow!("Ошибка FunPay chat: HTTP status {}", status));
        }

        self.safety.circuit_breaker.record_success().await;
        Self::parse_chats_html(&body)
    }

    fn extract_set_cookies(
        headers: &reqwest::header::HeaderMap,
        cookies: &mut std::collections::BTreeMap<String, String>,
    ) {
        for c in headers.get_all(reqwest::header::SET_COOKIE) {
            if let Ok(s) = c.to_str() {
                if let Some(cookie) = s.split(';').next() {
                    if let Some((k, v)) = cookie.split_once('=') {
                        let k = k.trim();
                        let v = v.trim();
                        if !k.is_empty() && k != "golden_key" && v != "deleted" && !v.is_empty() {
                            cookies.insert(k.to_string(), v.to_string());
                        }
                    }
                }
            }
        }
    }

    fn build_cookie_header(
        golden_key: &str,
        session: &FunPaySession,
    ) -> String {
        let mut cookie_map = session.cookies.clone();
        cookie_map.insert("golden_key".to_string(), golden_key.trim().to_string());
        cookie_map.entry("cookie_prefs".to_string()).or_insert_with(|| "1".to_string());
        if let Some(php) = &session.phpsessid {
            cookie_map.entry("PHPSESSID".to_string()).or_insert_with(|| php.clone());
        }
        cookie_map
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn extract_user_id_from_href(href: &str) -> u64 {
        href.split("/users/")
            .nth(1)
            .and_then(|part| part.split('/').next())
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0)
    }

    fn extract_page_identity(html: &str) -> (u64, String, String) {
        let document = Html::parse_document(html);

        let body_sel = Selector::parse("body, html, [data-app-data]").unwrap();
        let mut uid_val = 0u64;
        let mut tok_val = String::new();

        for el in document.select(&body_sel) {
            if let Some(app_data_str) = el.value().attr("data-app-data") {
                if let Ok(json_data) = serde_json::from_str::<serde_json::Value>(app_data_str) {
                    if uid_val == 0 {
                        if let Some(uid) = json_data.get("userId") {
                            if let Some(num) = uid.as_u64() {
                                uid_val = num;
                            } else if let Some(s) = uid.as_str() {
                                uid_val = s.parse::<u64>().unwrap_or(0);
                            }
                        }
                    }
                    if tok_val.is_empty() {
                        if let Some(tok) = json_data.get("csrf-token").and_then(|t| t.as_str()) {
                            tok_val = tok.to_string();
                        }
                    }
                }
            }
        }

        if tok_val.is_empty() {
            if let Some(tok) = Self::extract_csrf_token(html) {
                tok_val = tok;
            }
        }

        if uid_val == 0 {
            let user_link_sel = Selector::parse("a.user-link[href*='/users/'], .navbar-right a[href*='/users/']").unwrap();
            if let Some(link) = document.select(&user_link_sel).next() {
                if let Some(href) = link.value().attr("href") {
                    uid_val = Self::extract_user_id_from_href(href);
                }
            }
        }

        let name_sel = Selector::parse(".user-link-name").unwrap();
        let uname = document
            .select(&name_sel)
            .next()
            .map(|el| el.text().collect::<Vec<_>>().join(" ").trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_default();

        (uid_val, tok_val, uname)
    }

    pub async fn ensure_session(&self, golden_key: &str) -> Result<FunPaySession> {
        let trimmed_key = golden_key.trim();
        {
            let r = SESSIONS.read().await;
            if let Some(s) = r.get(trimmed_key) {
                if let Some(refreshed) = s.last_refreshed {
                    let valid_identity = trimmed_key.starts_with("mock_")
                        || trimmed_key.starts_with("demo_")
                        || s.user_id > 0;
                    if refreshed.elapsed() < std::time::Duration::from_secs(2400)
                        && !s.csrf_token.is_empty()
                        && valid_identity
                    {
                        return Ok(s.clone());
                    }
                }
            }
        }

        self.refresh_session(trimmed_key).await
    }

    pub async fn refresh_session(&self, golden_key: &str) -> Result<FunPaySession> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.is_empty() {
            return Err(anyhow!("golden_key не может быть пустым"));
        }

        // Singleflight: coalesce concurrent refreshes onto one homepage request.
        let _guard = self.refresh_lock.lock().await;

        // Re-check cache after acquiring lock in case another task just refreshed it.
        {
            let r = SESSIONS.read().await;
            if let Some(s) = r.get(trimmed_key) {
                if let Some(refreshed) = s.last_refreshed {
                    let valid_identity = trimmed_key.starts_with("mock_")
                        || trimmed_key.starts_with("demo_")
                        || s.user_id > 0;
                    if refreshed.elapsed() < std::time::Duration::from_secs(5)
                        && !s.csrf_token.is_empty()
                        && valid_identity
                    {
                        return Ok(s.clone());
                    }
                }
            }
        }

        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            let mut session = FunPaySession::default();
            session.user_id = 12345;
            session.username = "NoctilunSeller_Pro".to_string();
            session.csrf_token = "mock_csrf_token".to_string();
            session.last_refreshed = Some(std::time::Instant::now());
            let mut w = SESSIONS.write().await;
            w.insert(trimmed_key.to_string(), session.clone());
            return Ok(session);
        }

        let resp = self
            .http
            .get("https://funpay.com/")
            .header(reqwest::header::COOKIE, format!("golden_key={}; cookie_prefs=1", trimmed_key))
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .send()
            .await?;

        let status = resp.status();
        let mut cookies = std::collections::BTreeMap::new();
        Self::extract_set_cookies(resp.headers(), &mut cookies);
        let phpsessid = cookies.get("PHPSESSID").cloned();

        let body = resp.text().await.unwrap_or_default();

        if let Some(challenge) = WafInspector::inspect_response(status, &body) {
            self.safety
                .circuit_breaker
                .trip(format!("Platform challenge/block: {:?}", challenge))
                .await;
            return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
        }

        if !status.is_success() {
            self.safety.handle_response_error(status.as_u16(), &body).await;
            return Err(anyhow!("Ошибка обновления сессии FunPay: HTTP status {}", status));
        }

        let (user_id, csrf_token, username) = Self::extract_page_identity(&body);
        if csrf_token.is_empty() || user_id == 0 {
            return Err(anyhow!(
                "Не удалось получить активную сессию FunPay (user_id={}, csrf_empty={})",
                user_id,
                csrf_token.is_empty()
            ));
        }

        self.safety.circuit_breaker.record_success().await;

        let mut session = FunPaySession::default();
        session.user_id = user_id;
        session.username = username;
        session.csrf_token = csrf_token;
        session.phpsessid = phpsessid;
        session.cookies = cookies;
        session.last_refreshed = Some(std::time::Instant::now());

        let mut w = SESSIONS.write().await;
        if let Some(old) = w.get(trimmed_key) {
            session.last_chat_tag = old.last_chat_tag.clone();
            session.last_order_tag = old.last_order_tag.clone();
            session.chat_node_tags = old.chat_node_tags.clone();
            for (k, v) in &old.cookies {
                session.cookies.entry(k.clone()).or_insert_with(|| v.clone());
            }
            if session.phpsessid.is_none() {
                session.phpsessid = old.phpsessid.clone();
            }
        }
        w.insert(trimmed_key.to_string(), session.clone());

        Ok(session)
    }

    pub async fn update_session_tags(
        &self,
        golden_key: &str,
        chat_tag: Option<String>,
        order_tag: Option<String>,
        node_tag: Option<(String, String)>,
    ) {
        let trimmed_key = golden_key.trim();
        let mut w = SESSIONS.write().await;
        if let Some(s) = w.get_mut(trimmed_key) {
            if let Some(ct) = chat_tag {
                s.last_chat_tag = Some(ct);
            }
            if let Some(ot) = order_tag {
                s.last_order_tag = Some(ot);
            }
            if let Some((cid, tag)) = node_tag {
                s.chat_node_tags.insert(cid, tag);
            }
        }
    }

    pub async fn runner_request(
        &self,
        golden_key: &str,
        objects: serde_json::Value,
        request: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let trimmed_key = golden_key.trim();

        self.safety
            .circuit_breaker
            .check_permission()
            .await
            .map_err(|e| anyhow!("{e}"))?;

        let session = self.ensure_session(trimmed_key).await?;
        let cookie_header = Self::build_cookie_header(trimmed_key, &session);

        let objects_str = objects.to_string();
        let req_str = if request.is_null() || request == false {
            "false".to_string()
        } else {
            request.to_string()
        };

        let form_params = [
            ("csrf_token", session.csrf_token.as_str()),
            ("objects", objects_str.as_str()),
            ("request", req_str.as_str()),
        ];

        let mut resp_res = self
            .http
            .post("https://funpay.com/runner/")
            .header(reqwest::header::COOKIE, &cookie_header)
            .header("X-Requested-With", "XMLHttpRequest")
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .header("Origin", "https://funpay.com")
            .header(reqwest::header::REFERER, "https://funpay.com/chat/")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .header("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8")
            .form(&form_params)
            .send()
            .await;
        if let Err(ref err) = resp_res {
            if Self::is_transient_transport_err(err) {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                resp_res = self
                    .http
                    .post("https://funpay.com/runner/")
                    .header(reqwest::header::COOKIE, &cookie_header)
                    .header("X-Requested-With", "XMLHttpRequest")
                    .header("Accept", "application/json, text/javascript, */*; q=0.01")
                    .header("Origin", "https://funpay.com")
                    .header(reqwest::header::REFERER, "https://funpay.com/chat/")
                    .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
                    .header("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8")
                    .form(&form_params)
                    .send()
                    .await;
            }
        }
        let resp = resp_res?;

        let mut updated_cookies = std::collections::BTreeMap::new();
        Self::extract_set_cookies(resp.headers(), &mut updated_cookies);
        if !updated_cookies.is_empty() {
            let mut w = SESSIONS.write().await;
            if let Some(s) = w.get_mut(trimmed_key) {
                for (k, v) in updated_cookies {
                    if k == "PHPSESSID" {
                        s.phpsessid = Some(v.clone());
                    }
                    s.cookies.insert(k, v);
                }
            }
        }

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();

            if status.as_u16() == 400 || status.as_u16() == 403 {
                // Only inspect WAF if it's an actual Cloudflare/captcha challenge, otherwise refresh CSRF/PHPSESSID once
                if let Some(challenge) = WafInspector::inspect_raw(status.as_u16(), &body) {
                    if challenge != ChallengeType::CloudflareBlock403 {
                        self.safety
                            .circuit_breaker
                            .trip(format!("Platform challenge/block: {:?}", challenge))
                            .await;
                        return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
                    }
                }

                let new_session = self.refresh_session(trimmed_key).await?;
                let new_cookie = Self::build_cookie_header(trimmed_key, &new_session);
                let retry_params = [
                    ("csrf_token", new_session.csrf_token.as_str()),
                    ("objects", objects_str.as_str()),
                    ("request", req_str.as_str()),
                ];
                let retry_resp = self
                    .http
                    .post("https://funpay.com/runner/")
                    .header(reqwest::header::COOKIE, &new_cookie)
                    .header("X-Requested-With", "XMLHttpRequest")
                    .header("Accept", "application/json, text/javascript, */*; q=0.01")
                    .header("Origin", "https://funpay.com")
                    .header(reqwest::header::REFERER, "https://funpay.com/chat/")
                    .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
                    .header("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8")
                    .form(&retry_params)
                    .send()
                    .await?;

                let mut retry_cookies = std::collections::BTreeMap::new();
                Self::extract_set_cookies(retry_resp.headers(), &mut retry_cookies);
                if !retry_cookies.is_empty() {
                    let mut w = SESSIONS.write().await;
                    if let Some(s) = w.get_mut(trimmed_key) {
                        for (k, v) in retry_cookies {
                            if k == "PHPSESSID" {
                                s.phpsessid = Some(v.clone());
                            }
                            s.cookies.insert(k, v);
                        }
                    }
                }

                let retry_status = retry_resp.status();
                let retry_body = retry_resp.text().await.unwrap_or_default();
                if retry_status.is_success() {
                    self.safety.circuit_breaker.record_success().await;
                    return Ok(serde_json::from_str(&retry_body)?);
                }

                self.safety
                    .handle_response_error(retry_status.as_u16(), &retry_body)
                    .await;
                return Err(anyhow!("Runner error: status {}", retry_status));
            }

            if let Some(challenge) = WafInspector::inspect_response(status, &body) {
                self.safety
                    .circuit_breaker
                    .trip(format!("Platform challenge/block: {:?}", challenge))
                    .await;
                return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
            }
            self.safety.handle_response_error(status.as_u16(), &body).await;
            return Err(anyhow!("Runner error: status {}", status));
        }

        let body = resp.text().await.unwrap_or_default();
        if let Some(challenge) = WafInspector::inspect_raw(200, &body) {
            self.safety
                .circuit_breaker
                .trip(format!("Platform challenge/block: {:?}", challenge))
                .await;
            return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
        }

        self.safety.circuit_breaker.record_success().await;
        Ok(serde_json::from_str(&body)?)
    }

    fn resolve_message_attribution(
        parsed: &mut FunPayMessage,
        author_id: u64,
        self_user_id: u64,
        self_username: &str,
        last_author_name: &mut String,
        last_is_outgoing: &mut Option<bool>,
        last_timestamp: &mut String,
    ) {
        if parsed.timestamp.trim().is_empty() {
            if !last_timestamp.is_empty() {
                parsed.timestamp = last_timestamp.clone();
            }
        } else {
            *last_timestamp = parsed.timestamp.clone();
        }

        if parsed.is_system
            || parsed.sender.eq_ignore_ascii_case("funpay")
            || Self::is_system_text(&parsed.text)
            || parsed.badge.is_some()
        {
            parsed.is_system = true;
            parsed.is_outgoing = false;
            parsed.sender = "FunPay".to_string();
            last_author_name.clear();
            *last_is_outgoing = None;
            return;
        }

        let has_explicit_name =
            !parsed.sender.is_empty() && parsed.sender != "Собеседник" && parsed.sender != "Покупатель";

        let is_out = if self_user_id > 0 && author_id > 0 {
            author_id == self_user_id
        } else {
            let is_my_name = (!self_username.is_empty()
                && parsed.sender.eq_ignore_ascii_case(self_username))
                || parsed.sender.eq_ignore_ascii_case("вы")
                || parsed.sender.eq_ignore_ascii_case("me")
                || parsed.sender.eq_ignore_ascii_case("я");
            if is_my_name || parsed.is_outgoing {
                true
            } else if author_id != 0 || has_explicit_name {
                false
            } else {
                last_is_outgoing.unwrap_or(false)
            }
        };

        if has_explicit_name {
            *last_author_name = parsed.sender.clone();
        } else if is_out && !self_username.is_empty() {
            parsed.sender = self_username.to_string();
            *last_author_name = parsed.sender.clone();
        } else if *last_is_outgoing == Some(is_out) && !last_author_name.is_empty() {
            parsed.sender = last_author_name.clone();
        } else if is_out {
            parsed.sender = "Вы".to_string();
        }

        parsed.is_outgoing = is_out;
        *last_is_outgoing = Some(is_out);
    }

    pub fn parse_single_runner_message(
        msg_id: String,
        author_id: u64,
        html_str: &str,
        chat_id: &str,
    ) -> Option<FunPayMessage> {
        if html_str.is_empty() {
            return None;
        }

        let fragment = Html::parse_fragment(html_str);

        let text_sel = Selector::parse(".chat-msg-text, .chat-message-text").unwrap();
        let alert_sel = Selector::parse("div[role='alert'], .alert").unwrap();
        let author_link_sel = Selector::parse(".media-user-name .chat-msg-author-link, .chat-msg-head .chat-msg-author-link, a.chat-msg-author-link, .chat-msg-author-link, .media-user-name a").unwrap();
        let author_head_sel = Selector::parse(".media-user-name, .chat-msg-author").unwrap();
        let label_sel = Selector::parse(".chat-msg-author-label, .media-user-name .label, .label-primary, .label").unwrap();
        let date_sel = Selector::parse(".chat-msg-date, .chat-msg-time, .text-muted").unwrap();
        let img_sel = Selector::parse("a.chat-img-link, a[href*='/storage/'], a[href*='funpay.com/upload/']").unwrap();

        let badge = fragment
            .select(&label_sel)
            .next()
            .map(|el| el.text().collect::<Vec<_>>().join(" ").trim().to_string())
            .filter(|s| !s.is_empty());

        let mut text = if let Some(el) = fragment.select(&text_sel).next() {
            Self::extract_message_text(&el)
        } else if let Some(el) = fragment.select(&alert_sel).next() {
            Self::extract_message_text(&el)
        } else {
            fragment.root_element().text().collect::<Vec<_>>().join(" ").trim().to_string()
        };

        let image_url = fragment
            .select(&img_sel)
            .next()
            .and_then(|el| el.value().attr("href"))
            .map(Self::normalize_url);

        if text.is_empty() && image_url.is_some() {
            text = "[Изображение]".to_string();
        }

        let sender = if author_id == 0 && badge.is_some() {
            "FunPay".to_string()
        } else if let Some(el) = fragment.select(&author_link_sel).next() {
            Self::clean_sender_username(&el.text().collect::<Vec<_>>().join(" "))
        } else if let Some(el) = fragment.select(&author_head_sel).next() {
            let raw = el.text().collect::<Vec<_>>().join(" ");
            let trimmed = raw.trim();
            if trimmed.starts_with("FunPay") || trimmed.eq_ignore_ascii_case("funpay") {
                "FunPay".to_string()
            } else {
                Self::clean_sender_username(trimmed)
            }
        } else if author_id == 0 {
            "FunPay".to_string()
        } else {
            "Собеседник".to_string()
        };

        let is_system = author_id == 0
            || badge.is_some()
            || sender.eq_ignore_ascii_case("funpay")
            || Self::is_system_text(&text);

        let timestamp = fragment
            .select(&date_sel)
            .next()
            .and_then(|el| {
                let title = el.value().attr("title").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                let text = el.text().collect::<Vec<_>>().join(" ").trim().to_string();
                if let Some(t) = title {
                    if t.contains(':') || t.contains('.') || t.contains(',') {
                        Some(t)
                    } else if !text.is_empty() {
                        Some(text)
                    } else {
                        Some(t)
                    }
                } else if !text.is_empty() {
                    Some(text)
                } else {
                    None
                }
            })
            .unwrap_or_default();

        let has_explicit_out_class = fragment
            .select(&Selector::parse(".chat-msg-my, .chat-msg-outgoing, .chat-msg-with-head-my").unwrap())
            .next()
            .is_some()
            || fragment
                .root_element()
                .value()
                .classes()
                .any(|c| c == "chat-msg-my" || c == "chat-msg-outgoing" || c == "my" || c == "me" || c == "chat-msg-with-head-my");

        Some(FunPayMessage {
            id: msg_id,
            chat_id: chat_id.to_string(),
            sender: if sender.is_empty() { "Собеседник".to_string() } else { sender },
            text,
            timestamp,
            is_outgoing: !is_system && has_explicit_out_class,
            image_url,
            is_system,
            is_autoreply: false,
            avatar_url: None,
            badge,
        })
    }

    pub async fn get_chat_history_fast(
        &self,
        golden_key: &str,
        chat_id: &str,
    ) -> Result<ChatDetails> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            let msgs = Self::mock_messages(chat_id);
            let min_id = msgs.iter().filter_map(|m| m.id.parse::<u64>().ok()).min();
            return Ok(ChatDetails {
                messages: msgs,
                peer_status: "В сети".to_string(),
                is_online: true,
                has_more_history: false,
                oldest_message_id: min_id,
            });
        }

        let session = self.ensure_session(trimmed_key).await?;

        let id_val = if let Ok(num) = chat_id.parse::<i64>() {
            serde_json::Value::Number(num.into())
        } else {
            serde_json::Value::String(chat_id.to_string())
        };

        let tag_chars = b"0123456789abcdef";
        let random_tag: String = (0..10)
            .map(|_| {
                let idx = (rand::random::<u32>() % 16) as usize;
                tag_chars[idx] as char
            })
            .collect();

        let objects = serde_json::json!([
            {
                "type": "chat_node",
                "id": id_val,
                "tag": random_tag,
                "data": {
                    "node": id_val,
                    "last_message": -1,
                    "content": ""
                }
            }
        ]);

        let runner_json = self.runner_request(trimmed_key, objects, serde_json::Value::Null).await?;

        let mut messages = Vec::new();
        let mut peer_status = "Не в сети".to_string();
        let mut is_online = false;
        let mut has_explicit_status = false;
        let mut returned_node_tag: Option<String> = None;

        if let Some(objs) = runner_json.get("objects").and_then(|o| o.as_array()) {
            for obj in objs {
                if obj.get("type").and_then(|t| t.as_str()) == Some("chat_node") {
                    if let Some(t) = obj.get("tag").and_then(|t| t.as_str()) {
                        returned_node_tag = Some(t.to_string());
                    }
                    if let Some(data) = obj.get("data") {
                        if let Some(node_obj) = data.get("node") {
                            if let Some(st) = node_obj.get("status").and_then(|s| s.as_str()) {
                                let trimmed_st = st.trim();
                                if !trimmed_st.is_empty() {
                                    peer_status = trimmed_st.to_string();
                                    has_explicit_status = true;
                                }
                            }
                            if let Some(on) = node_obj.get("online").and_then(|o| o.as_bool()) {
                                is_online = on;
                                has_explicit_status = true;
                            }
                        }
                        if let Some(st) = data.get("status").and_then(|s| s.as_str()) {
                            let trimmed_st = st.trim();
                            if !trimmed_st.is_empty() {
                                peer_status = trimmed_st.to_string();
                                has_explicit_status = true;
                            }
                        }
                        if let Some(on) = data.get("online").and_then(|o| o.as_bool()) {
                            is_online = on;
                            has_explicit_status = true;
                        }
                        let lower_st = peer_status.to_lowercase();
                        if lower_st.contains("онлайн") || lower_st.contains("online") || lower_st == "в сети" {
                            is_online = true;
                            peer_status = "В сети".to_string();
                        } else if is_online && !has_explicit_status {
                            peer_status = "В сети".to_string();
                        } else if is_online && (peer_status == "Не в сети" || peer_status.is_empty()) {
                            peer_status = "В сети".to_string();
                        }
                        if let Some(msgs) = data.get("messages").and_then(|m| m.as_array()) {
                            let mut last_author_name = String::new();
                            let mut last_is_outgoing: Option<bool> = None;
                            let mut last_timestamp = String::new();
                            let mut detected_peer_uid: Option<String> = None;
                            for m in msgs {
                                let msg_id = m.get("id").map(|v| v.to_string().replace('"', "")).unwrap_or_default();
                                let author_id = match m.get("author") {
                                    Some(serde_json::Value::Number(n)) => n.as_u64().unwrap_or(0),
                                    Some(serde_json::Value::String(s)) => s.parse::<u64>().unwrap_or(0),
                                    _ => 0,
                                };
                                if detected_peer_uid.is_none() && author_id > 0 && author_id != session.user_id {
                                    detected_peer_uid = Some(author_id.to_string());
                                }
                                let html_str = m.get("html").and_then(|h| h.as_str()).unwrap_or_default();

                                if let Some(mut parsed) = Self::parse_single_runner_message(msg_id, author_id, html_str, chat_id) {
                                    Self::resolve_message_attribution(
                                        &mut parsed,
                                        author_id,
                                        session.user_id,
                                        &session.username,
                                        &mut last_author_name,
                                        &mut last_is_outgoing,
                                        &mut last_timestamp,
                                    );
                                    messages.push(parsed);
                                }
                            }
                            if let Some(peer_uid) = detected_peer_uid {
                                let cache_key = format!("{}:{}", Self::account_key(trimmed_key), chat_id);
                                let mut pw = PEER_USER_ID_CACHE.write().await;
                                if pw.len() > 512 {
                                    pw.clear();
                                }
                                pw.insert(cache_key, (peer_uid, std::time::Instant::now()));
                            }
                        }
                    }
                }
            }
        }

        if let Some(nt) = returned_node_tag {
            self.update_session_tags(trimmed_key, None, None, Some((chat_id.to_string(), nt))).await;
        }

        let cache_key = format!("{}:{}", Self::account_key(trimmed_key), chat_id);
        if has_explicit_status {
            let mut w = PEER_STATUS_CACHE.write().await;
            w.insert(cache_key, (peer_status.clone(), is_online, std::time::Instant::now()));
        } else {
            let r = PEER_STATUS_CACHE.read().await;
            if let Some((cached_st, cached_on, at)) = r.get(&cache_key) {
                if at.elapsed() < std::time::Duration::from_secs(25) {
                    peer_status = cached_st.clone();
                    is_online = *cached_on;
                }
            }
        }

        messages.sort_by(|a, b| {
            let id_a = a.id.parse::<u64>().unwrap_or(0);
            let id_b = b.id.parse::<u64>().unwrap_or(0);
            id_a.cmp(&id_b)
        });

        let min_id = messages.iter().filter_map(|m| m.id.parse::<u64>().ok()).min();
        let has_more_history = min_id.is_some();

        Ok(ChatDetails {
            messages,
            peer_status,
            is_online,
            has_more_history,
            oldest_message_id: min_id,
        })
    }

    /// Upload an image to FunPay servers to obtain a fileId for chat attachments.
    /// Uses endpoint: POST https://funpay.com/file/addChatImage
    pub async fn upload_chat_image(
        &self,
        golden_key: &str,
        image_bytes: &[u8],
        filename: &str,
    ) -> Result<u64> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            let mock_id = 900000 + (rand::random::<u32>() % 10000) as u64;
            return Ok(mock_id);
        }

        let session = self.ensure_session(trimmed_key).await?;
        let cookie_header = Self::build_cookie_header(trimmed_key, &session);

        let clean_filename = if filename.trim().is_empty() {
            "image.png"
        } else {
            filename.trim()
        };

        let mime = if clean_filename.to_lowercase().ends_with(".jpg") || clean_filename.to_lowercase().ends_with(".jpeg") {
            "image/jpeg"
        } else if clean_filename.to_lowercase().ends_with(".webp") {
            "image/webp"
        } else {
            "image/png"
        };

        let file_part = reqwest::multipart::Part::bytes(image_bytes.to_vec())
            .file_name(clean_filename.to_string())
            .mime_str(mime)?;

        let form = reqwest::multipart::Form::new()
            .part("file", file_part)
            .text("file_id", "0");

        let resp = self
            .http
            .post("https://funpay.com/file/addChatImage")
            .header(reqwest::header::COOKIE, cookie_header)
            .header("X-Requested-With", "XMLHttpRequest")
            .header("Origin", "https://funpay.com")
            .header(reqwest::header::REFERER, "https://funpay.com/chat/")
            .header("Accept", "*/*")
            .multipart(form)
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Ошибка загрузки изображения на FunPay (HTTP {}): {}", status, body));
        }

        let json: serde_json::Value = resp.json().await?;
        if let Some(file_id) = json.get("fileId").and_then(|v| v.as_u64()) {
            Ok(file_id)
        } else if let Some(file_id_str) = json.get("fileId").and_then(|v| v.as_str()) {
            file_id_str.parse::<u64>().map_err(|e| anyhow!("Неверный формат fileId: {e}"))
        } else {
            Err(anyhow!("Сервер FunPay не вернул fileId: {:?}", json))
        }
    }

    pub async fn send_message_fast(
        &self,
        golden_key: &str,
        chat_id: &str,
        text: &str,
        image_id: Option<u64>,
    ) -> Result<FunPayMessage> {
        let trimmed_text = text.trim();
        if trimmed_text.is_empty() && image_id.is_none() {
            return Err(anyhow!("Сообщение не может быть пустым"));
        }

        if golden_key.starts_with("mock_") || golden_key.starts_with("demo_") {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            return Ok(FunPayMessage {
                id: format!("mock_{}", now_ms),
                chat_id: chat_id.to_string(),
                sender: "Вы".to_string(),
                text: if trimmed_text.is_empty() { "[Изображение]".to_string() } else { trimmed_text.to_string() },
                timestamp: "Только что".to_string(),
                is_outgoing: true,
                image_url: image_id.map(|id| format!("https://s.funpay.com/storage/chat/{}.png", id)),
                is_system: false,
                is_autoreply: false,
                avatar_url: None,
                badge: None,
            });
        }

        let session = self.ensure_session(golden_key).await?;

        let id_val = if let Ok(num) = chat_id.parse::<i64>() {
            serde_json::Value::Number(num.into())
        } else {
            serde_json::Value::String(chat_id.to_string())
        };

        let mut req_data = serde_json::json!({
            "node": id_val,
            "last_message": -1,
            "content": trimmed_text
        });

        if let Some(img_id) = image_id {
            req_data["image_id"] = serde_json::Value::Number(img_id.into());
            if trimmed_text.is_empty() {
                req_data["content"] = serde_json::Value::String("".to_string());
            }
        }

        let request = serde_json::json!({
            "action": "chat_message",
            "data": req_data
        });

        // Fast runner request without requesting all chat objects (matches FunPay-Desktop)
        let res = self.runner_request(golden_key, serde_json::json!([]), request).await?;

        let top_err = res
            .get("error")
            .map(|e| e.as_bool().unwrap_or(false) || (e.as_i64().unwrap_or(0) != 0))
            .unwrap_or(false);
        if top_err {
            let msg = res
                .get("msg")
                .and_then(|m| m.as_str())
                .or_else(|| res.get("error").and_then(|e| e.as_str()))
                .unwrap_or("Неизвестная ошибка FunPay");
            return Err(anyhow!("FunPay отклонил сообщение: {}", msg));
        }

        if let Some(resp_obj) = res.get("response") {
            if let Some(err_str) = resp_obj.get("error").and_then(|e| e.as_str()) {
                if !err_str.trim().is_empty() {
                    return Err(anyhow!("FunPay error: {}", err_str));
                }
            } else if resp_obj.as_bool() == Some(false) {
                return Err(anyhow!("FunPay не смог доставить сообщение"));
            }
        }

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let rand_val: u32 = rand::random::<u32>() % 100000;
        Ok(FunPayMessage {
            id: format!("fp_{}_{}", now_ms, rand_val),
            chat_id: chat_id.to_string(),
            sender: if !session.username.is_empty() { session.username.clone() } else { "Вы".to_string() },
            text: if trimmed_text.is_empty() { "[Изображение]".to_string() } else { trimmed_text.to_string() },
            timestamp: Local::now().format("%H:%M").to_string(),
            is_outgoing: true,
            image_url: image_id.map(|id| format!("https://s.funpay.com/storage/chat/{}.png", id)),
            is_system: false,
            is_autoreply: false,
            avatar_url: None,
            badge: None,
        })
    }

    pub async fn poll_runner_updates(
        &self,
        golden_key: &str,
        active_chat: Option<(&str, u64)>,
    ) -> Result<RunnerUpdates> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            return Ok(RunnerUpdates {
                chats: Self::mock_chats(),
                new_messages: Vec::new(),
                active_orders_count: Some(3),
            });
        }

        let session = self.ensure_session(trimmed_key).await?;

        let mut objects = vec![
            serde_json::json!({
                "type": "chat_bookmarks",
                "id": session.user_id,
                "tag": session.last_chat_tag.as_deref().unwrap_or("00000000"),
                "data": false
            }),
            serde_json::json!({
                "type": "orders_counters",
                "id": session.user_id,
                "tag": session.last_order_tag.as_deref().unwrap_or("00000000"),
                "data": false
            }),
        ];

        if let Some((cid, last_id)) = active_chat {
            let id_val = if let Ok(num) = cid.parse::<i64>() {
                serde_json::Value::Number(num.into())
            } else {
                serde_json::Value::String(cid.to_string())
            };
            let last_val = if last_id == 0 { -1i64 } else { last_id as i64 };
            // Always use "00000000" on active `chat_node`: FunPay already filters `messages` by
            // `last_message`, and a cached node tag can suppress newly arrived messages (`data: false`).
            objects.push(serde_json::json!({
                "type": "chat_node",
                "id": id_val,
                "tag": "00000000",
                "data": {
                    "node": id_val,
                    "last_message": last_val,
                    "content": ""
                }
            }));
        }

        let runner_json = self.runner_request(trimmed_key, serde_json::Value::Array(objects), serde_json::Value::Null).await?;

        let mut updates = RunnerUpdates::default();
        let mut new_chat_tag = None;
        let mut new_order_tag = None;
        let mut new_node_tag: Option<(String, String)> = None;

        if let Some(objs) = runner_json.get("objects").and_then(|o| o.as_array()) {
            for obj in objs {
                let obj_type = obj.get("type").and_then(|t| t.as_str()).unwrap_or_default();
                let tag = obj.get("tag").and_then(|t| t.as_str()).map(|s| s.to_string());

                if obj_type == "chat_bookmarks" {
                    if let Some(t) = tag {
                        new_chat_tag = Some(t);
                    }
                    if let Some(data) = obj.get("data") {
                        if let Some(html_str) = data.get("html").and_then(|h| h.as_str()) {
                            if let Ok(chats) = Self::parse_chats_html(html_str) {
                                updates.chats = chats;
                            }
                        }
                    }
                } else if obj_type == "orders_counters" {
                    if let Some(t) = tag {
                        new_order_tag = Some(t);
                    }
                    if let Some(data) = obj.get("data") {
                        if let Some(seller) = data.get("seller").and_then(|s| s.as_u64()) {
                            updates.active_orders_count = Some(seller as u32);
                        }
                    }
                } else if obj_type == "chat_node" {
                    let node_id = active_chat
                        .map(|(cid, _)| cid.to_string())
                        .or_else(|| {
                            obj.get("data")
                                .and_then(|d| d.get("node"))
                                .and_then(|n| n.get("id"))
                                .map(|v| v.to_string().replace('"', ""))
                        })
                        .unwrap_or_default();
                    if let Some(t) = tag {
                        if !node_id.is_empty() {
                            new_node_tag = Some((node_id.clone(), t));
                        }
                    }
                    let obj_err = obj.get("error").filter(|v| !v.is_null() && *v != false && *v != 0);
                    if let Some(err_val) = obj_err {
                        tracing::warn!("Runner chat_node {} returned error object: {}", node_id, err_val);
                    }
                    if let Some(data) = obj.get("data") {
                        let last_seen = active_chat.map(|(_, l)| l).unwrap_or(0);
                        if let Some(msgs) = data.get("messages").and_then(|m| m.as_array()) {
                            tracing::debug!(
                                "Runner chat_node {} (last_seen={}) returned {} raw msgs",
                                node_id,
                                last_seen,
                                msgs.len()
                            );
                            let mut last_author_name = String::new();
                            let mut last_is_outgoing: Option<bool> = None;
                            let mut last_timestamp = String::new();
                            for m in msgs {
                                let msg_id = m.get("id").map(|v| v.to_string().replace('"', "")).unwrap_or_default();
                                let author_id = match m.get("author") {
                                    Some(serde_json::Value::Number(n)) => n.as_u64().unwrap_or(0),
                                    Some(serde_json::Value::String(s)) => s.parse::<u64>().unwrap_or(0),
                                    _ => 0,
                                };
                                let html_str = m.get("html").and_then(|h| h.as_str()).unwrap_or_default();
                                if let Some(mut parsed) = Self::parse_single_runner_message(msg_id.clone(), author_id, html_str, &node_id) {
                                    Self::resolve_message_attribution(
                                        &mut parsed,
                                        author_id,
                                        session.user_id,
                                        &session.username,
                                        &mut last_author_name,
                                        &mut last_is_outgoing,
                                        &mut last_timestamp,
                                    );

                                    let already_seen = last_seen > 0
                                        && msg_id.parse::<u64>().map(|num_id| num_id <= last_seen).unwrap_or(false);
                                    if !already_seen {
                                        updates.new_messages.push(parsed);
                                    }
                                }
                            }
                        } else {
                            tracing::debug!("Runner chat_node {} data without messages array: {}", node_id, data);
                        }
                    }
                }
            }
        }

        if new_chat_tag.is_some() || new_order_tag.is_some() || new_node_tag.is_some() {
            self.update_session_tags(trimmed_key, new_chat_tag, new_order_tag, new_node_tag).await;
        }

        Ok(updates)
    }

    /// Retrieve full chat details (messages, peer status, online state) for a specific chat.
    pub async fn get_chat_details(&self, golden_key: &str, chat_id: &str) -> Result<ChatDetails> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.is_empty() {
            return Err(anyhow!("golden_key не может быть пустым"));
        }

        let account_key = Self::account_key(trimmed_key);

        // Pre-flight safety checks
        self.safety
            .circuit_breaker
            .check_permission()
            .await
            .map_err(|e| anyhow!("{e}"))?;

        if let Err(wait) = self
            .safety
            .rate_limiter
            .try_acquire_fail_open(account_key, ActionType::ChatHistory)
            .await
        {
            tracing::warn!("Interactive ChatHistory throttled by {:?}; proceeding anyway", wait);
        }

        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            let msgs = Self::mock_messages(chat_id);
            let min_id = msgs.iter().filter_map(|m| m.id.parse::<u64>().ok()).min();
            return Ok(ChatDetails {
                messages: msgs,
                peer_status: "В сети".to_string(),
                is_online: true,
                has_more_history: false,
                oldest_message_id: min_id,
            });
        }

        // Authoritative lightweight JSON history first (`GET /chat/history?node=...&last_message=99999999999999`).
        // Avoids stale `chat_node` `-1` snapshots and avoids downloading full 200KB HTML pages.
        let json_history_res = self.fetch_chat_history_json_internal(trimmed_key, chat_id, None).await;
        match json_history_res {
            Ok(ref page) if !page.messages.is_empty() => {
                tracing::debug!(
                    "get_chat_details({}) loaded {} msgs via /chat/history (latest id={})",
                    chat_id,
                    page.messages.len(),
                    page.messages.last().map(|m| m.id.as_str()).unwrap_or("")
                );
                let cache_key = format!("{}:{}", account_key, chat_id);
                let (peer_status, is_online) = {
                    let r = PEER_STATUS_CACHE.read().await;
                    if let Some((cached_st, cached_on, at)) = r.get(&cache_key) {
                        if at.elapsed() < std::time::Duration::from_secs(25) {
                            (cached_st.clone(), *cached_on)
                        } else {
                            ("Не в сети".to_string(), false)
                        }
                    } else {
                        ("Не в сети".to_string(), false)
                    }
                };
                return Ok(ChatDetails {
                    messages: page.messages.clone(),
                    peer_status,
                    is_online,
                    has_more_history: page.has_more,
                    oldest_message_id: page.oldest_id,
                });
            }
            Ok(_) => {
                tracing::debug!("JSON /chat/history returned 0 msgs for chat {}; trying chat_node", chat_id);
            }
            Err(ref err) => {
                tracing::warn!("JSON /chat/history failed for chat {}: {}; trying chat_node", chat_id, err);
            }
        }

        // Second fast path: POST /runner/ `chat_node` with exact numeric author IDs.
        match self.get_chat_history_fast(trimmed_key, chat_id).await {
            Ok(fast_details) if !fast_details.messages.is_empty() => {
                tracing::debug!(
                    "get_chat_details({}) loaded {} msgs via chat_node",
                    chat_id,
                    fast_details.messages.len()
                );
                return Ok(fast_details);
            }
            Ok(_) => {
                tracing::debug!("chat_node fast history returned 0 messages for chat {}; trying HTML page", chat_id);
            }
            Err(err) => {
                tracing::warn!("chat_node fast history failed for chat {}: {}; trying HTML page", chat_id, err);
            }
        }

        let session = self.ensure_session(trimmed_key).await.ok();
        let cookie_header = session
            .as_ref()
            .map(|s| Self::build_cookie_header(trimmed_key, s))
            .unwrap_or_else(|| format!("golden_key={}; cookie_prefs=1", trimmed_key));

        let url = format!("https://funpay.com/chat/?node={}", chat_id);
        let mut resp_res = self
            .http
            .get(&url)
            .header(reqwest::header::COOKIE, &cookie_header)
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .send()
            .await;
        if let Err(ref err) = resp_res {
            if Self::is_transient_transport_err(err) {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                resp_res = self
                    .http
                    .get(&url)
                    .header(reqwest::header::COOKIE, &cookie_header)
                    .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
                    .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
                    .send()
                    .await;
            }
        }
        let resp = match resp_res {
            Ok(r) => r,
            Err(err) => {
                if let Ok(page) = json_history_res {
                    return Ok(ChatDetails {
                        messages: page.messages,
                        peer_status: "Не в сети".to_string(),
                        is_online: false,
                        has_more_history: page.has_more,
                        oldest_message_id: page.oldest_id,
                    });
                }
                return Err(err.into());
            }
        };

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();

        if let Some(challenge) = WafInspector::inspect_response(status, &body) {
            self.safety
                .circuit_breaker
                .trip(format!("Platform challenge/block: {:?}", challenge))
                .await;
            return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
        }

        if !status.is_success() {
            self.safety.handle_response_error(status.as_u16(), &body).await;
            if let Ok(page) = json_history_res {
                return Ok(ChatDetails {
                    messages: page.messages,
                    peer_status: "Не в сети".to_string(),
                    is_online: false,
                    has_more_history: page.has_more,
                    oldest_message_id: page.oldest_id,
                });
            }
            return Err(anyhow!("Ошибка загрузки сообщений: HTTP status {}", status));
        }

        self.safety.circuit_breaker.record_success().await;
        let (self_uid, self_name) = session
            .as_ref()
            .map(|s| (s.user_id, s.username.as_str()))
            .unwrap_or((0, ""));
        let mut details = Self::parse_chat_page_with_identity(&body, chat_id, self_uid, self_name)?;
        {
            let cache_key = format!("{}:{}", account_key, chat_id);
            let mut w = PEER_STATUS_CACHE.write().await;
            w.insert(cache_key.clone(), (details.peer_status.clone(), details.is_online, std::time::Instant::now()));
            if let Some(peer_uid) = Self::extract_peer_user_id_from_html(&body, self_uid) {
                let mut pw = PEER_USER_ID_CACHE.write().await;
                if pw.len() > 512 {
                    pw.clear();
                }
                pw.insert(cache_key, (peer_uid, std::time::Instant::now()));
            }
        }

        // If HTML had zero messages and earlier JSON call didn't return anything non-empty, try one fresh JSON fetch
        if details.messages.is_empty() {
            if let Ok(page) = self.fetch_chat_history_json_internal(trimmed_key, chat_id, None).await {
                for msg in page.messages {
                    if !details.messages.iter().any(|m| m.id == msg.id) {
                        details.messages.push(msg);
                    }
                }
            }
        }

        // Sort messages strictly chronologically so chat reads from beginning to end
        details.messages.sort_by(|a, b| {
            let id_a = a.id.parse::<u64>().unwrap_or(0);
            let id_b = b.id.parse::<u64>().unwrap_or(0);
            id_a.cmp(&id_b)
        });

        let min_id = details.messages.iter().filter_map(|m| m.id.parse::<u64>().ok()).min();
        details.oldest_message_id = min_id;
        details.has_more_history = min_id.is_some();

        Ok(details)
    }

    /// Lightweight cached fetch of peer online status from FunPay chat header HTML.
    pub async fn get_chat_peer_status(&self, golden_key: &str, chat_id: &str) -> Result<(String, bool)> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.is_empty() {
            return Err(anyhow!("golden_key не может быть пустым"));
        }
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            return Ok(("В сети".to_string(), true));
        }

        let account_key = Self::account_key(trimmed_key);
        let cache_key = format!("{}:{}", account_key, chat_id);
        {
            let r = PEER_STATUS_CACHE.read().await;
            if let Some((cached_st, cached_on, at)) = r.get(&cache_key) {
                if at.elapsed() < std::time::Duration::from_secs(25) {
                    return Ok((cached_st.clone(), *cached_on));
                }
            }
        }

        self.safety
            .circuit_breaker
            .check_permission()
            .await
            .map_err(|e| anyhow!("{e}"))?;

        let session = self.ensure_session(trimmed_key).await.ok();
        let cookie_header = session
            .as_ref()
            .map(|s| Self::build_cookie_header(trimmed_key, s))
            .unwrap_or_else(|| format!("golden_key={}; cookie_prefs=1", trimmed_key));

        let url = format!("https://funpay.com/chat/?node={}", chat_id);
        let mut resp_res = self
            .http
            .get(&url)
            .header(reqwest::header::COOKIE, &cookie_header)
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .send()
            .await;
        if let Err(ref err) = resp_res {
            if Self::is_transient_transport_err(err) {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                resp_res = self
                    .http
                    .get(&url)
                    .header(reqwest::header::COOKIE, &cookie_header)
                    .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
                    .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
                    .send()
                    .await;
            }
        }
        let resp = resp_res?;

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();

        if let Some(challenge) = WafInspector::inspect_response(status, &body) {
            self.safety
                .circuit_breaker
                .trip(format!("Platform challenge/block: {:?}", challenge))
                .await;
            return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
        }

        if !status.is_success() {
            self.safety.handle_response_error(status.as_u16(), &body).await;
            return Err(anyhow!("Ошибка статуса собеседника: HTTP {}", status));
        }

        self.safety.circuit_breaker.record_success().await;
        let parsed = Self::extract_peer_status_from_html(&body);
        let self_uid = session.as_ref().map(|s| s.user_id).unwrap_or(0);
        let peer_uid = Self::extract_peer_user_id_from_html(&body, self_uid);
        {
            let mut w = PEER_STATUS_CACHE.write().await;
            if w.len() > 256 {
                w.clear();
            }
            w.insert(cache_key.clone(), (parsed.0.clone(), parsed.1, std::time::Instant::now()));
        }
        if let Some(uid) = peer_uid {
            let mut pw = PEER_USER_ID_CACHE.write().await;
            if pw.len() > 512 {
                pw.clear();
            }
            pw.insert(cache_key, (uid, std::time::Instant::now()));
        }
        Ok(parsed)
    }

    async fn fetch_chat_history_json_internal(
        &self,
        trimmed_key: &str,
        chat_id: &str,
        last_message_id: Option<u64>,
    ) -> Result<ChatHistoryPage> {
        let last_msg_param = last_message_id
            .map(|id| id.to_string())
            .unwrap_or_else(|| "99999999999999".to_string());
        let hist_url = format!(
            "https://funpay.com/chat/history?node={}&last_message={}",
            chat_id,
            last_msg_param
        );
        let referer_url = format!("https://funpay.com/chat/?node={}", chat_id);

        let mut session = self.ensure_session(trimmed_key).await.ok();
        let mut cookie_header = session
            .as_ref()
            .map(|s| Self::build_cookie_header(trimmed_key, s))
            .unwrap_or_else(|| format!("golden_key={}; cookie_prefs=1", trimmed_key));

        let mut resp_res = self
            .http
            .get(&hist_url)
            .header(reqwest::header::COOKIE, &cookie_header)
            .header("X-Requested-With", "XMLHttpRequest")
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .header(reqwest::header::REFERER, &referer_url)
            .send()
            .await;
        if let Err(ref err) = resp_res {
            if Self::is_transient_transport_err(err) {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                resp_res = self
                    .http
                    .get(&hist_url)
                    .header(reqwest::header::COOKIE, &cookie_header)
                    .header("X-Requested-With", "XMLHttpRequest")
                    .header("Accept", "application/json, text/javascript, */*; q=0.01")
                    .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
                    .header(reqwest::header::REFERER, &referer_url)
                    .send()
                    .await;
            }
        }
        let mut resp = resp_res?;

        if resp.status().as_u16() == 400 || resp.status().as_u16() == 403 {
            let status_code = resp.status().as_u16();
            let err_body = resp.text().await.unwrap_or_default();
            if let Some(challenge) = WafInspector::inspect_raw(status_code, &err_body) {
                if challenge != ChallengeType::CloudflareBlock403 {
                    self.safety
                        .circuit_breaker
                        .trip(format!("Platform challenge/block: {:?}", challenge))
                        .await;
                    return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
                }
            }
            if let Ok(new_session) = self.refresh_session(trimmed_key).await {
                cookie_header = Self::build_cookie_header(trimmed_key, &new_session);
                session = Some(new_session);
                resp = self
                    .http
                    .get(&hist_url)
                    .header(reqwest::header::COOKIE, &cookie_header)
                    .header("X-Requested-With", "XMLHttpRequest")
                    .header("Accept", "application/json, text/javascript, */*; q=0.01")
                    .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
                    .header(reqwest::header::REFERER, &referer_url)
                    .send()
                    .await?;
            } else {
                self.safety.handle_response_error(status_code, &err_body).await;
                return Err(anyhow!("Ошибка загрузки истории сообщений: HTTP status {}", status_code));
            }
        }

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();

        if let Some(challenge) = WafInspector::inspect_response(status, &body) {
            self.safety
                .circuit_breaker
                .trip(format!("Platform challenge/block: {:?}", challenge))
                .await;
            return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
        }

        if !status.is_success() {
            self.safety.handle_response_error(status.as_u16(), &body).await;
            return Err(anyhow!("Ошибка загрузки истории сообщений: HTTP status {}", status));
        }

        self.safety.circuit_breaker.record_success().await;

        let (self_uid, self_name) = session
            .as_ref()
            .map(|s| (s.user_id, s.username.as_str()))
            .unwrap_or((0, ""));
        let (mut messages, has_more, oldest_id) =
            Self::parse_history_json_with_identity(&body, chat_id, self_uid, self_name)?;
        messages.sort_by(|a, b| {
            let id_a = a.id.parse::<u64>().unwrap_or(0);
            let id_b = b.id.parse::<u64>().unwrap_or(0);
            id_a.cmp(&id_b)
        });

        Ok(ChatHistoryPage {
            messages,
            has_more,
            oldest_id,
        })
    }

    /// Retrieve a single page of older chat history from FunPay /chat/history endpoint.
    pub async fn get_chat_history_page(
        &self,
        golden_key: &str,
        chat_id: &str,
        last_message_id: Option<u64>,
    ) -> Result<ChatHistoryPage> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.is_empty() {
            return Err(anyhow!("golden_key не может быть пустым"));
        }

        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            return Ok(ChatHistoryPage {
                messages: Vec::new(),
                has_more: false,
                oldest_id: None,
            });
        }

        let account_key = Self::account_key(trimmed_key);

        self.safety
            .circuit_breaker
            .check_permission()
            .await
            .map_err(|e| anyhow!("{e}"))?;

        if let Err(wait) = self
            .safety
            .rate_limiter
            .try_acquire_fail_open(account_key, ActionType::ChatHistory)
            .await
        {
            tracing::warn!("Interactive ChatHistory page throttled by {:?}; proceeding anyway", wait);
        }

        self.fetch_chat_history_json_internal(trimmed_key, chat_id, last_message_id)
            .await
    }

    /// Retrieve message history for a specific chat.
    pub async fn get_chat_history(&self, golden_key: &str, chat_id: &str) -> Result<Vec<FunPayMessage>> {
        self.get_chat_details(golden_key, chat_id).await.map(|d| d.messages)
    }

    /// Send a chat message through FunPay runner endpoint.
    pub async fn send_message(&self, golden_key: &str, chat_id: &str, text: &str) -> Result<FunPayMessage> {
        self.send_message_with_image(golden_key, chat_id, text, None).await
    }

    /// Send a chat message with optional image attachment through FunPay runner endpoint.
    pub async fn send_message_with_image(
        &self,
        golden_key: &str,
        chat_id: &str,
        text: &str,
        image_id: Option<u64>,
    ) -> Result<FunPayMessage> {
        let trimmed_key = golden_key.trim();
        let trimmed_text = text.trim();
        if trimmed_text.is_empty() && image_id.is_none() {
            return Err(anyhow!("Сообщение не может быть пустым"));
        }

        let _account_key = if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            trimmed_key
        } else {
            &trimmed_key[..trimmed_key.len().min(12)]
        };

        // Direct dispatch for user chat messages (zero artificial typing delay)
        self.safety
            .circuit_breaker
            .check_permission()
            .await
            .map_err(|e| anyhow!("{e}"))?;

        // Fast runner path
        match self.send_message_fast(trimmed_key, chat_id, trimmed_text, image_id).await {
            Ok(msg) => {
                self.safety.record_chat_success(chat_id, trimmed_text).await;
                return Ok(msg);
            }
            Err(err) => {
                let err_text = err.to_string();
                // Do not waste 10-30s scraping HTML if FunPay explicitly rejected the message or WAF/CB blocked us.
                if err_text.contains("FunPay отклонил")
                    || err_text.contains("FunPay error:")
                    || err_text.contains("FunPay не смог")
                    || err_text.contains("WAF")
                    || err_text.contains("Captcha")
                    || err_text.contains("Circuit breaker")
                {
                    return Err(err);
                }
                tracing::warn!("send_message_fast fell back to page CSRF path: {}", err_text);
            }
        }

        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            self.safety.record_chat_success(chat_id, trimmed_text).await;
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            let rand_val: u32 = rand::random::<u32>() % 100000;

            return Ok(FunPayMessage {
                id: format!("msg_{}_{}", now_ms, rand_val),
                chat_id: chat_id.to_string(),
                sender: "Вы".to_string(),
                text: if trimmed_text.is_empty() { "[Изображение]".to_string() } else { trimmed_text.to_string() },
                timestamp: "Только что".to_string(),
                is_outgoing: true,
                image_url: image_id.map(|id| format!("https://s.funpay.com/storage/chat/{}.png", id)),
                is_system: false,
                is_autoreply: false,
                avatar_url: None,
                badge: None,
            });
        }

        // 1. Fetch chat page to retrieve active CSRF token and session cookies (PHPSESSID)
        let chat_url = format!("https://funpay.com/chat/?node={}", chat_id);
        let mut chat_page_res = self
            .http
            .get(&chat_url)
            .header(reqwest::header::COOKIE, format!("golden_key={trimmed_key}; cookie_prefs=1; fpt_client=funpay-tools-desktop"))
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .send()
            .await;
        if let Err(ref err) = chat_page_res {
            if Self::is_transient_transport_err(err) {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                chat_page_res = self
                    .http
                    .get(&chat_url)
                    .header(reqwest::header::COOKIE, format!("golden_key={trimmed_key}; cookie_prefs=1; fpt_client=funpay-tools-desktop"))
                    .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
                    .send()
                    .await;
            }
        }
        let chat_page_resp = chat_page_res?;

        if !chat_page_resp.status().is_success() {
            return Err(anyhow!(
                "Не удалось загрузить чат для проверки CSRF: HTTP status {}",
                chat_page_resp.status()
            ));
        }

        let mut cookie_map = std::collections::BTreeMap::new();
        cookie_map.insert("golden_key".to_string(), trimmed_key.to_string());
        cookie_map.insert("cookie_prefs".to_string(), "1".to_string());
        cookie_map.insert("fpt_client".to_string(), "funpay-tools-desktop".to_string());

        for cookie_val in chat_page_resp.headers().get_all(reqwest::header::SET_COOKIE) {
            if let Ok(raw) = cookie_val.to_str() {
                let first = raw.split(';').next().unwrap_or("");
                if let Some((name, value)) = first.split_once('=') {
                    let name = name.trim();
                    let value = value.trim();
                    if !name.is_empty() && name != "golden_key" && value != "deleted" && !value.is_empty() {
                        cookie_map.insert(name.to_string(), value.to_string());
                    }
                }
            }
        }

        // If PHPSESSID was not captured from chat page, fetch main page once to initiate PHP session
        if !cookie_map.contains_key("PHPSESSID") {
            if let Ok(main_resp) = self
                .http
                .get("https://funpay.com/")
                .header(reqwest::header::COOKIE, format!("golden_key={trimmed_key}; cookie_prefs=1; fpt_client=funpay-tools-desktop"))
                .send()
                .await
            {
                for cookie_val in main_resp.headers().get_all(reqwest::header::SET_COOKIE) {
                    if let Ok(raw) = cookie_val.to_str() {
                        let first = raw.split(';').next().unwrap_or("");
                        if let Some((name, value)) = first.split_once('=') {
                            let name = name.trim();
                            let value = value.trim();
                            if !name.is_empty() && name != "golden_key" && value != "deleted" && !value.is_empty() {
                                cookie_map.insert(name.to_string(), value.to_string());
                            }
                        }
                    }
                }
            }
        }

        let html = chat_page_resp.text().await?;
        let csrf_token = Self::extract_csrf_token(&html)
            .ok_or_else(|| anyhow!("Не удалось извлечь CSRF-токен из страницы FunPay (проверьте авторизацию golden_key)"))?;

        // 2. Dispatch message through FunPay runner endpoint with complete session cookies
        let endpoint = "https://funpay.com/runner/";
        let request_payload = serde_json::json!({
            "action": "chat_message",
            "data": {
                "node": chat_id,
                "last_message": -1,
                "content": trimmed_text
            }
        });

        let form_params = [
            ("csrf_token", csrf_token.as_str()),
            ("objects", "[]"),
            ("request", &serde_json::to_string(&request_payload)?),
        ];

        let cookie_header: String = cookie_map
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ");

        let resp = self
            .http
            .post(endpoint)
            .header(reqwest::header::COOKIE, &cookie_header)
            .header("X-Requested-With", "XMLHttpRequest")
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .header("Origin", "https://funpay.com")
            .header(reqwest::header::REFERER, &chat_url)
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .form(&form_params)
            .send()
            .await?;

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();

        if let Some(challenge) = WafInspector::inspect_response(status, &body) {
            self.safety
                .circuit_breaker
                .trip(format!("Platform challenge/block: {:?}", challenge))
                .await;
            return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
        }

        if !status.is_success() {
            self.safety.handle_response_error(status.as_u16(), &body).await;
            // Attempt to parse FunPay JSON error message if provided
            if let Ok(resp_json) = serde_json::from_str::<serde_json::Value>(&body) {
                if let Some(msg) = resp_json.get("msg").and_then(|m| m.as_str()) {
                    return Err(anyhow!("FunPay отклонил запрос: {msg}"));
                }
            }
            return Err(anyhow!("Ошибка отправки сообщения (HTTP {}): {}", status, body));
        }

        if let Ok(resp_json) = serde_json::from_str::<serde_json::Value>(&body) {
            let is_err = resp_json
                .get("error")
                .map(|e| e.as_bool().unwrap_or(false) || (e.as_i64().unwrap_or(0) != 0))
                .unwrap_or(false);

            if is_err {
                let msg = resp_json
                    .get("msg")
                    .and_then(|m| m.as_str())
                    .or_else(|| resp_json.get("error").and_then(|e| e.as_str()))
                    .unwrap_or("Неизвестная ошибка FunPay");
                return Err(anyhow!("FunPay отклонил сообщение: {msg}"));
            }

            if let Some(resp_obj) = resp_json.get("response") {
                if let Some(err) = resp_obj.get("error") {
                    if let Some(err_str) = err.as_str() {
                        let trimmed = err_str.trim();
                        if !trimmed.is_empty() {
                            return Err(anyhow!("FunPay отклонил сообщение: {trimmed}"));
                        }
                    }
                } else if resp_obj.as_bool() == Some(false) {
                    return Err(anyhow!("FunPay не смог доставить сообщение"));
                }
            }
        }

        self.safety.record_chat_success(chat_id, trimmed_text).await;

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis();
        let rand_val: u32 = rand::random::<u32>() % 100000;

        Ok(FunPayMessage {
            id: format!("msg_{}_{}", now_ms, rand_val),
            chat_id: chat_id.to_string(),
            sender: "Вы".to_string(),
            text: trimmed_text.to_string(),
            timestamp: Local::now().format("%H:%M").to_string(),
            is_outgoing: true,
            image_url: None,
            is_system: false,
            is_autoreply: false,
            avatar_url: None,
            badge: None,
        })
    }

    /// Retrieve seller orders from https://funpay.com/orders/trade
    pub async fn get_sales_orders(&self, golden_key: &str) -> Result<Vec<FunPayOrderSummary>> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.is_empty() {
            return Err(anyhow!("golden_key не может быть пустым"));
        }

        let account_key = Self::account_key(trimmed_key);

        // Pre-flight safety checks
        self.safety
            .circuit_breaker
            .check_permission()
            .await
            .map_err(|e| anyhow!("{e}"))?;

        self.safety
            .rate_limiter
            .acquire(account_key, ActionType::PollOrders)
            .await;

        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            return Ok(Self::mock_orders());
        }

        let resp = self
            .http
            .get("https://funpay.com/orders/trade")
            .header(reqwest::header::COOKIE, format!("golden_key={}", trimmed_key))
            .send()
            .await?;

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();

        if let Some(challenge) = WafInspector::inspect_response(status, &body) {
            self.safety
                .circuit_breaker
                .trip(format!("Platform challenge/block: {:?}", challenge))
                .await;
            return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
        }

        if !status.is_success() {
            self.safety.handle_response_error(status.as_u16(), &body).await;
            return Err(anyhow!("Ошибка загрузки заказов: HTTP status {}", status));
        }

        self.safety.circuit_breaker.record_success().await;
        Self::parse_trade_html(&body)
    }

    /// Send seller reply to a completed order review.
    pub async fn send_review_reply(
        &self,
        golden_key: &str,
        order_id: &str,
        text: &str,
        rating: Option<u8>,
    ) -> Result<()> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.is_empty() {
            return Err(anyhow!("golden_key не может быть пустым"));
        }
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            return Ok(());
        }

        let clean_order_id = order_id.trim().trim_start_matches('#').trim();
        if clean_order_id.is_empty() || clean_order_id.starts_with("REV_") {
            return Err(anyhow!("Некорректный ID заказа для ответа на отзыв: {}", order_id));
        }

        let mut session = self.ensure_session(trimmed_key).await?;
        let mut cookie_header = Self::build_cookie_header(trimmed_key, &session);
        let referer = format!("https://funpay.com/orders/{}/", clean_order_id);
        let stars = rating.map(|r| r.to_string()).unwrap_or_default();

        let mut resp = self
            .http
            .post("https://funpay.com/orders/review")
            .header(reqwest::header::COOKIE, &cookie_header)
            .header("x-requested-with", "XMLHttpRequest")
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .header("Origin", "https://funpay.com")
            .header(reqwest::header::REFERER, &referer)
            .header("content-type", "application/x-www-form-urlencoded; charset=UTF-8")
            .form(&[
                ("orderId", clean_order_id),
                ("text", text),
                ("rating", stars.as_str()),
                ("csrf_token", session.csrf_token.as_str()),
            ])
            .send()
            .await?;

        if resp.status().as_u16() == 400 || resp.status().as_u16() == 403 {
            session = self.refresh_session(trimmed_key).await?;
            cookie_header = Self::build_cookie_header(trimmed_key, &session);
            resp = self
                .http
                .post("https://funpay.com/orders/review")
                .header(reqwest::header::COOKIE, &cookie_header)
                .header("x-requested-with", "XMLHttpRequest")
                .header("Accept", "application/json, text/javascript, */*; q=0.01")
                .header("Origin", "https://funpay.com")
                .header(reqwest::header::REFERER, &referer)
                .header("content-type", "application/x-www-form-urlencoded; charset=UTF-8")
                .form(&[
                    ("orderId", clean_order_id),
                    ("text", text),
                    ("rating", stars.as_str()),
                    ("csrf_token", session.csrf_token.as_str()),
                ])
                .send()
                .await?;
        }

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("FunPay вернул ошибку при ответе на отзыв: HTTP {}", status));
        }

        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
            let has_err = json
                .get("error")
                .map(|e| e.as_bool().unwrap_or(false) || e.as_i64().unwrap_or(0) != 0)
                .unwrap_or(false);
            if has_err {
                let msg = json
                    .get("msg")
                    .and_then(|m| m.as_str())
                    .or_else(|| json.get("error").and_then(|e| e.as_str()))
                    .unwrap_or("FunPay отклонил изменение ответа");
                return Err(anyhow!("{}", msg));
            }
        }

        Ok(())
    }

    async fn fetch_user_profile_html(&self, trimmed_key: &str, user_id: &str) -> Result<String> {
        let clean_uid = user_id.trim().trim_matches('/');
        let url = format!("https://funpay.com/users/{}/", clean_uid);
        let session = self.ensure_session(trimmed_key).await.ok();
        let cookie_header = session
            .as_ref()
            .map(|s| Self::build_cookie_header(trimmed_key, s))
            .unwrap_or_else(|| format!("golden_key={}; cookie_prefs=1", trimmed_key));

        let mut resp_res = self
            .http
            .get(&url)
            .header(reqwest::header::COOKIE, &cookie_header)
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .send()
            .await;
        if let Err(ref err) = resp_res {
            if Self::is_transient_transport_err(err) {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                resp_res = self
                    .http
                    .get(&url)
                    .header(reqwest::header::COOKIE, &cookie_header)
                    .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
                    .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
                    .send()
                    .await;
            }
        }
        let resp = resp_res?;
        if !resp.status().is_success() {
            return Err(anyhow!("Не удалось загрузить страницу профиля: HTTP {}", resp.status()));
        }
        Ok(resp.text().await.unwrap_or_default())
    }

    /// Retrieve reviews from user profile page: https://funpay.com/users/<user_id>/
    pub async fn get_user_reviews(&self, golden_key: &str, user_id: &str) -> Result<Vec<FunPayReviewRecord>> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            return Ok(Vec::new());
        }
        let body = self.fetch_user_profile_html(trimmed_key, user_id).await?;
        Self::parse_user_reviews_html(&body)
    }

    /// Retrieve active lots from user profile page: https://funpay.com/users/<user_id>/
    pub async fn get_user_lots(&self, golden_key: &str, user_id: &str) -> Result<Vec<FunPayLotRecord>> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            return Ok(Self::mock_lots());
        }
        let body = self.fetch_user_profile_html(trimmed_key, user_id).await?;
        Self::parse_user_lots_html(&body)
    }

    /// Retrieve complete user profile (summary, rating, lots, reviews) in a single HTML request.
    pub async fn get_user_profile(&self, golden_key: &str, user_id: &str) -> Result<FunPayUserProfile> {
        let trimmed_key = golden_key.trim();
        let clean_uid = user_id.trim().trim_matches('/');
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            return Ok(FunPayUserProfile {
                user_id: clean_uid.to_string(),
                username: "DemoSeller".to_string(),
                avatar_url: None,
                cover_url: None,
                status_text: "В сети".to_string(),
                is_online: true,
                registered_at: Some("6 июля 2025, 15:30".to_string()),
                registered_ago: Some("год назад".to_string()),
                rating_value: Some(4.9),
                reviews_count: Some(50),
                rating_distribution: vec![96, 4, 0, 0, 0],
                lots: Self::mock_lots(),
                reviews: Vec::new(),
            });
        }
        let body = self.fetch_user_profile_html(trimmed_key, clean_uid).await?;
        Self::parse_user_profile_html(&body, clean_uid)
    }

    /// Resolve a chat peer's FunPay user ID from cache or the chat HTML page.
    pub async fn get_chat_peer_user_id(&self, golden_key: &str, chat_id: &str) -> Result<Option<String>> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.is_empty() {
            return Err(anyhow!("golden_key не может быть пустым"));
        }
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            return Ok(Some("15508026".to_string()));
        }

        let account_key = Self::account_key(trimmed_key);
        let cache_key = format!("{}:{}", account_key, chat_id);
        {
            let r = PEER_USER_ID_CACHE.read().await;
            if let Some((uid, at)) = r.get(&cache_key) {
                if at.elapsed() < std::time::Duration::from_secs(3600) {
                    return Ok(Some(uid.clone()));
                }
            }
        }

        // Fast JSON chat history sometimes contains author_id on messages
        if let Ok(details) = self.get_chat_history_fast(trimmed_key, chat_id).await {
            let _ = details;
            let r = PEER_USER_ID_CACHE.read().await;
            if let Some((uid, _)) = r.get(&cache_key) {
                return Ok(Some(uid.clone()));
            }
        }

        // Fallback: fetch chat HTML header where `.chat-header a[href*="/users/"]` lives
        let session = self.ensure_session(trimmed_key).await.ok();
        let self_uid = session.as_ref().map(|s| s.user_id).unwrap_or(0);
        let cookie_header = session
            .as_ref()
            .map(|s| Self::build_cookie_header(trimmed_key, s))
            .unwrap_or_else(|| format!("golden_key={}; cookie_prefs=1", trimmed_key));

        let url = format!("https://funpay.com/chat/?node={}", chat_id);
        let resp = self
            .http
            .get(&url)
            .header(reqwest::header::COOKIE, &cookie_header)
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(anyhow!("Не удалось определить ID собеседника: HTTP {}", resp.status()));
        }
        let body = resp.text().await.unwrap_or_default();
        let peer_uid = Self::extract_peer_user_id_from_html(&body, self_uid);
        if let Some(ref uid) = peer_uid {
            let mut w = PEER_USER_ID_CACHE.write().await;
            if w.len() > 512 {
                w.clear();
            }
            w.insert(cache_key, (uid.clone(), std::time::Instant::now()));
        }
        Ok(peer_uid)
    }

    pub fn mock_lots() -> Vec<FunPayLotRecord> {
        vec![
            FunPayLotRecord {
                id: "77701".into(),
                category: "Steam Пополнение".into(),
                node_id: Some("99".into()),
                title: "USD (Турция), По логину — моментальное пополнение".into(),
                price_text: "3.50 $".into(),
                amount_text: Some("999".into()),
                url: "https://funpay.com/lots/offer?id=77701".into(),
            },
            FunPayLotRecord {
                id: "77702".into(),
                category: "Telegram Stars".into(),
                node_id: Some("2410".into()),
                title: "Telegram Stars 100–5000 без входа в аккаунт".into(),
                price_text: "1.78 ₽".into(),
                amount_text: Some("420".into()),
                url: "https://funpay.com/lots/offer?id=77702".into(),
            },
            FunPayLotRecord {
                id: "77703".into(),
                category: "Discord Nitro".into(),
                node_id: Some("1855".into()),
                title: "Discord Nitro Full 1 месяц (Gift / Ссылка)".into(),
                price_text: "450 ₽".into(),
                amount_text: Some("12".into()),
                url: "https://funpay.com/lots/offer?id=77703".into(),
            },
        ]
    }

    fn extract_node_id_from_href(href: &str) -> Option<String> {
        for prefix in ["/lots/", "/chips/"] {
            if let Some(rest) = href.split(prefix).nth(1) {
                let candidate = rest.split(['/', '?', '#']).next().unwrap_or("").trim();
                if !candidate.is_empty() && candidate.chars().all(|c| c.is_ascii_digit()) {
                    return Some(candidate.to_string());
                }
            }
        }
        None
    }

    fn fallback_lot_field_label(name: &str) -> String {
        match name {
            "fields[summary][ru]" | "fields[name][ru]" => "Краткое описание (RU)".to_string(),
            "fields[summary][en]" | "fields[name][en]" => "Краткое описание (EN)".to_string(),
            "fields[desc][ru]" => "Подробное описание (RU)".to_string(),
            "fields[desc][en]" => "Подробное описание (EN)".to_string(),
            "fields[payment_msg][ru]" => "Сообщение покупателю после оплаты (RU)".to_string(),
            "fields[payment_msg][en]" => "Сообщение покупателю после оплаты (EN)".to_string(),
            "price" => "Цена (для покупателя без комиссии / базовая)".to_string(),
            "amount" => "Наличие (шт.)".to_string(),
            "active" => "Активен (показывать в продаже)".to_string(),
            "auto_delivery" => "Автоматическая выдача".to_string(),
            "secrets" => "Товары для автовыдачи (по 1 на строку)".to_string(),
            other => other.to_string(),
        }
    }

    fn extract_lot_field_id(name: &str) -> String {
        if let Some(rest) = name.strip_prefix("fields[") {
            if let Some(end) = rest.find(']') {
                let id = rest[..end].trim();
                if !id.is_empty() {
                    return id.to_string();
                }
            }
        }
        name.to_string()
    }

    fn json_scalar_to_string(v: &serde_json::Value) -> Option<String> {
        match v {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            serde_json::Value::Bool(b) => Some(if *b { "on".to_string() } else { String::new() }),
            _ => None,
        }
    }

    fn parse_conditions_value(raw: &serde_json::Value) -> Vec<FunPayLotFieldCondition> {
        let mut out = Vec::new();
        match raw {
            serde_json::Value::Array(items) => {
                for item in items {
                    let Some(obj) = item.as_object() else { continue };
                    let Some(id) = obj.get("id").and_then(Self::json_scalar_to_string) else { continue };
                    let mut list = Vec::new();
                    if let Some(list_val) = obj.get("list").or_else(|| obj.get("values")) {
                        if let Some(arr) = list_val.as_array() {
                            for elem in arr {
                                if let Some(s) = Self::json_scalar_to_string(elem) {
                                    list.push(s);
                                }
                            }
                        } else if let Some(lmap) = list_val.as_object() {
                            for elem in lmap.values() {
                                if let Some(s) = Self::json_scalar_to_string(elem) {
                                    list.push(s);
                                }
                            }
                        }
                    } else if let Some(single) = obj.get("value").and_then(Self::json_scalar_to_string) {
                        list.push(single);
                    }
                    out.push(FunPayLotFieldCondition { id, list });
                }
            }
            serde_json::Value::Object(map) => {
                for (dep_id, dep_val) in map {
                    let mut list = Vec::new();
                    if let Some(arr) = dep_val.as_array() {
                        for elem in arr {
                            if let Some(s) = Self::json_scalar_to_string(elem) {
                                list.push(s);
                            }
                        }
                    } else if let Some(single) = Self::json_scalar_to_string(dep_val) {
                        list.push(single);
                    }
                    out.push(FunPayLotFieldCondition {
                        id: dep_id.clone(),
                        list,
                    });
                }
            }
            _ => {}
        }
        out
    }

    fn parse_lot_field_conditions_map(
        document: &Html,
        form: &scraper::ElementRef<'_>,
    ) -> std::collections::HashMap<String, Vec<FunPayLotFieldCondition>> {
        let mut map = std::collections::HashMap::new();
        let lot_fields_sel = Selector::parse(".lot-fields[data-fields]").unwrap();
        let any_data_fields_sel = Selector::parse("[data-fields]").unwrap();
        let attr_raw = form
            .select(&lot_fields_sel)
            .filter_map(|el| el.value().attr("data-fields"))
            .find(|s| !s.trim().is_empty())
            .or_else(|| {
                document
                    .select(&lot_fields_sel)
                    .filter_map(|el| el.value().attr("data-fields"))
                    .find(|s| !s.trim().is_empty())
            })
            .or_else(|| {
                form.select(&any_data_fields_sel)
                    .filter_map(|el| el.value().attr("data-fields"))
                    .find(|s| !s.trim().is_empty())
            })
            .or_else(|| {
                document
                    .select(&any_data_fields_sel)
                    .filter_map(|el| el.value().attr("data-fields"))
                    .find(|s| !s.trim().is_empty())
            });

        let Some(json_str) = attr_raw else {
            return map;
        };

        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(json_str) else {
            return map;
        };

        match parsed {
            serde_json::Value::Array(items) => {
                for item in items {
                    let Some(obj) = item.as_object() else { continue };
                    let Some(fid) = obj.get("id").and_then(Self::json_scalar_to_string) else { continue };
                    if let Some(cond_val) = obj.get("conditions").or_else(|| obj.get("cond")) {
                        let conds = Self::parse_conditions_value(cond_val);
                        if !conds.is_empty() {
                            map.insert(fid, conds);
                        }
                    }
                }
            }
            serde_json::Value::Object(entries) => {
                for (fid, val) in entries {
                    let cond_val = val
                        .as_object()
                        .and_then(|o| o.get("conditions").or_else(|| o.get("cond")))
                        .unwrap_or(&val);
                    let conds = Self::parse_conditions_value(cond_val);
                    if !conds.is_empty() {
                        map.insert(fid, conds);
                    }
                }
            }
            _ => {}
        }

        map
    }

    pub fn parse_lot_edit_html(
        html_str: &str,
        offer_id_hint: Option<&str>,
        node_id_hint: Option<&str>,
    ) -> Result<FunPayLotEditForm> {
        let document = Html::parse_document(html_str);
        if html_str.contains("account/login") && html_str.contains("form-signin") {
            return Err(anyhow!("Сессия FunPay не авторизована для редактирования лотов"));
        }

        let form_sel = Selector::parse(
            "form.form-offer-editor, form[action*='offerSave'], form[action*='offerEdit'], form[method='post'], form[method='POST']"
        ).unwrap();
        let csrf_sel = Selector::parse("input[name='csrf_token']").unwrap();

        let form = document
            .select(&form_sel)
            .find(|f| f.select(&csrf_sel).next().is_some())
            .or_else(|| document.select(&form_sel).next())
            .ok_or_else(|| anyhow!("Форма редактирования лота FunPay не найдена (возможно, лот не принадлежит этому аккаунту)"))?;

        let mut raw_fields: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        let mut fields: Vec<FunPayLotFormField> = Vec::new();
        let mut seen_visible: std::collections::HashMap<String, usize> = std::collections::HashMap::new();

        let control_sel = Selector::parse("input[name], select[name], textarea[name]").unwrap();
        let group_sel = Selector::parse(".form-group, .lot-field").unwrap();
        let label_sel = Selector::parse("label.control-label, label, .lot-field-label").unwrap();
        let option_sel = Selector::parse("option").unwrap();

        let data_conditions_map = Self::parse_lot_field_conditions_map(&document, &form);

        // Map element -> closest label, data-id, and inline conditions
        let mut labels_by_name: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        let mut field_ids_by_name: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        let mut inline_conditions_by_name: std::collections::HashMap<String, Vec<FunPayLotFieldCondition>> =
            std::collections::HashMap::new();

        for grp in form.select(&group_sel) {
            let lbl = grp
                .select(&label_sel)
                .next()
                .map(|l| Self::normalize_spaces(&l.text().collect::<Vec<_>>().join(" ")))
                .filter(|s| !s.is_empty());
            let grp_data_id = grp
                .value()
                .attr("data-id")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let grp_conds = grp
                .value()
                .attr("data-conditions")
                .or_else(|| grp.value().attr("data-condition"))
                .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
                .map(|v| Self::parse_conditions_value(&v))
                .filter(|c| !c.is_empty());

            for ctrl in grp.select(&control_sel) {
                if let Some(nm) = ctrl.value().attr("name") {
                    if let Some(ref lbl_text) = lbl {
                        labels_by_name.entry(nm.to_string()).or_insert_with(|| lbl_text.clone());
                    }
                    if let Some(ref did) = grp_data_id {
                        field_ids_by_name.entry(nm.to_string()).or_insert_with(|| did.clone());
                    }
                    if let Some(ref conds) = grp_conds {
                        inline_conditions_by_name
                            .entry(nm.to_string())
                            .or_insert_with(|| conds.clone());
                    }
                }
            }
        }

        // Collect `.lot-field-radio-box` button options (FunPay uses `<input type="hidden" class="lot-field-input">` + `<button>`)
        let radio_box_sel = Selector::parse(".lot-field-radio-box").unwrap();
        let button_sel = Selector::parse("button").unwrap();
        let mut radio_box_options_by_name: std::collections::HashMap<String, Vec<FunPayLotFieldOption>> =
            std::collections::HashMap::new();
        for rbox in form.select(&radio_box_sel) {
            if let Some(hidden_ctrl) = rbox.select(&control_sel).next() {
                if let Some(nm) = hidden_ctrl.value().attr("name").map(str::trim).filter(|s| !s.is_empty()) {
                    let mut opts = Vec::new();
                    for btn in rbox.select(&button_sel) {
                        let bv = btn.value().attr("value").unwrap_or("").to_string();
                        let bl = Self::normalize_spaces(&btn.text().collect::<Vec<_>>().join(" "));
                        if !bv.is_empty() || !bl.is_empty() {
                            opts.push(FunPayLotFieldOption {
                                value: bv,
                                label: if bl.is_empty() { "—".to_string() } else { bl },
                            });
                        }
                    }
                    if !opts.is_empty() {
                        radio_box_options_by_name.insert(nm.to_string(), opts);
                    }
                }
            }
        }

        // Collect radio groups up-front so `.lot-field-radio-box` renders as a selectable field
        let mut radio_groups: std::collections::HashMap<String, (Vec<FunPayLotFieldOption>, String)> =
            std::collections::HashMap::new();
        for el in form.select(&control_sel) {
            if el.value().name() != "input" {
                continue;
            }
            let input_type = el.value().attr("type").unwrap_or("text").to_ascii_lowercase();
            if input_type != "radio" {
                continue;
            }
            let Some(name) = el.value().attr("name").map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let rv = el.value().attr("value").unwrap_or("on").to_string();
            let rl = el
                .value()
                .attr("data-label")
                .map(str::to_string)
                .or_else(|| {
                    let txt = Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" "));
                    if txt.is_empty() { None } else { Some(txt) }
                })
                .unwrap_or_else(|| rv.clone());
            let entry = radio_groups
                .entry(name.to_string())
                .or_insert_with(|| (Vec::new(), String::new()));
            entry.0.push(FunPayLotFieldOption {
                value: rv.clone(),
                label: rl,
            });
            if el.value().attr("checked").is_some() {
                entry.1 = rv;
            }
        }

        for el in form.select(&control_sel) {
            let Some(name) = el.value().attr("name").map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let tag = el.value().name();
            let input_type = el.value().attr("type").unwrap_or("text").to_ascii_lowercase();

            if input_type == "submit" || input_type == "button" || input_type == "file" {
                continue;
            }

            if tag == "input" && input_type == "hidden" {
                let val = el.value().attr("value").unwrap_or("").to_string();
                raw_fields.insert(name.to_string(), val.clone());
                if let Some(rbox_opts) = radio_box_options_by_name.remove(name) {
                    let label = labels_by_name
                        .get(name)
                        .cloned()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| Self::fallback_lot_field_label(name));
                    let field_id = field_ids_by_name
                        .get(name)
                        .cloned()
                        .unwrap_or_else(|| Self::extract_lot_field_id(name));
                    let bracket_id = Self::extract_lot_field_id(name);
                    let conditions = inline_conditions_by_name
                        .get(name)
                        .cloned()
                        .or_else(|| data_conditions_map.get(&field_id).cloned())
                        .or_else(|| data_conditions_map.get(&bracket_id).cloned())
                        .or_else(|| data_conditions_map.get(name).cloned())
                        .unwrap_or_default();
                    let form_field = FunPayLotFormField {
                        name: name.to_string(),
                        label,
                        field_type: "select".to_string(),
                        value: val,
                        placeholder: None,
                        options: rbox_opts,
                        required: false,
                        field_id: Some(field_id),
                        conditions,
                    };
                    if let Some(&existing_idx) = seen_visible.get(name) {
                        fields[existing_idx] = form_field;
                    } else {
                        seen_visible.insert(name.to_string(), fields.len());
                        fields.push(form_field);
                    }
                }
                continue;
            }

            let (field_type, val, options) = if tag == "select" {
                let mut opts = Vec::new();
                let mut selected_val: Option<String> = None;
                for opt in el.select(&option_sel) {
                    let ov = opt.value().attr("value").unwrap_or("").to_string();
                    let ol = Self::normalize_spaces(&opt.text().collect::<Vec<_>>().join(" "));
                    if opt.value().attr("selected").is_some() {
                        selected_val = Some(ov.clone());
                    }
                    opts.push(FunPayLotFieldOption {
                        value: ov,
                        label: if ol.is_empty() { "—".to_string() } else { ol },
                    });
                }
                let final_val = selected_val
                    .or_else(|| opts.first().map(|o| o.value.clone()))
                    .unwrap_or_default();
                ("select".to_string(), final_val, opts)
            } else if tag == "textarea" {
                let txt = el.text().collect::<String>();
                ("textarea".to_string(), txt, Vec::new())
            } else if input_type == "checkbox" || input_type == "radio" {
                let is_checked = el.value().attr("checked").is_some();
                if input_type == "radio" {
                    if seen_visible.contains_key(name) {
                        continue;
                    }
                    let (opts, chosen) = radio_groups.remove(name).unwrap_or_default();
                    let final_val = if !chosen.is_empty() {
                        chosen
                    } else {
                        opts.first().map(|o| o.value.clone()).unwrap_or_default()
                    };
                    ("select".to_string(), final_val, opts)
                } else {
                    let cb_val = if is_checked {
                        el.value().attr("value").unwrap_or("on").to_string()
                    } else {
                        String::new()
                    };
                    ("checkbox".to_string(), cb_val, Vec::new())
                }
            } else {
                let ft = if input_type == "number" || name == "price" || name == "amount" {
                    "number".to_string()
                } else {
                    "text".to_string()
                };
                let iv = el.value().attr("value").unwrap_or("").to_string();
                (ft, iv, Vec::new())
            };

            raw_fields.insert(name.to_string(), val.clone());

            if matches!(name, "csrf_token" | "form_created_at" | "offer_id" | "node_id" | "deleted" | "location") {
                continue;
            }

            let label = labels_by_name
                .get(name)
                .cloned()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| Self::fallback_lot_field_label(name));

            let placeholder = el
                .value()
                .attr("placeholder")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let required = el.value().attr("required").is_some();
            let field_id = field_ids_by_name
                .get(name)
                .cloned()
                .or_else(|| {
                    el.value()
                        .attr("data-id")
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| Self::extract_lot_field_id(name));
            let bracket_id = Self::extract_lot_field_id(name);
            let conditions = inline_conditions_by_name
                .get(name)
                .cloned()
                .or_else(|| {
                    el.value()
                        .attr("data-conditions")
                        .or_else(|| el.value().attr("data-condition"))
                        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
                        .map(|v| Self::parse_conditions_value(&v))
                        .filter(|c| !c.is_empty())
                })
                .or_else(|| data_conditions_map.get(&field_id).cloned())
                .or_else(|| data_conditions_map.get(&bracket_id).cloned())
                .or_else(|| data_conditions_map.get(name).cloned())
                .unwrap_or_default();

            let form_field = FunPayLotFormField {
                name: name.to_string(),
                label,
                field_type,
                value: val,
                placeholder,
                options,
                required,
                field_id: Some(field_id),
                conditions,
            };

            if let Some(&existing_idx) = seen_visible.get(name) {
                fields[existing_idx] = form_field;
            } else {
                seen_visible.insert(name.to_string(), fields.len());
                fields.push(form_field);
            }
        }

        let (_uid, page_csrf, _uname) = Self::extract_page_identity(html_str);
        let csrf_token = raw_fields
            .get("csrf_token")
            .cloned()
            .filter(|s| !s.is_empty())
            .unwrap_or(page_csrf);
        let form_created_at = raw_fields.get("form_created_at").cloned().unwrap_or_default();

        let offer_id = raw_fields
            .get("offer_id")
            .cloned()
            .filter(|s| !s.is_empty())
            .or_else(|| offer_id_hint.map(str::to_string))
            .unwrap_or_else(|| "0".to_string());

        let back_sel = Selector::parse("a.js-back-link, a[href*='/lots/'], a[href*='/chips/'], h1.page-header, .page-header").unwrap();
        let mut category_name = "Категория FunPay".to_string();
        let mut discovered_node: Option<String> = None;
        for el in document.select(&back_sel) {
            let txt = Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" "));
            if category_name == "Категория FunPay" && !txt.is_empty() && !txt.eq_ignore_ascii_case("редактирование предложения") {
                category_name = txt;
            }
            if discovered_node.is_none() {
                if let Some(href) = el.value().attr("href") {
                    discovered_node = Self::extract_node_id_from_href(href);
                }
            }
        }

        let node_id = raw_fields
            .get("node_id")
            .cloned()
            .filter(|s| !s.is_empty())
            .or(discovered_node)
            .or_else(|| node_id_hint.map(str::to_string))
            .unwrap_or_default();

        raw_fields.insert("offer_id".to_string(), offer_id.clone());
        if !node_id.is_empty() {
            raw_fields.insert("node_id".to_string(), node_id.clone());
        }

        Ok(FunPayLotEditForm {
            offer_id,
            node_id,
            category_name,
            csrf_token,
            form_created_at,
            raw_fields,
            fields,
        })
    }

    pub async fn get_lot_edit_form(
        &self,
        golden_key: &str,
        offer_id: Option<&str>,
        node_id: Option<&str>,
    ) -> Result<FunPayLotEditForm> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            let oid = offer_id.unwrap_or("0").to_string();
            let nid = node_id.unwrap_or("99").to_string();
            let mock_lot = Self::mock_lots().into_iter().find(|l| l.id == oid);
            let mut raw = std::collections::BTreeMap::new();
            raw.insert("offer_id".into(), oid.clone());
            raw.insert("node_id".into(), nid.clone());
            raw.insert("location".into(), "trade".into());
            raw.insert("fields[summary][ru]".into(), mock_lot.as_ref().map(|l| l.title.clone()).unwrap_or_default());
            raw.insert("fields[summary][en]".into(), "Instant delivery 24/7".into());
            raw.insert("fields[desc][ru]".into(), "Быстрая и безопасная выдача сразу после оплаты.".into());
            raw.insert("fields[desc][en]".into(), "Fast and safe delivery right after payment.".into());
            raw.insert("fields[payment_msg][ru]".into(), "Спасибо за покупку! Укажите данные для получения.".into());
            raw.insert("fields[payment_msg][en]".into(), "Thank you for your order! Please provide delivery details.".into());
            raw.insert("price".into(), "150".into());
            raw.insert("amount".into(), "50".into());
            raw.insert("active".into(), "on".into());
            raw.insert("auto_delivery".into(), "".into());
            raw.insert("secrets".into(), "".into());

            let fields = vec![
                FunPayLotFormField {
                    name: "fields[summary][ru]".into(),
                    label: "Краткое описание (RU)".into(),
                    field_type: "text".into(),
                    value: raw["fields[summary][ru]"].clone(),
                    placeholder: Some("Например: Пополнение Steam 24/7".into()),
                    options: Vec::new(),
                    required: true,
                    field_id: Some("summary".into()),
                    conditions: Vec::new(),
                },
                FunPayLotFormField {
                    name: "fields[summary][en]".into(),
                    label: "Краткое описание (EN)".into(),
                    field_type: "text".into(),
                    value: raw["fields[summary][en]"].clone(),
                    placeholder: None,
                    options: Vec::new(),
                    required: false,
                    field_id: Some("summary".into()),
                    conditions: Vec::new(),
                },
                FunPayLotFormField {
                    name: "fields[desc][ru]".into(),
                    label: "Подробное описание (RU)".into(),
                    field_type: "textarea".into(),
                    value: raw["fields[desc][ru]"].clone(),
                    placeholder: None,
                    options: Vec::new(),
                    required: false,
                    field_id: Some("desc".into()),
                    conditions: Vec::new(),
                },
                FunPayLotFormField {
                    name: "fields[desc][en]".into(),
                    label: "Подробное описание (EN)".into(),
                    field_type: "textarea".into(),
                    value: raw["fields[desc][en]"].clone(),
                    placeholder: None,
                    options: Vec::new(),
                    required: false,
                    field_id: Some("desc".into()),
                    conditions: Vec::new(),
                },
                FunPayLotFormField {
                    name: "fields[payment_msg][ru]".into(),
                    label: "Сообщение покупателю после оплаты (RU)".into(),
                    field_type: "textarea".into(),
                    value: raw["fields[payment_msg][ru]"].clone(),
                    placeholder: None,
                    options: Vec::new(),
                    required: false,
                    field_id: Some("payment_msg".into()),
                    conditions: Vec::new(),
                },
                FunPayLotFormField {
                    name: "fields[payment_msg][en]".into(),
                    label: "Сообщение покупателю после оплаты (EN)".into(),
                    field_type: "textarea".into(),
                    value: raw["fields[payment_msg][en]"].clone(),
                    placeholder: None,
                    options: Vec::new(),
                    required: false,
                    field_id: Some("payment_msg".into()),
                    conditions: Vec::new(),
                },
                FunPayLotFormField {
                    name: "price".into(),
                    label: "Цена".into(),
                    field_type: "number".into(),
                    value: "150".into(),
                    placeholder: Some("0.00".into()),
                    options: Vec::new(),
                    required: true,
                    field_id: Some("price".into()),
                    conditions: Vec::new(),
                },
                FunPayLotFormField {
                    name: "amount".into(),
                    label: "Наличие (шт.)".into(),
                    field_type: "number".into(),
                    value: "50".into(),
                    placeholder: Some("1".into()),
                    options: Vec::new(),
                    required: false,
                    field_id: Some("amount".into()),
                    conditions: Vec::new(),
                },
                FunPayLotFormField {
                    name: "active".into(),
                    label: "Активен (показывать в продаже)".into(),
                    field_type: "checkbox".into(),
                    value: "on".into(),
                    placeholder: None,
                    options: Vec::new(),
                    required: false,
                    field_id: Some("active".into()),
                    conditions: Vec::new(),
                },
                FunPayLotFormField {
                    name: "auto_delivery".into(),
                    label: "Автоматическая выдача".into(),
                    field_type: "checkbox".into(),
                    value: "".into(),
                    placeholder: None,
                    options: Vec::new(),
                    required: false,
                    field_id: Some("auto_delivery".into()),
                    conditions: Vec::new(),
                },
                FunPayLotFormField {
                    name: "secrets".into(),
                    label: "Товары для автовыдачи (по 1 на строку)".into(),
                    field_type: "textarea".into(),
                    value: "".into(),
                    placeholder: Some("KEY-1\nKEY-2".into()),
                    options: Vec::new(),
                    required: false,
                    field_id: Some("secrets".into()),
                    conditions: Vec::new(),
                },
            ];

            return Ok(FunPayLotEditForm {
                offer_id: oid,
                node_id: nid,
                category_name: mock_lot.map(|l| l.category).unwrap_or_else(|| "Steam Пополнение".into()),
                csrf_token: "demo_csrf".into(),
                form_created_at: "1700000000".into(),
                raw_fields: raw,
                fields,
            });
        }

        let account_key = Self::account_key(trimmed_key);
        self.safety
            .circuit_breaker
            .check_permission()
            .await
            .map_err(|e| anyhow!("{e}"))?;
        self.safety
            .rate_limiter
            .acquire(account_key, ActionType::GeneralHttp)
            .await;

        let clean_offer = offer_id.map(str::trim).filter(|s| !s.is_empty() && *s != "0");
        let clean_node = node_id.map(str::trim).filter(|s| !s.is_empty());
        let url = match (clean_node, clean_offer) {
            (Some(n), Some(o)) => format!("https://funpay.com/lots/offerEdit?node={}&offer={}", n, o),
            (None, Some(o)) => format!("https://funpay.com/lots/offerEdit?offer={}", o),
            (Some(n), None) => format!("https://funpay.com/lots/offerEdit?node={}", n),
            (None, None) => return Err(anyhow!("Укажите ID лота (offer_id) или категории (node_id)")),
        };

        let session = self.ensure_session(trimmed_key).await.ok();
        let cookie_header = session
            .as_ref()
            .map(|s| Self::build_cookie_header(trimmed_key, s))
            .unwrap_or_else(|| format!("golden_key={}; cookie_prefs=1", trimmed_key));

        let resp = self
            .http
            .get(&url)
            .header(reqwest::header::COOKIE, &cookie_header)
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .send()
            .await?;

        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if let Some(challenge) = WafInspector::inspect_response(status, &body) {
            self.safety.circuit_breaker.trip(format!("FunPay WAF challenge: {:?}", challenge)).await;
            return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
        }
        if !status.is_success() {
            self.safety.handle_response_error(status.as_u16(), &body).await;
            return Err(anyhow!("Ошибка загрузки формы лота FunPay: HTTP {}", status));
        }

        self.safety.circuit_breaker.record_success().await;
        Self::parse_lot_edit_html(&body, clean_offer, clean_node)
    }

    pub async fn save_lot_form(
        &self,
        golden_key: &str,
        mut fields: std::collections::BTreeMap<String, String>,
    ) -> Result<FunPayLotSaveResult> {
        let trimmed_key = golden_key.trim();
        if trimmed_key.starts_with("mock_") || trimmed_key.starts_with("demo_") {
            let oid = fields.get("offer_id").cloned().filter(|s| !s.is_empty() && s != "0").unwrap_or_else(|| "77799".into());
            return Ok(FunPayLotSaveResult {
                ok: true,
                offer_id: Some(oid.clone()),
                url: Some(format!("https://funpay.com/lots/offer?id={}", oid)),
                message: Some("Лот сохранён (демо-режим)".into()),
            });
        }

        self.safety
            .circuit_breaker
            .check_permission()
            .await
            .map_err(|e| anyhow!("{e}"))?;
        self.safety
            .rate_limiter
            .acquire(Self::account_key(trimmed_key), ActionType::GeneralHttp)
            .await;

        if matches!(fields.get("deleted").map(String::as_str), Some("" | "0")) {
            fields.remove("deleted");
        }
        if matches!(fields.get("active").map(String::as_str), Some("" | "0" | "false")) {
            fields.remove("active");
        }
        if matches!(fields.get("auto_delivery").map(String::as_str), Some("" | "0" | "false")) {
            fields.remove("auto_delivery");
        }
        if !fields.contains_key("location") {
            fields.insert("location".to_string(), "trade".to_string());
        }
        if let Some(price_val) = fields.get_mut("price") {
            *price_val = price_val.trim().replace(',', ".");
        }

        for attempt in 0..2 {
            let session = if attempt == 0 {
                self.ensure_session(trimmed_key).await?
            } else {
                self.refresh_session(trimmed_key).await?
            };
            let cookie_header = Self::build_cookie_header(trimmed_key, &session);
            let mut payload = fields.clone();
            if attempt > 0 || payload.get("csrf_token").map(|s| s.is_empty()).unwrap_or(true) {
                payload.insert("csrf_token".to_string(), session.csrf_token.clone());
            }

            let csrf_hdr = payload
                .get("csrf_token")
                .cloned()
                .unwrap_or_else(|| session.csrf_token.clone());

            let form_pairs: Vec<(String, String)> = payload.into_iter().collect();
            let resp = self
                .http
                .post("https://funpay.com/lots/offerSave")
                .header(reqwest::header::COOKIE, &cookie_header)
                .header("X-Requested-With", "XMLHttpRequest")
                .header("X-Csrf-Token", &csrf_hdr)
                .header("Accept", "application/json, text/javascript, */*; q=0.01")
                .header("Origin", "https://funpay.com")
                .header(reqwest::header::REFERER, "https://funpay.com/lots/offerEdit")
                .form(&form_pairs)
                .send()
                .await?;

            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            if let Some(challenge) = WafInspector::inspect_response(status, &body) {
                self.safety.circuit_breaker.trip(format!("FunPay WAF: {:?}", challenge)).await;
                return Err(anyhow!("FunPay WAF/Captcha challenge: {:?}", challenge));
            }

            let parsed = serde_json::from_str::<serde_json::Value>(&body).ok();
            let msg_str = parsed
                .as_ref()
                .and_then(|v| v.get("msg").and_then(|m| m.as_str()))
                .unwrap_or("")
                .to_string();

            let is_csrf_retry = attempt == 0
                && (status.as_u16() == 400
                    || msg_str.to_lowercase().contains("csrf")
                    || msg_str.to_lowercase().contains("обновит"));
            if is_csrf_retry {
                continue;
            }

            if !status.is_success() {
                self.safety.handle_response_error(status.as_u16(), &body).await;
                return Err(anyhow!("Ошибка сохранения лота (HTTP {}): {}", status, if msg_str.is_empty() { &body } else { &msg_str }));
            }

            if let Some(val) = parsed {
                let err_flag = val.get("error").map(|e| e.as_bool().unwrap_or(false) || e.as_i64().unwrap_or(0) != 0).unwrap_or(false);
                let mut err_details = Vec::new();
                if let Some(errs) = val.get("errors") {
                    if let Some(arr) = errs.as_array() {
                        for item in arr {
                            if let Some(s) = item.as_str() {
                                err_details.push(s.to_string());
                            } else if let Some(pair) = item.as_array() {
                                if let Some(s) = pair.get(1).and_then(|x| x.as_str()) {
                                    err_details.push(s.to_string());
                                }
                            }
                        }
                    } else if let Some(obj) = errs.as_object() {
                        for (_k, v) in obj {
                            if let Some(s) = v.as_str() {
                                err_details.push(s.to_string());
                            }
                        }
                    }
                }

                if err_flag || !err_details.is_empty() {
                    let combined = if !err_details.is_empty() {
                        err_details.join("; ")
                    } else if !msg_str.is_empty() {
                        msg_str
                    } else {
                        "FunPay отклонил сохранение лота".to_string()
                    };
                    return Err(anyhow!(combined));
                }

                self.safety.circuit_breaker.record_success().await;
                let saved_id = val
                    .get("offerId")
                    .or_else(|| val.get("offer_id"))
                    .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())));
                let url = val.get("url").and_then(|v| v.as_str()).map(Self::normalize_url);
                return Ok(FunPayLotSaveResult {
                    ok: true,
                    offer_id: saved_id,
                    url,
                    message: if msg_str.is_empty() { None } else { Some(msg_str) },
                });
            }

            self.safety.circuit_breaker.record_success().await;
            return Ok(FunPayLotSaveResult {
                ok: true,
                offer_id: fields.get("offer_id").cloned(),
                url: None,
                message: None,
            });
        }

        Err(anyhow!("Не удалось сохранить лот после обновления CSRF-токена"))
    }

    pub async fn delete_lot(&self, golden_key: &str, offer_id: &str) -> Result<()> {
        let mut fields = std::collections::BTreeMap::new();
        fields.insert("offer_id".to_string(), offer_id.trim().to_string());
        fields.insert("deleted".to_string(), "1".to_string());
        self.save_lot_form(golden_key, fields).await?;
        Ok(())
    }

    fn normalize_spaces(raw: &str) -> String {
        raw.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn detect_currency(raw: &str) -> String {
        let lower = raw.to_lowercase();
        if raw.contains('$') || lower.contains("usd") {
            "$".to_string()
        } else if raw.contains('€') || lower.contains("eur") {
            "€".to_string()
        } else {
            "₽".to_string()
        }
    }

    /// Parse active lots from user profile HTML (`https://funpay.com/users/<id>/`).
    pub fn parse_user_lots_html(html_str: &str) -> Result<Vec<FunPayLotRecord>> {
        let document = Html::parse_document(html_str);
        let offer_sel = Selector::parse(".offer").unwrap();
        let cat_sel = Selector::parse(".offer-list-title h3, .offer-list-title a, .offer-list-title").unwrap();
        let item_sel = Selector::parse("a.tc-item, .tc-item").unwrap();
        let title_sel = Selector::parse(".tc-desc-text, .tc-desc").unwrap();
        let price_sel = Selector::parse(".tc-price").unwrap();
        let amount_sel = Selector::parse(".tc-amount").unwrap();

        let mut lots = Vec::new();
        let mut seen_ids = std::collections::HashSet::new();

        let extract_row = |item: scraper::ElementRef, category: &str, node_id: Option<&str>, lots: &mut Vec<FunPayLotRecord>, seen_ids: &mut std::collections::HashSet<String>| {
            let href = item.value().attr("href").unwrap_or("").trim();
            if href.is_empty() && !item.value().classes().any(|c| c == "tc-item") {
                return;
            }
            let id = href
                .split("id=")
                .nth(1)
                .and_then(|s| s.split(['&', '#']).next())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("lot_{}", lots.len() + 1));
            if !seen_ids.insert(id.clone()) {
                return;
            }
            let title = item
                .select(&title_sel)
                .next()
                .map(|el| Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" ")))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Лот".to_string());
            let price_text = item
                .select(&price_sel)
                .next()
                .map(|el| Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" ")))
                .unwrap_or_default();
            let amount_text = item
                .select(&amount_sel)
                .next()
                .map(|el| Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" ")))
                .filter(|s| !s.is_empty());
            let url = if href.is_empty() {
                String::new()
            } else {
                Self::normalize_url(href)
            };
            lots.push(FunPayLotRecord {
                id,
                category: category.to_string(),
                node_id: node_id.map(str::to_string),
                title,
                price_text,
                amount_text,
                url,
            });
        };

        let cat_link_sel = Selector::parse(".offer-list-title a").unwrap();
        for offer in document.select(&offer_sel) {
            let category = offer
                .select(&cat_sel)
                .next()
                .map(|el| Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" ")))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Предложения".to_string());
            let node_id = offer
                .select(&cat_link_sel)
                .next()
                .and_then(|a| a.value().attr("href"))
                .and_then(Self::extract_node_id_from_href);
            for item in offer.select(&item_sel) {
                extract_row(item, &category, node_id.as_deref(), &mut lots, &mut seen_ids);
            }
        }

        if lots.is_empty() {
            let loose_sel = Selector::parse("a.tc-item[href*='/lots/offer']").unwrap();
            for item in document.select(&loose_sel) {
                extract_row(item, "Предложения", None, &mut lots, &mut seen_ids);
            }
        }

        Ok(lots)
    }

    /// Parse reviews from user profile HTML.
    pub fn parse_user_reviews_html(html_str: &str) -> Result<Vec<FunPayReviewRecord>> {
        let document = Html::parse_document(html_str);
        let review_sel = Selector::parse(".review-item").unwrap();
        let author_sel = Selector::parse(".review-item-user a, .review-item-head .media-user-name a, .media-user-name a, .media-user-name, .review-item-author").unwrap();
        let avatar_img_sel = Selector::parse(".review-item-head .avatar-photo img, .media-user-avatar img, .avatar-photo img, img[src*='/avatar/']").unwrap();
        let rating_sel = Selector::parse(".rating > div, .rating, [class*='rating']").unwrap();
        let text_sel = Selector::parse(".review-item-text").unwrap();
        let date_sel = Selector::parse(".review-item-date").unwrap();
        let reply_sel = Selector::parse(".review-item-answer-text, .review-item-answer p, .review-item-answer").unwrap();
        let reply_head_sel = Selector::parse(".review-item-answer-head").unwrap();
        let detail_sel = Selector::parse(".review-item-detail").unwrap();
        let order_link_sel = Selector::parse("a[href*='/orders/'], .review-item-order a, .review-item-order").unwrap();

        let mut list = Vec::new();
        let mut idx = 1;

        for el in document.select(&review_sel) {
            let author = el.select(&author_sel)
                .next()
                .map(|a| Self::normalize_spaces(&a.text().collect::<Vec<_>>().join(" ")))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Покупатель #{}", idx));

            let avatar_url = Self::extract_avatar_url(&el).or_else(|| {
                el.select(&avatar_img_sel)
                    .next()
                    .and_then(|img| img.value().attr("src").or_else(|| img.value().attr("data-src")))
                    .map(Self::normalize_url)
                    .filter(|s| !s.is_empty())
            });

            let mut rating = 5;
            for r_el in el.select(&rating_sel) {
                let mut matched = false;
                for class_name in r_el.value().classes() {
                    if let Some(num_str) = class_name.strip_prefix("rating") {
                        if let Ok(n) = num_str.parse::<u8>() {
                            rating = n.clamp(1, 5);
                            matched = true;
                            break;
                        }
                    }
                }
                if matched {
                    break;
                }
            }

            let text = el.select(&text_sel)
                .next()
                .map(|t| Self::normalize_spaces(&t.text().collect::<Vec<_>>().join(" ")))
                .unwrap_or_default();

            let date_str = el.select(&date_sel)
                .next()
                .map(|d| Self::normalize_spaces(&d.text().collect::<Vec<_>>().join(" ")))
                .unwrap_or_default();

            let seller_reply = el.select(&reply_sel)
                .next()
                .map(|r| {
                    let full = Self::normalize_spaces(&r.text().collect::<Vec<_>>().join(" "));
                    if let Some(head) = r.select(&reply_head_sel).next() {
                        let head_txt = Self::normalize_spaces(&head.text().collect::<Vec<_>>().join(" "));
                        if !head_txt.is_empty() && full.starts_with(&head_txt) {
                            return full[head_txt.len()..].trim().to_string();
                        }
                    }
                    full
                })
                .filter(|s| !s.is_empty());

            let product_name = el.select(&detail_sel)
                .next()
                .map(|p| Self::normalize_spaces(&p.text().collect::<Vec<_>>().join(" ")))
                .filter(|s| !s.is_empty());

            let mut id = el.value().attr("data-order")
                .map(|s| s.trim().trim_start_matches('#').to_string())
                .filter(|s| !s.is_empty());

            if id.is_none() {
                for link in el.select(&order_link_sel) {
                    if let Some(href) = link.value().attr("href") {
                        if let Some(part) = href.split("/orders/").nth(1) {
                            let clean = part.split(['/', '?', '#']).next().unwrap_or("").trim().trim_start_matches('#');
                            if !clean.is_empty() {
                                id = Some(clean.to_string());
                                break;
                            }
                        }
                    }
                    let txt = link.text().collect::<Vec<_>>().join(" ");
                    if let Some(pos) = txt.find('#') {
                        let candidate: String = txt[pos + 1..]
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric())
                            .collect();
                        if candidate.len() >= 4 {
                            id = Some(candidate);
                            break;
                        }
                    }
                }
            }

            if id.is_none() {
                if let Some(ref detail) = product_name {
                    if let Some(pos) = detail.find('#') {
                        let candidate: String = detail[pos + 1..]
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric())
                            .collect();
                        if candidate.len() >= 4 {
                            id = Some(candidate);
                        }
                    }
                }
            }

            let id = id
                .or_else(|| el.value().attr("id").map(|s| s.trim().trim_start_matches("review-").to_string()).filter(|s| !s.is_empty()))
                .unwrap_or_else(|| format!("REV_{}", idx));

            idx += 1;

            list.push(FunPayReviewRecord {
                id,
                author,
                avatar_url,
                rating,
                text,
                date_str,
                seller_reply,
                product_name,
            });
        }

        Ok(list)
    }

    /// Extract peer numeric user ID from FunPay chat page HTML.
    pub fn extract_peer_user_id_from_html(html_str: &str, self_user_id: u64) -> Option<String> {
        let document = Html::parse_document(html_str);
        let header_sel = Selector::parse(
            ".chat-header a[href*='/users/'], .chat-head a[href*='/users/'], .media-user-name a[href*='/users/']",
        )
        .unwrap();
        for link in document.select(&header_sel) {
            if let Some(href) = link.value().attr("href") {
                let uid = Self::extract_user_id_from_href(href);
                if uid > 0 && uid != self_user_id {
                    return Some(uid.to_string());
                }
            }
        }

        let msg_link_sel = Selector::parse("a.chat-msg-author-link[href*='/users/'], .chat-msg-item a[href*='/users/']").unwrap();
        for link in document.select(&msg_link_sel) {
            if let Some(href) = link.value().attr("href") {
                let uid = Self::extract_user_id_from_href(href);
                if uid > 0 && uid != self_user_id {
                    return Some(uid.to_string());
                }
            }
        }
        None
    }

    /// Parse complete user profile page (`https://funpay.com/users/<id>/`) in one pass.
    pub fn parse_user_profile_html(html_str: &str, user_id: &str) -> Result<FunPayUserProfile> {
        let document = Html::parse_document(html_str);

        let name_sel = Selector::parse(".profile h1 .mr4, .profile h1 span:first-child").unwrap();
        let h1_sel = Selector::parse(".profile h1").unwrap();
        let mut username = document
            .select(&name_sel)
            .next()
            .map(|el| Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" ")))
            .filter(|s| !s.is_empty());
        if username.is_none() {
            if let Some(h1) = document.select(&h1_sel).next() {
                let txt = h1
                    .children()
                    .filter_map(|c| c.value().as_text().map(|t| t.text.as_ref()))
                    .collect::<Vec<_>>()
                    .join(" ");
                let cleaned = Self::normalize_spaces(&txt);
                if !cleaned.is_empty() {
                    username = Some(cleaned);
                }
            }
        }
        let username = username.unwrap_or_else(|| format!("Пользователь #{}", user_id));

        let avatar_sel = Selector::parse(".profile-cover .avatar-photo, .avatar-photo").unwrap();
        let avatar_url = document
            .select(&avatar_sel)
            .next()
            .and_then(|el| Self::extract_avatar_url(&el));

        let cover_sel = Selector::parse(".profile-cover-img, .fxn-cover-pic").unwrap();
        let cover_url = document.select(&cover_sel).next().and_then(|el| {
            el.value()
                .attr("data-fxn-banner")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(Self::normalize_url)
                .or_else(|| {
                    el.value()
                        .attr("style")
                        .and_then(Self::extract_url_from_style)
                        .map(|raw| Self::normalize_url(&raw))
                        .filter(|s| !s.is_empty())
                })
        });

        let status_sel = Selector::parse(".profile .media-user-status, .media-user-status").unwrap();
        let h1_online = document
            .select(&h1_sel)
            .next()
            .map(|el| el.value().classes().any(|c| c == "online"))
            .unwrap_or(false);
        let status_raw = document
            .select(&status_sel)
            .next()
            .map(|el| Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" ")))
            .unwrap_or_default();
        let status_lower = status_raw.to_lowercase();
        let is_online = h1_online
            || status_lower.contains("онлайн")
            || status_lower.contains("online")
            || status_lower == "в сети";
        let status_text = if is_online {
            "В сети".to_string()
        } else if !status_raw.is_empty() {
            status_raw
        } else {
            "Не в сети".to_string()
        };

        let mut registered_at: Option<String> = None;
        let mut registered_ago: Option<String> = None;
        let param_sel = Selector::parse(".profile-header-cols .param-item").unwrap();
        let param_title_sel = Selector::parse("h5").unwrap();
        let param_val_sel = Selector::parse("div").unwrap();
        for param in document.select(&param_sel) {
            let heading = param
                .select(&param_title_sel)
                .next()
                .map(|h| h.text().collect::<Vec<_>>().join(" ").to_lowercase())
                .unwrap_or_default();
            if heading.contains("регистр") || heading.contains("registered") {
                if let Some(val_div) = param.select(&param_val_sel).next() {
                    let raw = val_div.text().collect::<Vec<_>>().join("\n");
                    let lines: Vec<String> = raw
                        .lines()
                        .map(Self::normalize_spaces)
                        .filter(|s| !s.is_empty())
                        .collect();
                    if let Some(first) = lines.first() {
                        registered_at = Some(first.clone());
                    }
                    if let Some(second) = lines.get(1) {
                        registered_ago = Some(second.clone());
                    }
                }
            }
        }

        let rating_big_sel = Selector::parse(".rating-value .big, .rating-value").unwrap();
        let rating_value = document.select(&rating_big_sel).next().and_then(|el| {
            let txt = Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" "));
            let token = txt.split_whitespace().next().unwrap_or("");
            token.replace(',', ".").parse::<f64>().ok()
        });

        let rating_count_sel = Selector::parse(".rating-full-count a, .rating-full-count").unwrap();
        let reviews_count = document.select(&rating_count_sel).next().and_then(|el| {
            let txt = el.text().collect::<Vec<_>>().join(" ");
            let digits: String = txt.chars().filter(|c| c.is_ascii_digit()).collect();
            digits.parse::<u32>().ok()
        });

        let mut rating_distribution = Vec::with_capacity(5);
        for star in (1..=5).rev() {
            let sel = Selector::parse(&format!(".rating-full-item{} .rating-progress > div", star)).unwrap();
            let pct = document
                .select(&sel)
                .next()
                .and_then(|el| el.value().attr("style"))
                .and_then(|st| {
                    st.split("width:")
                        .nth(1)
                        .and_then(|part| part.split('%').next())
                        .and_then(|num| num.trim().parse::<f64>().ok())
                        .map(|n| n.round().clamp(0.0, 100.0) as u8)
                })
                .unwrap_or(0);
            rating_distribution.push(pct);
        }

        let lots = Self::parse_user_lots_html(html_str).unwrap_or_default();
        let reviews = Self::parse_user_reviews_html(html_str).unwrap_or_default();

        Ok(FunPayUserProfile {
            user_id: user_id.to_string(),
            username,
            avatar_url,
            cover_url,
            status_text,
            is_online,
            registered_at,
            registered_ago,
            rating_value,
            reviews_count,
            rating_distribution,
            lots,
            reviews,
        })
    }

    /// Parse seller trade orders HTML page.
    pub fn parse_trade_html(html_str: &str) -> Result<Vec<FunPayOrderSummary>> {
        let document = Html::parse_document(html_str);
        let item_sel = Selector::parse("a.tc-item, .tc-item").unwrap();
        let order_sel = Selector::parse(".tc-order, .order-id").unwrap();
        let desc_sel = Selector::parse(".order-desc, .tc-desc, .order-desc > div").unwrap();
        let price_sel = Selector::parse(".tc-price, .order-price").unwrap();
        let user_sel = Selector::parse(".media-user-name, .order-buyer").unwrap();
        let user_box_sel = Selector::parse(".tc-user, .media-user").unwrap();
        let status_sel = Selector::parse(".tc-status, .order-status").unwrap();
        let date_sel = Selector::parse(".tc-date-time, .order-date").unwrap();

        let mut orders = Vec::new();

        for item in document.select(&item_sel) {
            let href = item.value().attr("href").unwrap_or("");
            let mut id = String::new();
            if let Some(pos) = href.find("/orders/") {
                let part = &href[pos + 8..];
                id = part.trim_matches('/').to_string();
            }
            if id.is_empty() {
                if let Some(el) = item.select(&order_sel).next() {
                    id = el.text().collect::<String>().trim().trim_start_matches('#').to_string();
                }
            }
            if id.is_empty() {
                continue;
            }

            let title = item
                .select(&desc_sel)
                .next()
                .map(|el| Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" ")))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Товар FunPay".to_string());

            let buyer = item
                .select(&user_sel)
                .next()
                .map(|el| Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" ")))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Покупатель".to_string());

            let buyer_avatar_url = item
                .select(&user_box_sel)
                .next()
                .and_then(|el| Self::extract_avatar_url(&el))
                .or_else(|| Self::extract_avatar_url(&item));

            let price_text = item
                .select(&price_sel)
                .next()
                .map(|el| el.text().collect::<String>())
                .unwrap_or_default();
            let currency = Self::detect_currency(&price_text);
            let digits: String = price_text.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
            let price_rub = digits.replace(',', ".").parse::<f64>().unwrap_or(0.0);

            let class_attr = item.value().attr("class").unwrap_or("");
            let status_text = item
                .select(&status_sel)
                .next()
                .map(|el| el.text().collect::<String>().trim().to_string())
                .unwrap_or_default();

            let status = if class_attr.contains("warning")
                || status_text.to_lowercase().contains("возврат")
                || status_text.to_lowercase().contains("refund")
            {
                "Возврат".to_string()
            } else if class_attr.contains("info")
                || status_text.to_lowercase().contains("оплачен")
                || status_text.to_lowercase().contains("paid")
            {
                "Оплачен".to_string()
            } else {
                "Закрыт".to_string()
            };

            let date = item
                .select(&date_sel)
                .next()
                .map(|el| Self::normalize_spaces(&el.text().collect::<String>()))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Недавно".to_string());

            let timestamp = parse_funpay_date_to_timestamp(&date);

            orders.push(FunPayOrderSummary {
                id,
                title,
                buyer,
                buyer_avatar_url,
                price_rub,
                currency,
                status,
                date,
                timestamp,
            });
        }

        Ok(orders)
    }

    /// Parse profile from FunPay main page HTML.
    pub fn parse_profile_html(html_str: &str) -> Result<AccountProfile> {
        let document = Html::parse_document(html_str);

        let login_sel = Selector::parse("a.btn-login, a[href*='/account/login']").unwrap();
        let user_name_sel = Selector::parse(".user-link-name, a.user-link").unwrap();

        let username_element = document.select(&user_name_sel).next();
        if username_element.is_none() && document.select(&login_sel).next().is_some() {
            return Err(anyhow!("Неверный golden_key: сессия не авторизована на FunPay"));
        }

        let username = username_element
            .map(|el| Self::normalize_spaces(&el.text().collect::<Vec<_>>().join(" ")))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "FunPay Seller".to_string());

        let mut user_id = "unknown".to_string();
        let user_link_sel = Selector::parse("a.user-link[href*='/users/'], .navbar-right a[href*='/users/'], a[href*='/users/']").unwrap();
        if let Some(link) = document.select(&user_link_sel).next() {
            if let Some(href) = link.value().attr("href") {
                if let Some(id_part) = href.split("/users/").nth(1) {
                    user_id = id_part.split('/').next().unwrap_or("").trim().to_string();
                }
            }
        }

        let balance_sel = Selector::parse(".badge-balance, .menu-item-balance .badge, a[href*='balance'] .badge, span[class*='balance']").unwrap();
        let mut balance_rub = 0.0;
        let mut currency = "₽".to_string();
        if let Some(el) = document.select(&balance_sel).next() {
            let balance_text = el.text().collect::<Vec<_>>().join(" ");
            currency = Self::detect_currency(&balance_text);
            let num_str: String = balance_text
                .chars()
                .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
                .collect();
            let sanitized = num_str.replace(',', ".");
            if let Ok(b) = sanitized.parse::<f64>() {
                balance_rub = b;
            }
        }

        let avatar_sel = Selector::parse(".user-link-photo img, .media-user img, .avatar-photo, img[src*='/avatar/']").unwrap();
        let avatar_url = document
            .select(&avatar_sel)
            .next()
            .and_then(|el| {
                el.value()
                    .attr("src")
                    .map(Self::normalize_url)
                    .or_else(|| {
                        el.value()
                            .attr("style")
                            .and_then(Self::extract_url_from_style)
                            .map(|u| Self::normalize_url(&u))
                    })
            })
            .filter(|s| !s.is_empty());

        let unread_sel = Selector::parse(".badge-chat, .badge-warning").unwrap();
        let unread_chats = document
            .select(&unread_sel)
            .next()
            .and_then(|el| el.text().collect::<String>().trim().parse::<u32>().ok())
            .unwrap_or(0);

        Ok(AccountProfile {
            id: user_id,
            username,
            avatar_url,
            balance_rub,
            currency,
            active_orders_count: 0,
            unread_chats_count: unread_chats,
            is_online: true,
        })
    }

    /// Parse list of chats from FunPay HTML (supports document or fragment).
    pub fn parse_chats_html(html_str: &str) -> Result<Vec<FunPayChatSummary>> {
        let document = Html::parse_document(html_str);
        let chat_item_sel = Selector::parse("a.contact-item, .contact-item, .chat-item, a[href*='/chat/?node=']").unwrap();
        let name_sel = Selector::parse(".media-user-name, .contact-item-title, .chat-item-title").unwrap();
        let text_sel = Selector::parse(".contact-item-message, .chat-item-text, .chat-msg-text").unwrap();
        let time_sel = Selector::parse(".contact-item-time, .chat-item-time").unwrap();

        let mut chats = Vec::new();

        for item in document.select(&chat_item_sel) {
            let id = item
                .value()
                .attr("data-id")
                .or_else(|| {
                    item.value()
                        .attr("href")
                        .and_then(|h| h.split("node=").nth(1))
                        .map(|s| s.split(['&', '#']).next().unwrap_or(s))
                })
                .unwrap_or("")
                .trim()
                .to_string();

            if id.is_empty() || id == "0" {
                continue;
            }

            let peer_username = item
                .select(&name_sel)
                .next()
                .map(|el| el.text().collect::<Vec<_>>().join(" ").trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Покупатель".to_string());

            let last_message = item
                .select(&text_sel)
                .next()
                .map(|el| el.text().collect::<Vec<_>>().join(" ").trim().to_string())
                .unwrap_or_default();

            let timestamp_str = item
                .select(&time_sel)
                .next()
                .map(|el| el.text().collect::<String>().trim().to_string())
                .unwrap_or_else(|| "Сегодня".to_string());

            let unread = item.value().classes().any(|c| c == "unread")
                || item.select(&Selector::parse(".badge-chat, .badge-warning").unwrap()).next().is_some();

            let peer_avatar_url = Self::extract_avatar_url(&item);

            chats.push(FunPayChatSummary {
                id,
                peer_username,
                last_message,
                unread,
                timestamp_str,
                peer_avatar_url,
            });
        }

        Ok(chats)
    }

    fn extract_avatar_url(element: &scraper::ElementRef) -> Option<String> {
        // 1. Try img tag inside avatar container
        let img_sel = Selector::parse(".avatar-photo img, .media-user img, img").unwrap();
        if let Some(img) = element.select(&img_sel).next() {
            if let Some(src) = img.value().attr("src") {
                let normalized = Self::normalize_url(src);
                if !normalized.is_empty() {
                    return Some(normalized);
                }
            }
        }

        // 2. Try style background-image (FunPay standard for .avatar-photo)
        let style_sel = Selector::parse(".avatar-photo, .media-user, [style*='url']").unwrap();
        for el in std::iter::once(*element).chain(element.select(&style_sel)) {
            if let Some(style) = el.value().attr("style") {
                if let Some(raw) = Self::extract_url_from_style(style) {
                    let normalized = Self::normalize_url(&raw);
                    if !normalized.is_empty() {
                        return Some(normalized);
                    }
                }
            }
        }

        None
    }

    fn extract_url_from_style(style: &str) -> Option<String> {
        let lower = style.to_lowercase();
        let start_idx = lower.find("url(")? + 4;
        let remainder = &style[start_idx..];
        let end_idx = remainder.find(')')?;
        let raw = remainder[..end_idx].trim().trim_matches('\'').trim_matches('"');
        Some(raw.to_string())
    }

    pub fn extract_csrf_token(html: &str) -> Option<String> {
        let document = Html::parse_document(html);
        let body_sel = Selector::parse("body, html, [data-app-data]").unwrap();
        for el in document.select(&body_sel) {
            if let Some(app_data_str) = el.value().attr("data-app-data") {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(app_data_str) {
                    if let Some(token) = v.get("csrf-token").and_then(|t| t.as_str()) {
                        if !token.is_empty() {
                            return Some(token.to_string());
                        }
                    }
                }
            }
        }

        let meta_sel = Selector::parse("meta[name='csrf-token'], meta[name='csrf']").unwrap();
        if let Some(meta) = document.select(&meta_sel).next() {
            if let Some(content) = meta.value().attr("content") {
                if !content.is_empty() {
                    return Some(content.to_string());
                }
            }
        }

        let patterns = ["\"csrf-token\":\"", "&quot;csrf-token&quot;:&quot;"];
        for pat in patterns {
            if let Some(pos) = html.find(pat) {
                let start = pos + pat.len();
                let end_char = if pat.contains("&quot;") { "&quot;" } else { "\"" };
                if let Some(end_pos) = html[start..std::cmp::min(start + 128, html.len())].find(end_char) {
                    let token = &html[start..start + end_pos];
                    if !token.is_empty() {
                        return Some(token.to_string());
                    }
                }
            }
        }

        None
    }

    pub fn extract_last_message_id(html: &str) -> i64 {
        let document = Html::parse_document(html);
        let msg_sel = Selector::parse(".chat-msg-item, .chat-message").unwrap();
        let mut last_id: i64 = 0;

        for el in document.select(&msg_sel) {
            let id_str = el
                .value()
                .attr("data-id")
                .or_else(|| {
                    el.value()
                        .attr("id")
                        .map(|id| id.trim_start_matches("message-"))
                });

            if let Some(s) = id_str {
                if let Ok(n) = s.parse::<i64>() {
                    if n > last_id {
                        last_id = n;
                    }
                }
            }
        }

        last_id
    }

    pub fn extract_message_text(element: &scraper::ElementRef) -> String {
        let html = element.inner_html();
        let with_newlines = html
            .replace("<br>", "\n")
            .replace("<br/>", "\n")
            .replace("<br />", "\n")
            .replace("</p>", "\n")
            .replace("</div>", "\n");
        let fragment = Html::parse_fragment(&with_newlines);
        fragment
            .root_element()
            .text()
            .collect::<Vec<_>>()
            .join("")
            .trim()
            .to_string()
    }

    /// Strips trailing dates or timestamps from sender name strings like "SanoSenpai 11.10.26" or "SanoSenpai 28 октября, 16:24:52".
    pub fn clean_sender_username(raw: &str) -> String {
        let trimmed = raw.trim();
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.is_empty() {
            return String::new();
        }
        let mut end = parts.len();
        while end > 1 {
            let p = parts[end - 1].trim_matches(|c: char| c == ',' || c == '.' || c == ';');
            let is_date_or_time = (p.chars().any(|c| c == '.' || c == ':' || c == '/' || c == '-')
                && p.chars().any(|c| c.is_ascii_digit()))
                || p.chars().all(|c| c.is_ascii_digit())
                || matches!(
                    p.to_lowercase().as_str(),
                    "января" | "февраля" | "марта" | "апреля" | "мая" | "июня" | "июля" | "августа"
                        | "сентября" | "октября" | "ноября" | "декабря" | "г." | "года" | "в"
                );
            if is_date_or_time {
                end -= 1;
            } else {
                break;
            }
        }
        parts[..end].join(" ")
    }

    /// Accurately detects authentic FunPay system notification messages according to official templates.
    /// Handles markdown links like [заказа #...](...), non-breaking spaces, and multi-language variants.
    pub fn is_system_text(text: &str) -> bool {
        // Strip markdown brackets and links, normalize nbsp and consecutive spaces
        let stripped = text
            .replace('\u{a0}', " ")
            .replace('[', "")
            .replace(']', "");
        let clean: String = stripped
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let has_order_num = clean.contains('#');

        // 1. Order paid
        if has_order_num
            && (clean.contains("оплатил заказ #")
                || clean.contains("оплатил замовлення #")
                || clean.contains("has paid for order #")
                || clean.contains("сплатив замовлення #"))
        {
            return true;
        }

        // 2. Order confirmed / funds transferred to seller
        if has_order_num
            && (clean.contains("подтвердил успешное выполнение заказа #")
                || clean.contains("подтвердил успешное выполнение")
                || clean.contains("отправил деньги продавцу")
                || clean.contains("confirmed that order #")
                || clean.contains("підтвердив успішне виконання"))
        {
            return true;
        }

        // 3. Review events: created, modified, deleted, answered
        if has_order_num
            && (clean.contains("написал отзыв к заказу #")
                || clean.contains("изменил отзыв к заказу #")
                || clean.contains("удалил отзыв к заказу #")
                || clean.contains("ответил на отзыв к заказу #")
                || clean.contains("has given feedback")
                || clean.contains("написав відгук до замовлення #")
                || clean.contains("змінив відгук до замовлення #")
                || clean.contains("видалив відгук до замовлення #")
                || (clean.contains("отзыв") && clean.contains("заказ")))
        {
            return true;
        }

        // 4. Refund events
        if has_order_num
            && (clean.contains("вернул деньги покупателю")
                || clean.contains("has refunded")
                || clean.contains("повернув гроші")
                || clean.contains("возврат средств по заказу #"))
        {
            return true;
        }

        // 5. Official warnings & security notices
        if clean.contains("уважаемые продавцы, не доверяйте")
            || clean.contains("перед выполнением заказа всегда проверяйте наличие оплаты")
        {
            return true;
        }

        // 6. Discord channel invites / precautions
        if clean.contains("funpay.com/discord/channel") || clean.contains("вы можете перейти в discord") {
            return true;
        }

        // 7. Order disputes
        if has_order_num
            && (clean.contains("открыл спор по заказу #")
                || clean.contains("спор по заказу #")
                || clean.contains("арбитраж"))
        {
            return true;
        }

        false
    }

    pub fn normalize_url(raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.starts_with("//") {
            format!("https:{}", trimmed)
        } else if trimmed.starts_with('/') {
            format!("https://funpay.com{}", trimmed)
        } else {
            trimmed.to_string()
        }
    }

    /// Parse full chat page HTML including messages, peer status and online presence.
    pub fn parse_chat_page(html_str: &str, chat_id: &str) -> Result<ChatDetails> {
        Self::parse_chat_page_with_identity(html_str, chat_id, 0, "")
    }

    pub fn extract_peer_status_from_html(html_str: &str) -> (String, bool) {
        let document = Html::parse_document(html_str);
        let status_sel = Selector::parse(".chat-header .media-user-status, .media-user-status").unwrap();
        let online_container_sel = Selector::parse(".chat-header .media-user.online, .chat-header.online, .media-user-status.online").unwrap();

        let has_online_class = document.select(&online_container_sel).next().is_some();

        if let Some(el) = document.select(&status_sel).next() {
            let raw_text = el.text().collect::<Vec<_>>().join(" ").trim().to_string();
            let lower = raw_text.to_lowercase();
            let online = has_online_class
                || lower.contains("онлайн")
                || lower.contains("online")
                || lower == "в сети"
                || el.value().classes().any(|c| c == "online");
            let label = if online {
                "В сети".to_string()
            } else if !raw_text.is_empty() {
                raw_text
            } else {
                "Не в сети".to_string()
            };
            (label, online)
        } else if has_online_class {
            ("В сети".to_string(), true)
        } else {
            ("Не в сети".to_string(), false)
        }
    }

    pub fn parse_chat_page_with_identity(
        html_str: &str,
        chat_id: &str,
        hint_user_id: u64,
        hint_username: &str,
    ) -> Result<ChatDetails> {
        let (page_uid, _, page_uname) = Self::extract_page_identity(html_str);
        let self_user_id = if page_uid > 0 { page_uid } else { hint_user_id };
        let self_username = if !page_uname.is_empty() {
            page_uname
        } else {
            hint_username.trim().to_string()
        };

        let (peer_status, is_online) = Self::extract_peer_status_from_html(html_str);
        let document = Html::parse_document(html_str);

        // 2. Select messages strictly from top-level .chat-msg-item to prevent matching child .chat-message / .chat-msg containers
        let primary_msg_sel = Selector::parse(".chat-msg-item").unwrap();
        let mut elements: Vec<_> = document.select(&primary_msg_sel).collect();
        if elements.is_empty() {
            let fallback_sel = Selector::parse(".chat-message").unwrap();
            elements = document.select(&fallback_sel).collect();
        }

        let author_link_sel = Selector::parse(".media-user-name .chat-msg-author-link, .chat-msg-head .chat-msg-author-link, .chat-msg-author-link, a.chat-msg-author-link").unwrap();
        let author_head_sel = Selector::parse(".media-user-name, .chat-msg-author").unwrap();
        let author_label_sel = Selector::parse(".chat-msg-author-label, .media-user-name .label, .label-primary, .label").unwrap();
        let avatar_photo_sel = Selector::parse(".media-left .avatar-photo, .avatar-photo").unwrap();
        let text_sel = Selector::parse(".chat-msg-text, .chat-message-text").unwrap();
        let time_sel = Selector::parse(".chat-msg-date, .chat-msg-time, .text-muted").unwrap();
        let img_link_sel = Selector::parse(".chat-img-link, a[href*='/storage/'], a[href*='funpay.com/upload/']").unwrap();
        let img_tag_sel = Selector::parse("img").unwrap();
        let explicit_out_child_sel = Selector::parse(".chat-msg-my, .chat-msg-outgoing, .chat-msg-with-head-my").unwrap();

        let mut seen_ids = std::collections::HashSet::new();
        let mut seen_sigs = std::collections::HashSet::new();
        let mut messages = Vec::new();

        let mut current_sender = "Покупатель".to_string();
        let mut current_is_outgoing = false;
        let mut current_avatar: Option<String> = None;
        let mut current_timestamp = String::new();

        for (idx, msg) in elements.into_iter().enumerate() {
            let id = msg
                .value()
                .attr("id")
                .map(|id_str| id_str.trim_start_matches("message-").to_string())
                .or_else(|| msg.value().attr("data-id").map(|s| s.to_string()))
                .unwrap_or_else(|| format!("{}_{}", chat_id, idx));

            if !seen_ids.insert(id.clone()) {
                continue;
            }

            // 1. Avatar extraction (from img tag or background-image)
            let mut avatar_url = None;
            if let Some(av_el) = msg.select(&avatar_photo_sel).next() {
                if let Some(img) = av_el.select(&img_tag_sel).next() {
                    avatar_url = img.value().attr("src").map(|s| Self::normalize_url(s));
                } else {
                    let style = av_el.value().attr("style").unwrap_or("");
                    if let Some(pos) = style.find("url(") {
                        let rest = &style[pos + 4..];
                        if let Some(end_pos) = rest.find(')') {
                            let raw_url = rest[..end_pos].trim_matches(|c| c == '\'' || c == '"' || c == ' ');
                            if !raw_url.is_empty() {
                                avatar_url = Some(Self::normalize_url(raw_url));
                            }
                        }
                    }
                }
            }

            // 2. Author badge extraction (.chat-msg-author-label e.g. "оповещение", "поддержка")
            let badge = msg
                .select(&author_label_sel)
                .next()
                .map(|el| el.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty());

            // 3. Sender name & user ID extraction (scoped strictly to header elements, NOT message body)
            let mut is_system_author = badge.is_some();
            let mut detected_sender = String::new();
            let mut detected_author_id: u64 = 0;

            if let Some(link) = msg.select(&author_link_sel).next() {
                if let Some(href) = link.value().attr("href") {
                    detected_author_id = Self::extract_user_id_from_href(href);
                }
                let name = Self::clean_sender_username(&link.text().collect::<String>());
                if !name.is_empty() {
                    detected_sender = name;
                }
            } else if let Some(head) = msg.select(&author_head_sel).next() {
                let raw_head = head.text().collect::<String>();
                let trimmed = raw_head.trim();
                if trimmed.starts_with("FunPay") || trimmed.eq_ignore_ascii_case("funpay") {
                    is_system_author = true;
                    detected_sender = "FunPay".to_string();
                } else {
                    let name = Self::clean_sender_username(trimmed);
                    if !name.is_empty() {
                        detected_sender = name;
                    }
                }
            }

            let has_header = !detected_sender.is_empty() || detected_author_id > 0;
            if has_header {
                if avatar_url.is_some() {
                    current_avatar = avatar_url.clone();
                } else {
                    current_avatar = None;
                }
            } else if avatar_url.is_none() && current_avatar.is_some() {
                avatar_url = current_avatar.clone();
            }

            let sender = if !detected_sender.is_empty() {
                current_sender = detected_sender.clone();
                detected_sender
            } else {
                current_sender.clone()
            };

            // 4. Outgoing flag check (root classes + explicit outgoing child classes only)
            let classes = msg.value().classes().collect::<Vec<_>>();
            let has_child_my = msg.select(&explicit_out_child_sel).next().is_some();
            let is_outgoing_class = classes.contains(&"chat-msg-my")
                || classes.contains(&"chat-msg-outgoing")
                || classes.contains(&"me")
                || classes.contains(&"my")
                || classes.contains(&"chat-msg-with-head-my")
                || has_child_my;

            // 5. Message text
            let text = msg
                .select(&text_sel)
                .next()
                .map(|el| Self::extract_message_text(&el))
                .unwrap_or_default();

            // 6. Accurate system notification detection
            let is_system = classes.contains(&"chat-msg-system")
                || classes.contains(&"system")
                || is_system_author
                || sender.eq_ignore_ascii_case("funpay")
                || Self::is_system_text(&text);

            let (final_sender, final_badge, final_is_outgoing) = if is_system {
                let b = badge.or_else(|| Some("оповещение".to_string()));
                current_is_outgoing = false;
                ("FunPay".to_string(), b, false)
            } else if has_header {
                let is_out = if is_outgoing_class {
                    true
                } else if self_user_id > 0 && detected_author_id > 0 {
                    detected_author_id == self_user_id
                } else {
                    (!self_username.is_empty() && sender.eq_ignore_ascii_case(&self_username))
                        || sender.eq_ignore_ascii_case("вы")
                        || sender.eq_ignore_ascii_case("me")
                        || sender.eq_ignore_ascii_case("я")
                };
                current_is_outgoing = is_out;
                (sender, None, is_out)
            } else {
                let is_out = is_outgoing_class || current_is_outgoing;
                (sender, None, is_out)
            };

            let is_autoreply = classes.contains(&"chat-msg-auto")
                || final_sender.to_lowercase().contains("автоответ")
                || text.to_lowercase().starts_with("[автоответ]")
                || text.to_lowercase().starts_with("автоответ:");

            let inner_time = msg
                .select(&time_sel)
                .next()
                .map(|el| el.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty());

            let title_time = msg
                .select(&time_sel)
                .next()
                .and_then(|el| el.value().attr("title").map(|t| t.trim().to_string()))
                .filter(|s| !s.is_empty());

            let detected_time = if let Some(title) = title_time {
                if title.contains(':') || title.contains('.') || title.contains(',') {
                    title
                } else {
                    inner_time.unwrap_or(title)
                }
            } else if let Some(inner) = inner_time {
                inner
            } else {
                String::new()
            };

            let timestamp = if !detected_time.is_empty() {
                current_timestamp = detected_time.clone();
                detected_time
            } else if !current_timestamp.is_empty() {
                current_timestamp.clone()
            } else {
                String::new()
            };

            // Extract message attachment image if present
            let mut image_url = None;
            if let Some(link) = msg.select(&img_link_sel).next() {
                if let Some(href) = link.value().attr("href") {
                    image_url = Some(Self::normalize_url(href));
                } else if let Some(img) = link.select(&img_tag_sel).next() {
                    if let Some(src) = img.value().attr("src") {
                        image_url = Some(Self::normalize_url(src));
                    }
                }
            } else if let Some(img) = msg.select(&img_tag_sel).next() {
                if let Some(src) = img.value().attr("src") {
                    let norm = Self::normalize_url(src);
                    if !norm.contains("/avatar/") {
                        image_url = Some(norm);
                    }
                }
            }

            // Deduplicate by signature ONLY when message lacks a numeric server ID (avoid dropping duplicate texts like "ок"/"ок")
            if id.parse::<u64>().is_err() {
                let sig = format!("{}:{}:{}:{:?}", final_sender, text, timestamp, image_url);
                if !seen_sigs.insert(sig) {
                    continue;
                }
            }

            // Include if message has text OR an image
            if !text.is_empty() || image_url.is_some() {
                messages.push(FunPayMessage {
                    id,
                    chat_id: chat_id.to_string(),
                    sender: final_sender,
                    text,
                    timestamp,
                    is_outgoing: final_is_outgoing,
                    image_url,
                    is_system,
                    is_autoreply,
                    avatar_url,
                    badge: final_badge,
                });
            }
        }

        let min_id = messages.iter().filter_map(|m| m.id.parse::<u64>().ok()).min();
        let has_more_history = min_id.is_some();

        Ok(ChatDetails {
            messages,
            peer_status,
            is_online,
            has_more_history,
            oldest_message_id: min_id,
        })
    }

    /// Parse chat messages from FunPay conversation HTML.
    pub fn parse_chat_messages_html(html_str: &str, chat_id: &str) -> Result<Vec<FunPayMessage>> {
        Self::parse_chat_page(html_str, chat_id).map(|d| d.messages)
    }

    /// Parse JSON payload from https://funpay.com/chat/history endpoint.
    /// Returns (messages, has_more, oldest_id).
    pub fn parse_history_json(json_str: &str, chat_id: &str) -> Result<(Vec<FunPayMessage>, bool, Option<u64>)> {
        Self::parse_history_json_with_identity(json_str, chat_id, 0, "")
    }

    pub fn parse_history_json_with_identity(
        json_str: &str,
        chat_id: &str,
        self_user_id: u64,
        self_username: &str,
    ) -> Result<(Vec<FunPayMessage>, bool, Option<u64>)> {
        let val: serde_json::Value = serde_json::from_str(json_str)?;
        let chat = val.get("chat").ok_or_else(|| anyhow!("Отсутствует поле chat в JSON истории"))?;
        let has_more = chat.get("hasHistory").and_then(|h| h.as_bool()).unwrap_or(false);

        let mut messages = Vec::new();
        let mut min_id: Option<u64> = None;

        if let Some(arr) = chat.get("messages").and_then(|m| m.as_array()) {
            let mut last_author_name = String::new();
            let mut last_is_outgoing: Option<bool> = None;
            let mut last_timestamp = String::new();
            for (idx, m) in arr.iter().enumerate() {
                let json_id = m.get("id").and_then(|v| v.as_u64());
                if let Some(jid) = json_id {
                    min_id = Some(min_id.map_or(jid, |cur| cur.min(jid)));
                }
                let author_id = match m.get("author") {
                    Some(serde_json::Value::Number(n)) => n.as_u64().unwrap_or(0),
                    Some(serde_json::Value::String(s)) => s.parse::<u64>().unwrap_or(0),
                    _ => 0,
                };

                if let Some(html) = m.get("html").and_then(|h| h.as_str()) {
                    let msg_id = json_id
                        .map(|j| j.to_string())
                        .unwrap_or_else(|| format!("{}_{}", chat_id, idx));
                    if let Some(mut parsed) = Self::parse_single_runner_message(msg_id, author_id, html, chat_id) {
                        Self::resolve_message_attribution(
                            &mut parsed,
                            author_id,
                            self_user_id,
                            self_username,
                            &mut last_author_name,
                            &mut last_is_outgoing,
                            &mut last_timestamp,
                        );
                        messages.push(parsed);
                    }
                }
            }
        }

        Ok((messages, has_more, min_id))
    }

    fn mock_chats() -> Vec<FunPayChatSummary> {
        vec![
            FunPayChatSummary {
                id: "chat_451".to_string(),
                peer_username: "ForestGump_77".to_string(),
                last_message: "Здравствуйте! Ключ подошел, подтвердил заказ, спасибо!".to_string(),
                unread: true,
                timestamp_str: "14:32".to_string(),
                peer_avatar_url: Some("https://api.dicebear.com/7.x/bottts/svg?seed=ForestGump".to_string()),
            },
            FunPayChatSummary {
                id: "chat_452".to_string(),
                peer_username: "NightHunter".to_string(),
                last_message: "Привет, есть в наличии активация для Steam?".to_string(),
                unread: true,
                timestamp_str: "12:15".to_string(),
                peer_avatar_url: Some("https://api.dicebear.com/7.x/bottts/svg?seed=NightHunter".to_string()),
            },
            FunPayChatSummary {
                id: "chat_453".to_string(),
                peer_username: "Alex_Prime".to_string(),
                last_message: "Скинул скриншот оплаты".to_string(),
                unread: false,
                timestamp_str: "Вчера".to_string(),
                peer_avatar_url: Some("https://api.dicebear.com/7.x/bottts/svg?seed=AlexPrime".to_string()),
            },
            FunPayChatSummary {
                id: "chat_454".to_string(),
                peer_username: "CyberValkyrie".to_string(),
                last_message: "Спасибо, всё супер!".to_string(),
                unread: false,
                timestamp_str: "09.11".to_string(),
                peer_avatar_url: Some("https://api.dicebear.com/7.x/bottts/svg?seed=CyberValkyrie".to_string()),
            },
        ]
    }

    fn mock_messages(chat_id: &str) -> Vec<FunPayMessage> {
        match chat_id {
            "chat_451" => vec![
                FunPayMessage {
                    id: "msg_sys_0".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "FunPay".to_string(),
                    text: "Покупатель оплатил заказ #8491. Средства зарезервированы на балансе гаранта.".to_string(),
                    timestamp: "14:27".to_string(),
                    is_outgoing: false,
                    image_url: None,
                    is_system: true,
                    is_autoreply: false,
                    avatar_url: None,
                    badge: Some("оповещение".to_string()),
                },
                FunPayMessage {
                    id: "msg_1".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "ForestGump_77".to_string(),
                    text: "Здравствуйте, оплатил заказ #8491!\nЖду выдачи товара".to_string(),
                    timestamp: "14:28".to_string(),
                    is_outgoing: false,
                    image_url: None,
                    is_system: false,
                    is_autoreply: false,
                    avatar_url: Some("https://api.dicebear.com/7.x/bottts/svg?seed=ForestGump_77".to_string()),
                    badge: None,
                },
                FunPayMessage {
                    id: "msg_auto_1".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "Вы автоответ".to_string(),
                    text: "Спасибо за заказ! Товар будет выдан автоматически через несколько секунд.\nИнструкция: https://example.com/guide".to_string(),
                    timestamp: "14:28".to_string(),
                    is_outgoing: true,
                    image_url: None,
                    is_system: false,
                    is_autoreply: true,
                    avatar_url: None,
                    badge: None,
                },
                FunPayMessage {
                    id: "msg_2".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "Вы".to_string(),
                    text: "Приветствую!\nВаш ключ: 4X9K-88NM-LL21-NOCTILUN\nАктивируйте в Steam: https://store.steampowered.com/account/registerkey".to_string(),
                    timestamp: "14:29".to_string(),
                    is_outgoing: true,
                    image_url: None,
                    is_system: false,
                    is_autoreply: false,
                    avatar_url: None,
                    badge: None,
                },
                FunPayMessage {
                    id: "msg_3".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "ForestGump_77".to_string(),
                    text: "Здравствуйте! Ключ подошел, подтвердил заказ, спасибо!".to_string(),
                    timestamp: "14:32".to_string(),
                    is_outgoing: false,
                    image_url: None,
                    is_system: false,
                    is_autoreply: false,
                    avatar_url: Some("https://api.dicebear.com/7.x/bottts/svg?seed=ForestGump_77".to_string()),
                    badge: None,
                },
                FunPayMessage {
                    id: "msg_sys_1".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "FunPay".to_string(),
                    text: "Заказ #8491 закрыт. Деньги переведены на ваш баланс.".to_string(),
                    timestamp: "14:33".to_string(),
                    is_outgoing: false,
                    image_url: None,
                    is_system: true,
                    is_autoreply: false,
                    avatar_url: None,
                    badge: Some("оповещение".to_string()),
                },
            ],
            "chat_452" => vec![
                FunPayMessage {
                    id: "msg_20".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "NightHunter".to_string(),
                    text: "Привет, есть в наличии активация для Steam?".to_string(),
                    timestamp: "12:15".to_string(),
                    is_outgoing: false,
                    image_url: None,
                    is_system: false,
                    is_autoreply: false,
                    avatar_url: Some("https://api.dicebear.com/7.x/bottts/svg?seed=NightHunter".to_string()),
                    badge: None,
                },
                FunPayMessage {
                    id: "msg_21".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "Вы".to_string(),
                    text: "Да, моментальная доставка после оплаты!".to_string(),
                    timestamp: "12:16".to_string(),
                    is_outgoing: true,
                    image_url: None,
                    is_system: false,
                    is_autoreply: false,
                    avatar_url: None,
                    badge: None,
                },
            ],
            "chat_453" => vec![
                FunPayMessage {
                    id: "msg_30".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "Alex_Prime".to_string(),
                    text: "Скинул чек оплаты заказа".to_string(),
                    timestamp: "11:02".to_string(),
                    is_outgoing: false,
                    image_url: Some("https://picsum.photos/seed/funpayreceipt/600/400".to_string()),
                    is_system: false,
                    is_autoreply: false,
                    avatar_url: Some("https://api.dicebear.com/7.x/bottts/svg?seed=Alex_Prime".to_string()),
                    badge: None,
                },
            ],
            _ => vec![
                FunPayMessage {
                    id: "msg_100".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "Покупатель".to_string(),
                    text: "Здравствуйте!".to_string(),
                    timestamp: "10:00".to_string(),
                    is_outgoing: false,
                    image_url: None,
                    is_system: false,
                    is_autoreply: false,
                    avatar_url: None,
                    badge: None,
                },
                FunPayMessage {
                    id: "msg_101".to_string(),
                    chat_id: chat_id.to_string(),
                    sender: "Вы".to_string(),
                    text: "Здравствуйте! Чем могу помочь?".to_string(),
                    timestamp: "10:01".to_string(),
                    is_outgoing: true,
                    image_url: None,
                    is_system: false,
                    is_autoreply: false,
                    avatar_url: None,
                    badge: None,
                },
            ],
        }
    }

    fn mock_orders() -> Vec<FunPayOrderSummary> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        vec![
            FunPayOrderSummary {
                id: "FO-9921".to_string(),
                title: "Ключ активации Steam (Cyberpunk 2077)".to_string(),
                buyer: "Alex_Gamer".to_string(),
                buyer_avatar_url: None,
                price_rub: 1850.0,
                currency: "₽".to_string(),
                status: "Закрыт".to_string(),
                date: "Сегодня 14:10".to_string(),
                timestamp: now - 1000 * 60 * 15,
            },
            FunPayOrderSummary {
                id: "FO-9920".to_string(),
                title: "Telegram Stars x500".to_string(),
                buyer: "Dmitry_K".to_string(),
                buyer_avatar_url: None,
                price_rub: 650.0,
                currency: "₽".to_string(),
                status: "Закрыт".to_string(),
                date: "Сегодня 13:40".to_string(),
                timestamp: now - 1000 * 60 * 55,
            },
            FunPayOrderSummary {
                id: "FO-9919".to_string(),
                title: "Discord Nitro 1 месяц".to_string(),
                buyer: "Elena_99".to_string(),
                buyer_avatar_url: None,
                price_rub: 320.0,
                currency: "₽".to_string(),
                status: "Оплачен".to_string(),
                date: "Вчера 19:20".to_string(),
                timestamp: now - 86400000,
            },
            FunPayOrderSummary {
                id: "FO-9918".to_string(),
                title: "CS2 Prime Status Upgrade".to_string(),
                buyer: "MaxPayne".to_string(),
                buyer_avatar_url: None,
                price_rub: 1490.0,
                currency: "₽".to_string(),
                status: "Закрыт".to_string(),
                date: "Вчера 16:05".to_string(),
                timestamp: now - 86400000 * 2,
            },
            FunPayOrderSummary {
                id: "FO-9917".to_string(),
                title: "Brawl Stars 170 кристаллов".to_string(),
                buyer: "Semen_Pro".to_string(),
                buyer_avatar_url: None,
                price_rub: 890.0,
                currency: "₽".to_string(),
                status: "Закрыт".to_string(),
                date: "09.11 21:15".to_string(),
                timestamp: now - 86400000 * 3,
            },
        ]
    }
}

/// Parse FunPay date string into Unix millisecond timestamp.
pub fn parse_funpay_date_to_timestamp(raw: &str) -> i64 {
    let s = raw.trim().to_lowercase();
    if s.is_empty() {
        return 0;
    }

    let now = Local::now();
    let today = now.date_naive();

    let mut hour = 12u32;
    let mut minute = 0u32;
    let mut second = 0u32;
    for part in s.split([' ', ',', 'в']) {
        let trimmed = part.trim();
        if let Some((h_str, m_str)) = trimmed.split_once(':') {
            if let (Ok(h), Ok(m)) = (h_str.parse::<u32>(), m_str.split(':').next().unwrap_or("0").parse::<u32>()) {
                hour = h.min(23);
                minute = m.min(59);
                if let Some(sec_str) = m_str.split(':').nth(1) {
                    second = sec_str.parse::<u32>().unwrap_or(0).min(59);
                }
                break;
            }
        }
    }

    let time = NaiveTime::from_hms_opt(hour, minute, second).unwrap_or_default();

    if s.contains("сегодня") || s.contains("today") {
        let dt = today.and_time(time);
        return Local
            .from_local_datetime(&dt)
            .single()
            .map(|d| d.timestamp_millis())
            .unwrap_or_else(|| dt.and_utc().timestamp_millis());
    }

    if s.contains("вчера") || s.contains("yesterday") {
        let yesterday = today - chrono::Duration::days(1);
        let dt = yesterday.and_time(time);
        return Local
            .from_local_datetime(&dt)
            .single()
            .map(|d| d.timestamp_millis())
            .unwrap_or_else(|| dt.and_utc().timestamp_millis());
    }

    if s.contains("назад") {
        let num = s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<i64>().unwrap_or(1);
        if s.contains("минут") {
            return now.timestamp_millis() - num * 60 * 1000;
        } else if s.contains("час") {
            return now.timestamp_millis() - num * 3600 * 1000;
        } else if s.contains("дн") || s.contains("ден") {
            return now.timestamp_millis() - num * 86_400 * 1000;
        } else if s.contains("месяц") {
            return now.timestamp_millis() - num * 30 * 86_400 * 1000;
        } else if s.contains("год") || s.contains("лет") {
            return now.timestamp_millis() - num * 365 * 86_400 * 1000;
        }
    }

    for part in s.split_whitespace() {
        let clean = part.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
        let parts: Vec<&str> = clean.split('.').collect();
        if parts.len() == 3 {
            if let (Ok(d), Ok(m), Ok(mut y)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>(), parts[2].parse::<i32>()) {
                if y < 100 {
                    y += 2000;
                }
                if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                    let dt = date.and_time(time);
                    return dt.and_utc().timestamp_millis();
                }
            }
        }
    }

    const MONTHS: [&str; 12] = [
        "январ", "феврал", "март", "апрел", "ма", "июн",
        "июл", "август", "сентябр", "октябр", "ноябр", "декабр"
    ];

    let mut month_idx = None;
    for (i, m) in MONTHS.iter().enumerate() {
        if s.contains(m) {
            month_idx = Some(i as u32 + 1);
            break;
        }
    }

    if let Some(m) = month_idx {
        let mut day = 1u32;
        let mut year = today.year();
        let words: Vec<&str> = s.split([' ', '\t', '\n', '\r', ',']).filter(|w| !w.is_empty()).collect();
        for (i, w) in words.iter().enumerate() {
            if let Ok(val) = w.parse::<u32>() {
                if (2000..=2099).contains(&val) {
                    year = val as i32;
                } else if val <= 31 && i + 1 < words.len() && MONTHS.iter().any(|m_name| words[i + 1].contains(m_name)) {
                    day = val;
                }
            }
        }

        if !words.iter().any(|w| w.parse::<u32>().map(|y| y >= 2000).unwrap_or(false)) && m > today.month() {
            year -= 1;
        }

        if let Some(date) = NaiveDate::from_ymd_opt(year, m, day) {
            let dt = date.and_time(time);
            return dt.and_utc().timestamp_millis();
        }
    }

    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_auth() {
        let client = FunPayClient::new();
        let profile = client.authenticate("mock_test").await.unwrap();
        assert_eq!(profile.username, "Seller_test");
        assert_eq!(profile.id, "demo_test");
        assert_eq!(profile.balance_rub, 14850.0);
    }

    #[tokio::test]
    async fn test_mock_chats_and_messages() {
        let client = FunPayClient::new();
        let chats = client.get_chats("mock_user").await.unwrap();
        assert_eq!(chats.len(), 4);
        assert_eq!(chats[0].peer_username, "ForestGump_77");
        assert!(chats[0].unread);

        let messages = client.get_chat_history("mock_user", "chat_451").await.unwrap();
        assert_eq!(messages.len(), 6);
        assert!(messages[0].is_system);
        assert!(!messages[1].is_outgoing);
        assert!(messages[2].is_autoreply);
        assert!(messages[3].is_outgoing);

        let sent = client
            .send_message("mock_user", "chat_451", "Спасибо за покупку!")
            .await
            .unwrap();
        assert_eq!(sent.text, "Спасибо за покупку!");
        assert!(sent.is_outgoing);
    }

    #[test]
    fn test_parse_chats_html() {
        let sample_html = r#"
            <div class="chat-item unread" data-id="5542">
                <div class="avatar-photo" style="background-image: url(//s.funpay.com/avatar/user/5542.jpg)"></div>
                <span class="media-user-name">Gamer_Pro</span>
                <span class="chat-item-text">Товар получен, всё супер</span>
                <span class="chat-item-time">15:10</span>
            </div>
            <a class="contact-item" href="/chat/?node=5543" data-id="5543">
                <span class="contact-item-title">Trader_X</span>
                <span class="contact-item-message">Жду подтверждения</span>
                <span class="contact-item-time">13:00</span>
            </a>
        "#;

        let chats = FunPayClient::parse_chats_html(sample_html).unwrap();
        assert_eq!(chats.len(), 2);
        assert_eq!(chats[0].id, "5542");
        assert_eq!(chats[0].peer_username, "Gamer_Pro");
        assert_eq!(chats[0].peer_avatar_url, Some("https://s.funpay.com/avatar/user/5542.jpg".to_string()));
        assert!(chats[0].unread);
        assert_eq!(chats[1].id, "5543");
        assert!(!chats[1].unread);
    }

    #[test]
    fn test_parse_chat_messages_html_with_images() {
        let sample_html = r#"
            <div class="chat-msg-item" id="message-101">
                <a class="chat-msg-author-link">Buyer</a>
                <div class="chat-msg-text">Здравствуйте, как активировать?</div>
                <div class="chat-msg-date" title="Сегодня 16:00">16:00</div>
            </div>
            <div class="chat-msg-item chat-msg-my" id="message-102">
                <a class="chat-msg-author-link">Вы</a>
                <div class="chat-msg-text">Вот скриншот инструкции:</div>
                <a class="chat-img-link" href="//s.funpay.com/storage/guide.png">
                    <img src="//s.funpay.com/storage/guide_thumb.png">
                </a>
                <div class="chat-msg-date" title="Сегодня 16:01">16:01</div>
            </div>
        "#;

        let messages = FunPayClient::parse_chat_messages_html(sample_html, "99").unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].sender, "Buyer");
        assert!(!messages[0].is_outgoing);
        assert_eq!(messages[0].image_url, None);

        assert_eq!(messages[1].text, "Вот скриншот инструкции:");
        assert!(messages[1].is_outgoing);
        assert_eq!(messages[1].image_url, Some("https://s.funpay.com/storage/guide.png".to_string()));
    }

    #[test]
    fn test_parse_trade_html() {
        let sample_html = r#"
            <a class="tc-item" href="/orders/FO123456/">
                <div class="tc-order">#FO123456</div>
                <div class="order-desc"><div>Steam Wallet 1000 RUB</div></div>
                <div class="tc-user">
                    <div class="media media-user">
                        <div class="media-left">
                            <div class="avatar-photo" style="background-image: url(/s/avatar/ab/cd/test_buyer.jpg);"></div>
                        </div>
                        <div class="media-body">
                            <div class="media-user-name">HappyBuyer</div>
                        </div>
                    </div>
                </div>
                <div class="tc-price">1 050 ₽</div>
                <div class="tc-status">Закрыт</div>
                <div class="tc-date-time">Сегодня 12:45</div>
            </a>
        "#;

        let orders = FunPayClient::parse_trade_html(sample_html).unwrap();
        assert_eq!(orders.len(), 1);
        assert_eq!(orders[0].id, "FO123456");
        assert_eq!(orders[0].title, "Steam Wallet 1000 RUB");
        assert_eq!(orders[0].buyer, "HappyBuyer");
        assert_eq!(
            orders[0].buyer_avatar_url.as_deref(),
            Some("https://funpay.com/s/avatar/ab/cd/test_buyer.jpg")
        );
        assert_eq!(orders[0].price_rub, 1050.0);
        assert_eq!(orders[0].status, "Закрыт");
        assert!(orders[0].timestamp > 0);
    }

    #[test]
    fn test_parse_user_reviews_html() {
        let sample_html = r#"
            <div class="review-item" data-order="ORD12345">
                <div class="review-item-head">
                    <div class="media-user-name"><a href="/users/100/">ProBuyer</a></div>
                    <div class="rating"><div class="rating5"></div></div>
                    <div class="review-item-date">15 сентября в 14:20</div>
                </div>
                <div class="review-item-detail">Roblox 1000 Robux</div>
                <div class="review-item-text">Супер продавец, все пришло за 1 минуту!</div>
                <div class="review-item-answer">
                    <div class="review-item-answer-text">Спасибо за покупку, обращайтесь еще!</div>
                </div>
            </div>
        "#;

        let reviews = FunPayClient::parse_user_reviews_html(sample_html).unwrap();
        assert_eq!(reviews.len(), 1);
        assert_eq!(reviews[0].id, "ORD12345");
        assert_eq!(reviews[0].author, "ProBuyer");
        assert_eq!(reviews[0].rating, 5);
        assert_eq!(reviews[0].text, "Супер продавец, все пришло за 1 минуту!");
        assert_eq!(reviews[0].date_str, "15 сентября в 14:20");
        assert_eq!(reviews[0].seller_reply, Some("Спасибо за покупку, обращайтесь еще!".to_string()));
        assert_eq!(reviews[0].product_name, Some("Roblox 1000 Robux".to_string()));
    }

    #[test]
    fn test_parse_user_profile_html_and_peer_id() {
        let profile_html = r#"
            <div class="profile-cover">
                <div class="avatar">
                    <div class="avatar-photo" style="background-image: url(https://sfunpay.com/s/avatar/test.jpg);"></div>
                </div>
                <div class="profile-cover-container">
                    <div class="profile-cover-img" style="background-image: url(https://funpay.com/img/cover.jpg);"></div>
                </div>
            </div>
            <div class="profile">
                <h1 class="mb40 online">
                    <span class="mr4">VireonShop</span>
                    <span class="media-user-status">Онлайн<br></span>
                </h1>
                <div class="profile-header-cols">
                    <div class="param-item">
                        <h5 class="text-bold">Дата регистрации</h5>
                        <div class="text-nowrap">
                            6 июля 2025, 15:30<br>
                            год назад
                        </div>
                    </div>
                    <div class="param-item profile-header-col-rating">
                        <h5 class="text-bold">Рейтинг продавца</h5>
                        <div class="rating-value"><span class="big">4.9</span> <span>из 5</span></div>
                        <div class="rating-full">
                            <div class="rating-full-item5"><div class="rating-progress"><div style="width: 92%;"></div></div></div>
                            <div class="rating-full-item4"><div class="rating-progress"><div style="width: 8%;"></div></div></div>
                            <div class="rating-full-item3"><div class="rating-progress"><div style="width: 0%;"></div></div></div>
                            <div class="rating-full-item2"><div class="rating-progress"><div style="width: 0%;"></div></div></div>
                            <div class="rating-full-item1"><div class="rating-progress"><div style="width: 0%;"></div></div></div>
                        </div>
                        <div class="rating-full-count"><a href="https://funpay.com/users/15508026/#reviews">Всего 50 отзывов</a></div>
                    </div>
                </div>
            </div>
            <div class="offer">
                <div class="offer-list-title"><h3><a href="https://funpay.com/lots/924/">Услуги Discord</a></h3></div>
                <a class="tc-item" href="https://funpay.com/lots/offer?id=73622063">
                    <div class="tc-desc-text">Готовый пак эмодзи</div>
                    <div class="tc-price">1.10 ₽</div>
                    <div class="tc-amount">99</div>
                </a>
            </div>
            <div class="review-item">
                <div class="review-item-user">
                    <div class="review-item-rating"><div class="rating"><div class="rating5"></div></div></div>
                    <div class="review-item-date">В этом месяце</div>
                    <div class="review-item-detail">Steam, 300 ₽</div>
                </div>
                <div class="review-item-text">Быстрая выдача!</div>
            </div>
        "#;

        let profile = FunPayClient::parse_user_profile_html(profile_html, "15508026").unwrap();
        assert_eq!(profile.user_id, "15508026");
        assert_eq!(profile.username, "VireonShop");
        assert_eq!(profile.avatar_url.as_deref(), Some("https://sfunpay.com/s/avatar/test.jpg"));
        assert_eq!(profile.cover_url.as_deref(), Some("https://funpay.com/img/cover.jpg"));
        assert!(profile.is_online);
        assert_eq!(profile.status_text, "В сети");
        assert_eq!(profile.registered_at.as_deref(), Some("6 июля 2025, 15:30"));
        assert_eq!(profile.registered_ago.as_deref(), Some("год назад"));
        assert_eq!(profile.rating_value, Some(4.9));
        assert_eq!(profile.reviews_count, Some(50));
        assert_eq!(profile.rating_distribution, vec![92, 8, 0, 0, 0]);
        assert_eq!(profile.lots.len(), 1);
        assert_eq!(profile.lots[0].id, "73622063");
        assert_eq!(profile.reviews.len(), 1);
        assert_eq!(profile.reviews[0].text, "Быстрая выдача!");

        let chat_html = r#"
            <div class="chat-header">
                <div class="media-user-name"><a href="https://funpay.com/users/9876543/">BuyerName</a></div>
            </div>
        "#;
        assert_eq!(
            FunPayClient::extract_peer_user_id_from_html(chat_html, 15508026),
            Some("9876543".to_string())
        );
    }

    #[test]
    fn test_date_parser_formats() {
        let ts_today = parse_funpay_date_to_timestamp("сегодня, 14:31");
        assert!(ts_today > 0);

        let ts_yesterday = parse_funpay_date_to_timestamp("вчера, 18:40");
        assert!(ts_yesterday > 0);
        assert!(ts_today > ts_yesterday);

        let ts_2022 = parse_funpay_date_to_timestamp("14 августа 2022, 16:30");
        assert!(ts_2022 > 0);
        // August 2022 is ~1660494600000
        assert!(ts_2022 < 1700000000000);

        let ts_dmy = parse_funpay_date_to_timestamp("25.10.2023 12:00");
        assert!(ts_dmy > 0);
    }

    #[test]
    fn test_nested_chat_messages_deduplication() {
        // FunPay DOM has outer .chat-msg-item and inner .chat-message. Both must NOT produce duplicate entries!
        let html = r#"
            <div class="chat-header">
                <span class="media-user-status online">онлайн</span>
            </div>
            <div class="chat-msg-item chat-msg-with-head" id="message-10">
                <div class="chat-message">
                    <div class="media-user-name">
                        <a href="https://funpay.com/users/5/" class="chat-msg-author-link">bob</a>
                        <div class="chat-msg-date" title="28 октября, 16:24:52">16:24:52</div>
                    </div>
                    <div class="chat-msg-body">
                        <div class="chat-msg-text">привет!</div>
                    </div>
                </div>
            </div>
        "#;

        let details = FunPayClient::parse_chat_page(html, "node123").unwrap();
        assert_eq!(details.peer_status, "В сети");
        assert!(details.is_online);
        // Only 1 message parsed, NOT duplicated!
        assert_eq!(details.messages.len(), 1);
        assert_eq!(details.messages[0].id, "10");
        assert_eq!(details.messages[0].text, "привет!");
    }

    #[test]
    fn test_system_message_and_clean_sender() {
        // User examples of system notifications:
        let sys1 = "Покупатель SanoSenpai оплатил заказ #USK2Q7HS. Discord, Серверы. SanoSenpai, не забудьте потом нажать кнопку «Подтвердить выполнение заказа».";
        let sys2 = "Покупатель SanoSenpai подтвердил успешное выполнение заказа #USK2Q7HS и отправил деньги продавцу DemiXzoo.";
        let sys3 = "Покупатель SanoSenpai написал отзыв к заказу #USK2Q7HS.";
        let sys4 = "Продавец DemiXzoo ответил на отзыв к заказу #USK2Q7HS.";
        let sys5 = "Покупатель SanoSenpai удалил отзыв к заказу #RTYA4GP9.";
        let sys6 = "Покупатель SanoSenpai изменил отзыв к заказу #Q51EFPQE.";
        let sys7 = "Уважаемые продавцы, не доверяйте сообщениям в чате! Перед выполнением заказа всегда проверяйте наличие оплаты в разделе «Мои продажи».";
        let sys8 = "Вы можете перейти в Discord (https://funpay.com/discord/channel?id=order-BL46KE7P). • Если продавец заходит на канал, то он обязан дождаться покупателя.";

        assert!(FunPayClient::is_system_text(sys1));
        assert!(FunPayClient::is_system_text(sys2));
        assert!(FunPayClient::is_system_text(sys3));
        assert!(FunPayClient::is_system_text(sys4));
        assert!(FunPayClient::is_system_text(sys5));
        assert!(FunPayClient::is_system_text(sys6));
        assert!(FunPayClient::is_system_text(sys7));
        assert!(FunPayClient::is_system_text(sys8));

        // Normal messages MUST NEVER trigger system message
        assert!(!FunPayClient::is_system_text("Я виртуальный консультант магазина и отвечаю только на вопросы по товарам, заказам и покупкам на FunPay."));
        assert!(!FunPayClient::is_system_text("понял, не нужно"));
        assert!(!FunPayClient::is_system_text("привет"));
        assert!(!FunPayClient::is_system_text("я отправил деньги, чекни пожалуйста"));
        assert!(!FunPayClient::is_system_text("спасибо за заказ, приятной игры!"));

        // Clean sender nickname
        assert_eq!(FunPayClient::clean_sender_username("SanoSenpai 11.10.26"), "SanoSenpai");
        assert_eq!(FunPayClient::clean_sender_username("VireonShop 11.10.26"), "VireonShop");
        assert_eq!(FunPayClient::clean_sender_username("SanoSenpai 28 октября, 16:24:52"), "SanoSenpai");
        assert_eq!(FunPayClient::clean_sender_username("bob 16:24"), "bob");
    }

    #[test]
    fn test_parse_history_json() {
        let json = r#"{
            "chat": {
                "node": { "name": "node456" },
                "hasHistory": true,
                "messages": [
                    {
                        "id": 101,
                        "author": 999,
                        "html": "<div class=\"chat-msg-item\" id=\"message-101\" data-id=\"101\"><div class=\"chat-msg-body\"><div class=\"chat-msg-text\">Старое сообщение из истории</div></div></div>"
                    },
                    {
                        "id": 102,
                        "author": 999,
                        "html": "<div class=\"chat-msg-item\" id=\"message-102\" data-id=\"102\"><div class=\"chat-msg-body\"><div class=\"chat-msg-text\">Следующее сообщение</div></div></div>"
                    }
                ]
            }
        }"#;

        let (msgs, has_more, min_id) = FunPayClient::parse_history_json(json, "node456").unwrap();
        assert!(has_more);
        assert_eq!(min_id, Some(101));
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].id, "101");
        assert_eq!(msgs[0].text, "Старое сообщение из истории");
        assert_eq!(msgs[1].id, "102");
        assert_eq!(msgs[1].text, "Следующее сообщение");
    }

    #[test]
    fn test_message_attribution_with_identity_no_false_outgoing() {
        let html = r#"
            <body data-app-data='{"userId": 777, "csrf-token": "tok"}'>
                <div class="user-link-name">MyShop</div>
                <div class="chat-msg-item chat-msg-with-head" id="message-1">
                    <a href="https://funpay.com/users/777/" class="chat-msg-author-link">MyShop</a>
                    <div class="chat-msg-text">Здравствуйте!</div>
                    <div class="chat-msg-date">12:00</div>
                </div>
                <div class="chat-msg-item chat-msg-with-head" id="message-2">
                    <a href="https://funpay.com/users/888/" class="chat-msg-author-link">MyShop_fan</a>
                    <div class="chat-msg-text">Привет!</div>
                    <div class="chat-msg-date">12:01</div>
                </div>
                <div class="chat-msg-item" id="message-3">
                    <div class="chat-msg-text">Есть в наличии?</div>
                </div>
            </body>
        "#;

        let details = FunPayClient::parse_chat_page(html, "node777").unwrap();
        assert_eq!(details.messages.len(), 3);
        assert!(details.messages[0].is_outgoing);
        assert_eq!(details.messages[0].sender, "MyShop");
        // Substring or continuation from buyer MUST remain incoming!
        assert!(!details.messages[1].is_outgoing);
        assert_eq!(details.messages[1].sender, "MyShop_fan");
        assert!(!details.messages[2].is_outgoing);
        assert_eq!(details.messages[2].sender, "MyShop_fan");

        // Author ID attribution via history JSON
        let json = r#"{
            "chat": {
                "hasHistory": false,
                "messages": [
                    {
                        "id": 201,
                        "author": 888,
                        "html": "<div class=\"chat-msg-item\" id=\"message-201\"><a href=\"https://funpay.com/users/888/\" class=\"chat-msg-author-link\">Buyer</a><div class=\"chat-msg-text\">Куплю</div></div>"
                    },
                    {
                        "id": 202,
                        "author": 777,
                        "html": "<div class=\"chat-msg-item\" id=\"message-202\"><div class=\"chat-msg-text\">Оплачивайте</div></div>"
                    }
                ]
            }
        }"#;
        let (h_msgs, _, _) = FunPayClient::parse_history_json_with_identity(json, "node777", 777, "MyShop").unwrap();
        assert_eq!(h_msgs.len(), 2);
        assert!(!h_msgs[0].is_outgoing);
        assert_eq!(h_msgs[0].sender, "Buyer");
        assert!(h_msgs[1].is_outgoing);
        assert_eq!(h_msgs[1].sender, "MyShop");
    }

    #[test]
    fn test_extract_peer_status_from_html() {
        let html_online_class = r#"
            <div class="chat-header">
                <div class="media media-user online">
                    <div class="media-user-status"></div>
                </div>
            </div>
        "#;
        let (st1, on1) = FunPayClient::extract_peer_status_from_html(html_online_class);
        assert!(on1);
        assert_eq!(st1, "В сети");

        let html_online_text = r#"<div class="chat-header"><span class="media-user-status">Онлайн</span></div>"#;
        let (st2, on2) = FunPayClient::extract_peer_status_from_html(html_online_text);
        assert!(on2);
        assert_eq!(st2, "В сети");

        let html_offline_text = r#"<div class="chat-header"><span class="media-user-status">Был(а) 4 мин. назад</span></div>"#;
        let (st3, on3) = FunPayClient::extract_peer_status_from_html(html_offline_text);
        assert!(!on3);
        assert_eq!(st3, "Был(а) 4 мин. назад");
    }

    #[test]
    fn test_duplicate_text_with_distinct_server_ids_kept() {
        let html = r#"
            <body data-app-data='{"userId": 777, "csrf-token": "tok"}'>
                <div class="chat-msg-item chat-msg-with-head" id="message-501">
                    <a href="https://funpay.com/users/888/" class="chat-msg-author-link">Peer</a>
                    <div class="chat-msg-text">фцв</div>
                    <div class="chat-msg-date">16:17</div>
                </div>
                <div class="chat-msg-item" id="message-502">
                    <div class="chat-msg-text">фцв</div>
                    <div class="chat-msg-date">16:17</div>
                </div>
            </body>
        "#;
        let details = FunPayClient::parse_chat_page(html, "node888").unwrap();
        assert_eq!(details.messages.len(), 2);
        assert_eq!(details.messages[0].id, "501");
        assert_eq!(details.messages[1].id, "502");
    }

    #[test]
    fn test_parse_trade_currency_whitespace_and_profile_lots_reviews() {
        let trade_html = r#"
            <a class="tc-item" href="/orders/L3PRY5DD/">
                <div class="order-desc">
                    <div>USD (Турция), По логину 🔥 , 1 шт., ..</div>
                    <div class="text-muted">
                                Steam, Пополнение
                    </div>
                </div>
                <div class="media-user-name">BanThe</div>
                <div class="tc-price">3.50 <span class="unit">$</span></div>
                <div class="tc-status">Закрыт</div>
                <div class="tc-date-time">Сегодня 01:11</div>
            </a>
        "#;
        let orders = FunPayClient::parse_trade_html(trade_html).unwrap();
        assert_eq!(orders.len(), 1);
        assert_eq!(orders[0].id, "L3PRY5DD");
        assert_eq!(orders[0].currency, "$");
        assert_eq!(orders[0].price_rub, 3.5);
        assert_eq!(
            orders[0].title,
            "USD (Турция), По логину 🔥 , 1 шт., .. Steam, Пополнение"
        );

        let profile_html = r#"
            <div class="offer">
                <div class="offer-list-title"><h3><a href="/lots/99/">Steam Пополнение</a></h3></div>
                <div class="tc">
                    <a href="/lots/offer?id=77701" class="tc-item">
                        <div class="tc-desc"><div class="tc-desc-text">USD (Турция), По логину</div></div>
                        <div class="tc-amount">999</div>
                        <div class="tc-price"><div>3.50 <span class="unit">$</span></div></div>
                    </a>
                </div>
            </div>
            <div class="review-item">
                <div class="review-item-head">
                    <div class="avatar-photo" style="background-image: url('/img/layout/avatar.png')"></div>
                    <div class="media-user-name"><a href="/users/55/">BanThe</a></div>
                    <div class="rating"><div class="rating5"></div></div>
                    <div class="review-item-date">26 ноября в 22:11</div>
                </div>
                <div class="review-item-order"><a href="https://funpay.com/orders/L3PRY5DD/">Заказ #L3PRY5DD</a></div>
                <div class="review-item-text">лучший!!!</div>
                <div class="review-item-answer">
                    <div class="review-item-answer-head">Ответ продавца</div>
                    <div>Спасибо за покупку!</div>
                </div>
            </div>
        "#;
        let lots = FunPayClient::parse_user_lots_html(profile_html).unwrap();
        assert_eq!(lots.len(), 1);
        assert_eq!(lots[0].id, "77701");
        assert_eq!(lots[0].category, "Steam Пополнение");
        assert_eq!(lots[0].node_id, Some("99".to_string()));
        assert_eq!(lots[0].price_text, "3.50 $");

        let reviews = FunPayClient::parse_user_reviews_html(profile_html).unwrap();
        assert_eq!(reviews.len(), 1);
        assert_eq!(reviews[0].id, "L3PRY5DD");
        assert_eq!(
            reviews[0].avatar_url,
            Some("https://funpay.com/img/layout/avatar.png".to_string())
        );
        assert_eq!(reviews[0].seller_reply, Some("Спасибо за покупку!".to_string()));
    }

    #[test]
    fn test_parse_lot_edit_html_extracts_dynamic_fields_and_selects() {
        let html = r#"
            <html>
              <body>
                <a class="js-back-link" href="/lots/99/">Steam Пополнение</a>
                <form class="form-offer-editor" action="/lots/offerSave" method="post">
                  <input type="hidden" name="csrf_token" value="csrf_abc">
                  <input type="hidden" name="form_created_at" value="170000111">
                  <input type="hidden" name="offer_id" value="77701">
                  <input type="hidden" name="node_id" value="99">
                  <div class="form-group">
                    <label class="control-label">Регион</label>
                    <select name="fields[region]">
                      <option value="1">Турция</option>
                      <option value="2" selected>Казахстан</option>
                    </select>
                  </div>
                  <div class="form-group">
                    <label class="control-label">Краткое описание</label>
                    <input type="text" name="fields[summary][ru]" value="Быстрое пополнение Steam">
                  </div>
                  <div class="form-group">
                    <label class="control-label">Подробное описание</label>
                    <textarea name="fields[desc][ru]">Работаю быстро и безопасно</textarea>
                  </div>
                  <div class="form-group">
                    <label class="control-label">Цена</label>
                    <input type="text" name="price" value="149.50">
                  </div>
                  <div class="form-group">
                    <label class="control-label"><input type="checkbox" name="active" checked> Активен</label>
                  </div>
                  <div class="form-group">
                    <label class="control-label"><input type="checkbox" name="auto_delivery"> Автовыдача</label>
                  </div>
                </form>
              </body>
            </html>
        "#;

        let form = FunPayClient::parse_lot_edit_html(html, None, None).unwrap();
        assert_eq!(form.offer_id, "77701");
        assert_eq!(form.node_id, "99");
        assert_eq!(form.category_name, "Steam Пополнение");
        assert_eq!(form.csrf_token, "csrf_abc");
        assert_eq!(form.raw_fields.get("fields[region]").map(String::as_str), Some("2"));
        assert_eq!(form.raw_fields.get("price").map(String::as_str), Some("149.50"));
        assert_eq!(form.raw_fields.get("active").map(String::as_str), Some("on"));
        assert_eq!(form.raw_fields.get("auto_delivery").map(String::as_str), Some(""));

        let region_field = form.fields.iter().find(|f| f.name == "fields[region]").unwrap();
        assert_eq!(region_field.field_type, "select");
        assert_eq!(region_field.options.len(), 2);
        assert_eq!(region_field.options[1].label, "Казахстан");
    }

    #[test]
    fn test_parse_lot_edit_html_extracts_data_fields_conditions() {
        let html = r#"
            <html>
              <body>
                <form class="form-offer-editor" action="/lots/offerSave" method="post">
                  <input type="hidden" name="csrf_token" value="csrf_cond">
                  <input type="hidden" name="node_id" value="1340">
                  <div class="lot-fields" data-fields='[{"id":"type","conditions":[]},{"id":"reaction_type","conditions":[{"id":"type","list":["Реакции"]}]},{"id":"member_type","conditions":[{"id":"type","list":["Подписчики"]}]}]'>
                    <div class="form-group lot-field" data-id="type">
                      <label class="control-label">Тип услуги</label>
                      <select name="fields[type]">
                        <option value="Реакции">Реакции</option>
                        <option value="Подписчики" selected>Подписчики</option>
                        <option value="Дизайн">Дизайн</option>
                      </select>
                    </div>
                    <div class="form-group lot-field" data-id="reaction_type" style="display: none;">
                      <label class="control-label">Тип реакций</label>
                      <select name="fields[reaction_type]">
                        <option value="">—</option>
                        <option value="Позитивные">Позитивные</option>
                      </select>
                    </div>
                    <div class="form-group lot-field" data-id="member_type">
                      <label class="control-label">Тип участника</label>
                      <select name="fields[member_type]">
                        <option value="">—</option>
                        <option value="Онлайн участник" selected>Онлайн участник</option>
                      </select>
                    </div>
                  </div>
                </form>
              </body>
            </html>
        "#;

        let form = FunPayClient::parse_lot_edit_html(html, None, None).unwrap();
        let member_field = form.fields.iter().find(|f| f.name == "fields[member_type]").unwrap();
        assert_eq!(member_field.field_id.as_deref(), Some("member_type"));
        assert_eq!(member_field.conditions.len(), 1);
        assert_eq!(member_field.conditions[0].id, "type");
        assert_eq!(member_field.conditions[0].list, vec!["Подписчики".to_string()]);

        let reaction_field = form.fields.iter().find(|f| f.name == "fields[reaction_type]").unwrap();
        assert_eq!(reaction_field.conditions.len(), 1);
        assert_eq!(reaction_field.conditions[0].id, "type");
        assert_eq!(reaction_field.conditions[0].list, vec!["Реакции".to_string()]);
    }

    #[test]
    fn test_parse_lot_edit_html_prioritizes_lot_fields_and_radio_box() {
        let html = r#"
            <html>
              <body>
                <form class="form-offer-editor" action="/lots/offerSave" method="post">
                  <button type="button" data-fields='{"unrelated":true}'></button>
                  <div class="lot-fields" data-fields='[{"id":"type","conditions":[]},{"id":"subtype","conditions":[{"id":"type","list":["A"]},{"id":"type","list":["B"]}]}]'>
                    <div class="form-group lot-field" data-id="type">
                      <label class="control-label">Тип</label>
                      <div class="lot-field-radio-box">
                        <input type="hidden" class="lot-field-input" name="fields[type]" value="A">
                        <button type="button" value="A">Вариант A</button>
                        <button type="button" value="B">Вариант B</button>
                      </div>
                    </div>
                    <div class="form-group lot-field" data-id="subtype">
                      <label class="control-label">Подтип</label>
                      <select name="fields[subtype]">
                        <option value="1">Один</option>
                      </select>
                    </div>
                  </div>
                </form>
              </body>
            </html>
        "#;

        let form = FunPayClient::parse_lot_edit_html(html, None, None).unwrap();
        let type_field = form.fields.iter().find(|f| f.name == "fields[type]").unwrap();
        assert_eq!(type_field.field_type, "select");
        assert_eq!(type_field.value, "A");
        assert_eq!(type_field.options.len(), 2);

        let sub_field = form.fields.iter().find(|f| f.name == "fields[subtype]").unwrap();
        assert_eq!(sub_field.conditions.len(), 2);
    }
}
