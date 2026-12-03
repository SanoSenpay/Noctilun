use crate::storage::Storage;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

fn default_currency() -> String {
    "₽".to_string()
}

/// Public profile information for a FunPay account (no secrets).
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

/// Multi-account state containing the list of configured accounts and active selection.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MultiAccountState {
    pub active_account_id: Option<String>,
    pub accounts: Vec<AccountProfile>,
}

const ACCOUNTS_STORAGE_KEY: &str = "foxen_multi_account_state";

/// Thread-safe multi-account manager persisted in SQLite storage.
#[derive(Clone)]
pub struct AccountManager {
    storage: Storage,
    state: Arc<Mutex<MultiAccountState>>,
}

impl AccountManager {
    /// Initialize manager by loading persisted state from SQLite.
    pub fn new(storage: Storage) -> Result<Self> {
        let state = match storage.get_kv(ACCOUNTS_STORAGE_KEY)? {
            Some(json) => serde_json::from_str::<MultiAccountState>(&json).unwrap_or_default(),
            None => MultiAccountState::default(),
        };

        Ok(Self {
            storage,
            state: Arc::new(Mutex::new(state)),
        })
    }

    /// Retrieve full multi-account state.
    pub fn get_state(&self) -> MultiAccountState {
        self.state.lock().unwrap().clone()
    }

    /// List all registered accounts.
    pub fn list_accounts(&self) -> Vec<AccountProfile> {
        self.state.lock().unwrap().accounts.clone()
    }

    /// Get active account profile, if any.
    pub fn active_account(&self) -> Option<AccountProfile> {
        let state = self.state.lock().unwrap();
        state
            .active_account_id
            .as_ref()
            .and_then(|id| state.accounts.iter().find(|acc| &acc.id == id).cloned())
    }

    /// Add a new account or update an existing one, persisting changes to storage.
    pub fn add_or_update_account(&self, profile: AccountProfile) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        let id = profile.id.clone();
        if let Some(existing) = state.accounts.iter_mut().find(|acc| acc.id == id) {
            *existing = profile;
        } else {
            state.accounts.push(profile);
        }

        // If no active account is currently selected, make this account active
        if state.active_account_id.is_none() {
            state.active_account_id = Some(id);
        }

        self.persist_state(&state)
    }

    /// Select an account as the active one.
    pub fn set_active_account(&self, id: &str) -> Result<bool> {
        let mut state = self.state.lock().unwrap();
        if state.accounts.iter().any(|acc| acc.id == id) {
            state.active_account_id = Some(id.to_string());
            self.persist_state(&state)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Remove an account by ID and persist changes.
    pub fn remove_account(&self, id: &str) -> Result<bool> {
        let mut state = self.state.lock().unwrap();
        let initial_len = state.accounts.len();
        state.accounts.retain(|acc| acc.id != id);

        if state.accounts.len() < initial_len {
            if state.active_account_id.as_deref() == Some(id) {
                state.active_account_id = state.accounts.first().map(|acc| acc.id.clone());
            }
            self.persist_state(&state)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn persist_state(&self, state: &MultiAccountState) -> Result<()> {
        let json = serde_json::to_string(state)?;
        self.storage.set_kv(ACCOUNTS_STORAGE_KEY, &json)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_profile(id: &str, username: &str) -> AccountProfile {
        AccountProfile {
            id: id.to_string(),
            username: username.to_string(),
            avatar_url: None,
            balance_rub: 1500.50,
            currency: "₽".to_string(),
            active_orders_count: 2,
            unread_chats_count: 5,
            is_online: true,
        }
    }

    #[test]
    fn test_account_manager_add_and_list() {
        let storage = Storage::open_in_memory().unwrap();
        let manager = AccountManager::new(storage).unwrap();

        assert_eq!(manager.list_accounts().len(), 0);
        assert_eq!(manager.active_account(), None);

        let p1 = sample_profile("101", "SellerOne");
        manager.add_or_update_account(p1.clone()).unwrap();

        assert_eq!(manager.list_accounts().len(), 1);
        assert_eq!(manager.active_account(), Some(p1));
    }

    #[test]
    fn test_account_manager_active_selection() {
        let storage = Storage::open_in_memory().unwrap();
        let manager = AccountManager::new(storage).unwrap();

        let p1 = sample_profile("101", "SellerOne");
        let p2 = sample_profile("102", "SellerTwo");

        manager.add_or_update_account(p1.clone()).unwrap();
        manager.add_or_update_account(p2.clone()).unwrap();

        assert_eq!(manager.active_account(), Some(p1.clone()));

        assert!(manager.set_active_account("102").unwrap());
        assert_eq!(manager.active_account(), Some(p2));

        assert!(!manager.set_active_account("999").unwrap());
    }

    #[test]
    fn test_account_manager_remove_and_persistence() {
        let storage = Storage::open_in_memory().unwrap();
        let manager = AccountManager::new(storage.clone()).unwrap();

        let p1 = sample_profile("101", "SellerOne");
        let p2 = sample_profile("102", "SellerTwo");

        manager.add_or_update_account(p1).unwrap();
        manager.add_or_update_account(p2.clone()).unwrap();

        assert!(manager.remove_account("101").unwrap());
        assert_eq!(manager.list_accounts().len(), 1);
        assert_eq!(manager.active_account(), Some(p2.clone()));

        // Check persistence: initialize new manager on the same storage
        let manager2 = AccountManager::new(storage).unwrap();
        assert_eq!(manager2.list_accounts().len(), 1);
        assert_eq!(manager2.active_account(), Some(p2));
    }
}
