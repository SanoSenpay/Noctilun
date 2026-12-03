use crate::settings::AppSettings;
use anyhow::Result;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};

fn default_currency() -> String {
    "₽".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderRecord {
    pub order_id: String,
    pub buyer_name: String,
    #[serde(default)]
    pub buyer_avatar_url: Option<String>,
    pub description: String,
    pub amount_rub: f64,
    #[serde(default = "default_currency")]
    pub currency: String,
    pub status: String,
    pub created_at: i64,
}

/// Encrypted secret blob record stored in SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretBlobRecord {
    pub key: String,
    pub ciphertext: Vec<u8>,
    pub backend: String,          // "dpapi" | "aes-256-gcm" | "mock"
    pub nonce: Option<Vec<u8>>,   // 12-byte IV for AES-GCM (None for DPAPI)
    pub salt: Option<Vec<u8>>,    // 16-byte PBKDF2 salt (None for DPAPI)
    pub created_at: i64,          // UNIX epoch ms
    pub updated_at: i64,          // UNIX epoch ms
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyRevenue {
    pub date: String,
    pub amount_rub: f64,
    pub order_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SalesStats {
    pub total_revenue_rub: f64,
    pub total_orders: usize,
    pub average_check_rub: f64,
    pub completed_orders: usize,
    pub seven_days_revenue_rub: f64,
    pub seven_days_orders: usize,
    pub daily: Vec<DailyRevenue>,
    #[serde(default)]
    pub refunded_orders: usize,
    #[serde(default)]
    pub pending_orders: usize,
    #[serde(default)]
    pub revenue_by_currency: std::collections::BTreeMap<String, f64>,
    #[serde(default)]
    pub average_check_by_currency: std::collections::BTreeMap<String, f64>,
    #[serde(default)]
    pub seven_days_revenue_by_currency: std::collections::BTreeMap<String, f64>,
}

/// Thread-safe SQLite storage for core app state, cached data, and history.
#[derive(Clone)]
pub struct Storage {
    conn: Arc<Mutex<Connection>>,
}

fn round_money(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn normalize_currency_symbol(raw: &str) -> String {
    let up = raw.trim().to_ascii_uppercase();
    if up.contains('$') || up.contains("USD") {
        "$".to_string()
    } else if up.contains('€') || up.contains("EUR") {
        "€".to_string()
    } else if up.is_empty() || up.contains('₽') || up.contains("RUB") || up.contains("РУБ") {
        "₽".to_string()
    } else {
        raw.trim().to_string()
    }
}

const COMPLETED_STATUS_SQL: &str = "(status = 'completed' OR LOWER(status) LIKE '%закрыт%')";
const REFUNDED_STATUS_SQL: &str = "(status = 'refunded' OR LOWER(status) LIKE '%возврат%' OR LOWER(status) LIKE '%отмен%' OR LOWER(status) LIKE '%refund%')";
const PENDING_STATUS_SQL: &str = "(status = 'paid' OR LOWER(status) LIKE '%оплач%' OR LOWER(status) LIKE '%в работе%')";

impl Storage {
    /// Open or create an SQLite database at the specified path.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let conn = Connection::open(path)?;
        let storage = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        storage.init_tables()?;
        Ok(storage)
    }

    /// In-memory database for testing and ephemeral execution.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let storage = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        storage.init_tables()?;
        Ok(storage)
    }

    fn init_tables(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS kv_store (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS event_history (
                seq INTEGER PRIMARY KEY,
                topic TEXT NOT NULL,
                payload TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS orders (
                order_id TEXT PRIMARY KEY,
                buyer_name TEXT NOT NULL,
                description TEXT NOT NULL,
                amount_rub REAL NOT NULL,
                status TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS secret_blobs (
                key TEXT PRIMARY KEY,
                ciphertext BLOB NOT NULL,
                backend TEXT NOT NULL,
                nonce BLOB,
                salt BLOB,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            "#,
        )?;

        // Schema migration for currency & buyer_avatar_url columns on existing SQLite databases
        let _ = conn.execute(
            "ALTER TABLE orders ADD COLUMN currency TEXT NOT NULL DEFAULT '₽'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE orders ADD COLUMN buyer_avatar_url TEXT",
            [],
        );

        // Purge obsolete mock orders from previous versions
        let _ = conn.execute("DELETE FROM orders WHERE order_id LIKE 'FO-%'", []);

        Ok(())
    }

    pub fn set_kv(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis() as i64;
        conn.execute(
            "INSERT INTO kv_store (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = ?2, updated_at = ?3",
            params![key, value, now],
        )?;
        Ok(())
    }

    pub fn get_kv(&self, key: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT value FROM kv_store WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    pub fn delete_kv(&self, key: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let count = conn.execute("DELETE FROM kv_store WHERE key = ?1", params![key])?;
        Ok(count > 0)
    }

    pub fn insert_order(&self, order: &OrderRecord) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let cur = if order.currency.trim().is_empty() {
            "₽"
        } else {
            order.currency.trim()
        };
        let avatar = order
            .buyer_avatar_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        conn.execute(
            "INSERT INTO orders (order_id, buyer_name, buyer_avatar_url, description, amount_rub, currency, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(order_id) DO UPDATE SET
                buyer_name = ?2,
                buyer_avatar_url = COALESCE(?3, orders.buyer_avatar_url),
                description = ?4,
                amount_rub = ?5,
                currency = ?6,
                status = ?7,
                created_at = ?8",
            params![
                order.order_id,
                order.buyer_name,
                avatar,
                order.description,
                order.amount_rub,
                cur,
                order.status,
                order.created_at
            ],
        )?;
        Ok(())
    }

    pub fn get_orders(&self, limit: usize) -> Result<Vec<OrderRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT order_id, buyer_name, buyer_avatar_url, description, amount_rub, COALESCE(currency, '₽'), status, created_at
             FROM orders ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(OrderRecord {
                order_id: row.get(0)?,
                buyer_name: row.get(1)?,
                buyer_avatar_url: row.get(2)?,
                description: row.get(3)?,
                amount_rub: row.get(4)?,
                currency: row.get(5)?,
                status: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        Ok(list)
    }

    pub fn get_sales_stats(&self) -> Result<SalesStats> {
        let conn = self.conn.lock().unwrap();
        let all_sql = format!(
            "SELECT COUNT(*),
                    COUNT(CASE WHEN {completed} THEN 1 END),
                    COUNT(CASE WHEN {refunded} THEN 1 END),
                    COUNT(CASE WHEN {pending} THEN 1 END)
             FROM orders",
            completed = COMPLETED_STATUS_SQL,
            refunded = REFUNDED_STATUS_SQL,
            pending = PENDING_STATUS_SQL,
        );
        let mut stmt = conn.prepare(&all_sql)?;
        let (total_orders, completed_orders, refunded_orders, pending_orders): (usize, usize, usize, usize) =
            stmt.query_row([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?;

        let mut revenue_by_currency: std::collections::BTreeMap<String, f64> =
            std::collections::BTreeMap::new();
        let cur_sql = format!(
            "SELECT COALESCE(currency, '₽'), COALESCE(SUM(amount_rub), 0.0)
             FROM orders WHERE {cond} GROUP BY COALESCE(currency, '₽')",
            cond = COMPLETED_STATUS_SQL
        );
        {
            let mut cur_stmt = conn.prepare(&cur_sql)?;
            let rows = cur_stmt.query_map([], |row| {
                let raw_cur: String = row.get(0)?;
                let sum: f64 = row.get(1)?;
                Ok((raw_cur, sum))
            })?;
            for r in rows {
                let (raw_cur, sum) = r?;
                let sym = normalize_currency_symbol(&raw_cur);
                *revenue_by_currency.entry(sym).or_insert(0.0) += sum;
            }
        }
        for val in revenue_by_currency.values_mut() {
            *val = round_money(*val);
        }

        let total_revenue_rub = revenue_by_currency.get("₽").copied().unwrap_or(0.0);
        let average_check_rub = if completed_orders > 0 {
            round_money(total_revenue_rub / completed_orders as f64)
        } else {
            0.0
        };

        let mut average_check_by_currency: std::collections::BTreeMap<String, f64> =
            std::collections::BTreeMap::new();
        if completed_orders > 0 {
            for (cur, &rev) in &revenue_by_currency {
                if rev > 0.0 {
                    average_check_by_currency.insert(
                        cur.clone(),
                        round_money(rev / completed_orders as f64),
                    );
                }
            }
        }

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis() as i64;
        let day_ms = 86_400_000i64;
        let seven_days_ago = now_ms - 7 * day_ms;

        let seven_days_orders: usize = {
            let s7_cnt_sql = format!(
                "SELECT COUNT(*) FROM orders WHERE created_at >= ?1 AND {cond}",
                cond = COMPLETED_STATUS_SQL
            );
            let mut s7 = conn.prepare(&s7_cnt_sql)?;
            s7.query_row(params![seven_days_ago], |row| row.get(0))?
        };

        let mut seven_days_revenue_by_currency: std::collections::BTreeMap<String, f64> =
            std::collections::BTreeMap::new();
        {
            let s7_cur_sql = format!(
                "SELECT COALESCE(currency, '₽'), COALESCE(SUM(amount_rub), 0.0)
                 FROM orders WHERE created_at >= ?1 AND {cond} GROUP BY COALESCE(currency, '₽')",
                cond = COMPLETED_STATUS_SQL
            );
            let mut s7_stmt = conn.prepare(&s7_cur_sql)?;
            let rows = s7_stmt.query_map(params![seven_days_ago], |row| {
                let raw_cur: String = row.get(0)?;
                let sum: f64 = row.get(1)?;
                Ok((raw_cur, sum))
            })?;
            for r in rows {
                let (raw_cur, sum) = r?;
                let sym = normalize_currency_symbol(&raw_cur);
                *seven_days_revenue_by_currency.entry(sym).or_insert(0.0) += sum;
            }
        }
        for val in seven_days_revenue_by_currency.values_mut() {
            *val = round_money(*val);
        }
        let seven_days_revenue_rub = seven_days_revenue_by_currency
            .get("₽")
            .copied()
            .unwrap_or(0.0);

        let mut daily = Vec::new();
        let day_sql = format!(
            "SELECT COUNT(*), COALESCE(SUM(amount_rub), 0.0)
             FROM orders WHERE created_at >= ?1 AND created_at < ?2 AND {cond}",
            cond = COMPLETED_STATUS_SQL
        );

        for i in (0..7).rev() {
            let day_start = now_ms - (i + 1) * day_ms;
            let day_end = now_ms - i * day_ms;

            let mut day_stmt = conn.prepare(&day_sql)?;
            let (count, sum): (usize, f64) = day_stmt
                .query_row(params![day_start, day_end], |row| Ok((row.get(0)?, row.get(1)?)))?;

            let label = if i == 0 {
                "Сегодня".to_string()
            } else if i == 1 {
                "Вчера".to_string()
            } else {
                format!("-{} дн.", i)
            };

            daily.push(DailyRevenue {
                date: label,
                amount_rub: round_money(sum),
                order_count: count,
            });
        }

        Ok(SalesStats {
            total_revenue_rub,
            total_orders,
            average_check_rub,
            completed_orders,
            seven_days_revenue_rub,
            seven_days_orders,
            daily,
            refunded_orders,
            pending_orders,
            revenue_by_currency,
            average_check_by_currency,
            seven_days_revenue_by_currency,
        })
    }

    pub fn seed_mock_orders_if_empty(&self) -> Result<()> {
        let count: i64 = {
            let conn = self.conn.lock().unwrap();
            conn.query_row("SELECT COUNT(*) FROM orders", [], |r| r.get(0))?
        };

        if count == 0 {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis() as i64;
            let day_ms = 86_400_000i64;

            let samples = vec![
                ("FO-9921", "Alex_Gamer", "Ключ активации Steam (Cyberpunk 2077)", 1850.0, "completed", now - 1000 * 60 * 15),
                ("FO-9920", "Dmitry_K", "Telegram Stars x500", 650.0, "completed", now - 1000 * 60 * 55),
                ("FO-9919", "Elena_99", "Discord Nitro 1 месяц", 320.0, "completed", now - day_ms - 1000 * 3600 * 3),
                ("FO-9918", "MaxPayne", "CS2 Prime Status Upgrade", 1490.0, "completed", now - day_ms * 2 - 1000 * 3600 * 5),
                ("FO-9917", "Semen_Pro", "Brawl Stars 170 кристаллов", 890.0, "completed", now - day_ms * 3 - 1000 * 3600 * 2),
                ("FO-9916", "Vika_Star", "Steam Wallet 1000 RUB", 1120.0, "completed", now - day_ms * 4 - 1000 * 3600 * 8),
                ("FO-9915", "Nikita_Fast", "Roblox 800 Robux", 750.0, "completed", now - day_ms * 5 - 1000 * 3600 * 4),
                ("FO-9914", "CyberFox", "Spotify Premium 3 месяца", 480.0, "completed", now - day_ms * 6 - 1000 * 3600 * 6),
            ];

            for (id, buyer, desc, amt, status, ts) in samples {
                self.insert_order(&OrderRecord {
                    order_id: id.to_string(),
                    buyer_name: buyer.to_string(),
                    buyer_avatar_url: None,
                    description: desc.to_string(),
                    amount_rub: amt,
                    currency: "₽".to_string(),
                    status: status.to_string(),
                    created_at: ts,
                })?;
            }
        }
        Ok(())
    }

    pub fn get_settings(&self) -> Result<AppSettings> {
        if let Some(json_str) = self.get_kv("app_settings")? {
            if let Ok(settings) = serde_json::from_str::<AppSettings>(&json_str) {
                return Ok(settings);
            }
        }
        Ok(AppSettings::default())
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let json_str = serde_json::to_string(settings)?;
        self.set_kv("app_settings", &json_str)?;
        Ok(())
    }

    /// Inserts or updates an encrypted secret blob.
    pub fn set_secret_blob(&self, record: &SecretBlobRecord) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO secret_blobs (key, ciphertext, backend, nonce, salt, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(key) DO UPDATE SET
                ciphertext = ?2, backend = ?3, nonce = ?4, salt = ?5, updated_at = ?7",
            params![
                record.key,
                record.ciphertext,
                record.backend,
                record.nonce,
                record.salt,
                record.created_at,
                record.updated_at,
            ],
        )?;
        Ok(())
    }

    /// Retrieves an encrypted secret blob by key.
    pub fn get_secret_blob(&self, key: &str) -> Result<Option<SecretBlobRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT key, ciphertext, backend, nonce, salt, created_at, updated_at
             FROM secret_blobs WHERE key = ?1",
        )?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            Ok(Some(SecretBlobRecord {
                key: row.get(0)?,
                ciphertext: row.get(1)?,
                backend: row.get(2)?,
                nonce: row.get(3)?,
                salt: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            }))
        } else {
            Ok(None)
        }
    }

    /// Deletes an encrypted secret blob by key. Returns true if a record was removed.
    pub fn delete_secret_blob(&self, key: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let count = conn.execute("DELETE FROM secret_blobs WHERE key = ?1", params![key])?;
        Ok(count > 0)
    }

    /// Lists all secret keys stored in SQLite without exposing ciphertext.
    pub fn list_secret_keys(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT key FROM secret_blobs ORDER BY key ASC")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        let mut keys = Vec::new();
        for r in rows {
            keys.push(r?);
        }
        Ok(keys)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_storage_kv() {
        let storage = Storage::open_in_memory().unwrap();
        assert_eq!(storage.get_kv("nonexistent").unwrap(), None);

        storage.set_kv("theme", "dark").unwrap();
        assert_eq!(storage.get_kv("theme").unwrap(), Some("dark".to_string()));

        storage.set_kv("theme", "light").unwrap();
        assert_eq!(storage.get_kv("theme").unwrap(), Some("light".to_string()));

        assert!(storage.delete_kv("theme").unwrap());
        assert_eq!(storage.get_kv("theme").unwrap(), None);
    }

    #[test]
    fn test_storage_orders_and_stats() {
        let storage = Storage::open_in_memory().unwrap();
        storage.seed_mock_orders_if_empty().unwrap();

        let orders = storage.get_orders(10).unwrap();
        assert_eq!(orders.len(), 8);

        let stats = storage.get_sales_stats().unwrap();
        assert_eq!(stats.total_orders, 8);
        assert!(stats.total_revenue_rub > 7000.0);
        assert!(stats.average_check_rub > 500.0);
        assert_eq!(stats.seven_days_orders, 8);
        assert!(stats.seven_days_revenue_rub > 7000.0);
        assert_eq!(stats.daily.len(), 7);
    }

    #[test]
    fn test_sales_stats_excludes_refunded_and_paid_from_revenue() {
        let storage = Storage::open_in_memory().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;

        storage
            .insert_order(&OrderRecord {
                order_id: "ORD-1".into(),
                buyer_name: "u1".into(),
                buyer_avatar_url: None,
                description: "Completed".into(),
                amount_rub: 100.50,
                currency: "₽".into(),
                status: "completed".into(),
                created_at: now - 10_000,
            })
            .unwrap();
        storage
            .insert_order(&OrderRecord {
                order_id: "ORD-2".into(),
                buyer_name: "u2".into(),
                buyer_avatar_url: None,
                description: "Refunded".into(),
                amount_rub: 330.74,
                currency: "₽".into(),
                status: "refunded".into(),
                created_at: now - 5_000,
            })
            .unwrap();
        storage
            .insert_order(&OrderRecord {
                order_id: "ORD-3".into(),
                buyer_name: "u3".into(),
                buyer_avatar_url: None,
                description: "Paid not closed".into(),
                amount_rub: 500.0,
                currency: "₽".into(),
                status: "paid".into(),
                created_at: now - 2_000,
            })
            .unwrap();

        let stats = storage.get_sales_stats().unwrap();
        assert_eq!(stats.total_orders, 3);
        assert_eq!(stats.completed_orders, 1);
        assert_eq!(stats.refunded_orders, 1);
        assert_eq!(stats.pending_orders, 1);
        assert!((stats.total_revenue_rub - 100.50).abs() < 0.001);
        assert!((stats.average_check_rub - 100.50).abs() < 0.001);
        assert_eq!(stats.seven_days_orders, 1);
        assert!((stats.seven_days_revenue_rub - 100.50).abs() < 0.001);
    }

    #[test]
    fn test_sales_stats_separates_currencies_and_counts_refunds() {
        let storage = Storage::open_in_memory().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;

        storage
            .insert_order(&OrderRecord {
                order_id: "C-RUB".into(),
                buyer_name: "u1".into(),
                buyer_avatar_url: None,
                description: "Rub lot".into(),
                amount_rub: 4799.45,
                currency: "₽".into(),
                status: "completed".into(),
                created_at: now - 10_000,
            })
            .unwrap();
        storage
            .insert_order(&OrderRecord {
                order_id: "C-USD".into(),
                buyer_name: "u2".into(),
                buyer_avatar_url: None,
                description: "Usd lot".into(),
                amount_rub: 25.17,
                currency: "$".into(),
                status: "completed".into(),
                created_at: now - 8_000,
            })
            .unwrap();
        storage
            .insert_order(&OrderRecord {
                order_id: "R-1".into(),
                buyer_name: "u3".into(),
                buyer_avatar_url: None,
                description: "Refund".into(),
                amount_rub: 150.0,
                currency: "₽".into(),
                status: "refunded".into(),
                created_at: now - 5_000,
            })
            .unwrap();

        let stats = storage.get_sales_stats().unwrap();
        assert_eq!(stats.total_orders, 3);
        assert_eq!(stats.completed_orders, 2);
        assert_eq!(stats.refunded_orders, 1);
        assert!((stats.total_revenue_rub - 4799.45).abs() < 0.001);
        assert!((stats.revenue_by_currency.get("$").copied().unwrap_or(0.0) - 25.17).abs() < 0.001);
        assert!((stats.average_check_by_currency.get("₽").copied().unwrap_or(0.0) - 2399.73).abs() < 0.01);
        assert!((stats.average_check_by_currency.get("$").copied().unwrap_or(0.0) - 12.59).abs() < 0.01);
    }

    #[test]
    fn test_storage_settings() {
        let storage = Storage::open_in_memory().unwrap();
        let def = storage.get_settings().unwrap();
        assert_eq!(def.unfocus_delay_sec, 5);

        let mut custom = def.clone();
        custom.unfocus_delay_sec = 12;
        storage.save_settings(&custom).unwrap();

        let loaded = storage.get_settings().unwrap();
        assert_eq!(loaded.unfocus_delay_sec, 12);
    }

    #[test]
    fn test_storage_secret_blobs() {
        let storage = Storage::open_in_memory().unwrap();
        assert_eq!(storage.get_secret_blob("golden_key").unwrap(), None);
        assert_eq!(storage.list_secret_keys().unwrap(), Vec::<String>::new());

        let record = SecretBlobRecord {
            key: "golden_key".to_string(),
            ciphertext: vec![1, 2, 3, 4, 5],
            backend: "dpapi".to_string(),
            nonce: None,
            salt: None,
            created_at: 1000,
            updated_at: 1000,
        };
        storage.set_secret_blob(&record).unwrap();

        let loaded = storage.get_secret_blob("golden_key").unwrap().unwrap();
        assert_eq!(loaded, record);
        assert_eq!(storage.list_secret_keys().unwrap(), vec!["golden_key".to_string()]);

        // Update record
        let updated_record = SecretBlobRecord {
            key: "golden_key".to_string(),
            ciphertext: vec![9, 8, 7],
            backend: "aes-256-gcm".to_string(),
            nonce: Some(vec![0; 12]),
            salt: Some(vec![1; 16]),
            created_at: 1000,
            updated_at: 2000,
        };
        storage.set_secret_blob(&updated_record).unwrap();
        let loaded_updated = storage.get_secret_blob("golden_key").unwrap().unwrap();
        assert_eq!(loaded_updated, updated_record);

        // Delete
        assert!(storage.delete_secret_blob("golden_key").unwrap());
        assert_eq!(storage.get_secret_blob("golden_key").unwrap(), None);
        assert_eq!(storage.list_secret_keys().unwrap(), Vec::<String>::new());

        // Idempotent delete on non-existent returns false
        assert!(!storage.delete_secret_blob("golden_key").unwrap());
    }
}
