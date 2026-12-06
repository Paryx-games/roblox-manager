use ram_core::crypto::StoreSession;
use ram_core::models::{AccountStore, AppConfig};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct RuntimeState {
    pub accounts: AccountStore,
    pub config: AppConfig,
    pub config_path: PathBuf,
    pub session: Option<StoreSession>,
    pub unlocked: bool,
    pub legacy_store: bool,
    pub is_first_install: bool,
    pub credential_revisions: std::collections::HashMap<u64, u64>,
}

/// One async lock per account. Sign-out, refresh and addition of the same
/// account wait for each other, and unrelated accounts do not.
#[derive(Default)]
pub struct AccountGates {
    locks: Mutex<std::collections::HashMap<u64, Arc<tokio::sync::Mutex<()>>>>,
}

impl AccountGates {
    pub async fn lock(&self, user_id: u64) -> tokio::sync::OwnedMutexGuard<()> {
        let gate = self
            .locks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .entry(user_id)
            .or_default()
            .clone();
        gate.lock_owned().await
    }
}

/// Sign-outs in flight. A sign-out saves the login Roblox replaced after its
/// request answers, so closing RM before then would keep a revoked login.
#[derive(Default)]
pub struct SignOuts {
    active: std::sync::atomic::AtomicUsize,
    exit_waiting: std::sync::atomic::AtomicBool,
}

pub struct SignOutGuard(Arc<SignOuts>);

impl Drop for SignOutGuard {
    fn drop(&mut self) {
        self.0
            .active
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

impl SignOuts {
    pub fn begin(self: &Arc<Self>) -> SignOutGuard {
        self.active
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        SignOutGuard(self.clone())
    }

    pub fn is_active(&self) -> bool {
        self.active.load(std::sync::atomic::Ordering::SeqCst) > 0
    }

    /// Whether an exit request has to wait. When it does, the last sign-out to
    /// finish takes the exit through `take_deferred_exit`.
    pub fn hold_exit(&self) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        self.exit_waiting.store(true, SeqCst);
        if self.active.load(SeqCst) == 0 {
            self.exit_waiting.store(false, SeqCst);
            return false;
        }
        true
    }

    pub fn take_deferred_exit(&self) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        self.active.load(SeqCst) == 0 && self.exit_waiting.swap(false, SeqCst)
    }
}

#[derive(Clone)]
pub struct AppState {
    pub runtime: Arc<Mutex<RuntimeState>>,
    pub inventory_fetches: Arc<tokio::sync::Semaphore>,
    pub inventory_cache: Arc<ram_core::cache::ResponseCache<(u64, u64), Vec<crate::InventoryItem>>>,
    pub presence_cache:
        Arc<ram_core::cache::ResponseCache<(u64, u64, u64), ram_core::models::Presence>>,
    pub account_refresh: Arc<tokio::sync::Mutex<()>>,
    pub account_gates: Arc<AccountGates>,
    pub sign_outs: Arc<SignOuts>,
    pub startup_change: Arc<tokio::sync::Mutex<()>>,
    pub pending_additions:
        Arc<Mutex<std::collections::HashMap<String, crate::accounts::PendingAddition>>>,
    pub instances: Arc<Mutex<crate::instances::InstanceState>>,
    pub mac_rotated: Arc<std::sync::atomic::AtomicBool>,
    pub launch_queue: Arc<tokio::sync::Mutex<Option<std::time::Instant>>>,
    pub history: Arc<Mutex<ram_core::session_history::History>>,
    pub history_io: Arc<tokio::sync::Mutex<()>>,
    pub joins: Arc<crate::join_user::JoinState>,
    pub discord: Arc<crate::discord::NotificationQueue>,
    pub friends: Arc<crate::friends::FriendsState>,
    pub private_server_checks: Arc<crate::private_servers::CheckCache>,
    pub is_shutting_down: Arc<std::sync::atomic::AtomicBool>,
    pub export_in_progress: Arc<std::sync::atomic::AtomicBool>,
}

fn is_legacy_directory(directory: &Path) -> bool {
    directory.join("accounts.dat").is_file()
        || std::fs::read_to_string(directory.join("config.json"))
            .ok()
            .and_then(|content| serde_json::from_str::<AppConfig>(&content).ok())
            .is_some()
}

impl Default for AppState {
    fn default() -> Self {
        let data_dir = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("RM");
        let modern_config = data_dir.join("config.json");
        let legacy_directory = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(PathBuf::from))
            .filter(|directory| is_legacy_directory(directory));
        let source_directory = if modern_config.exists() || data_dir.join("accounts.dat").exists() {
            data_dir.clone()
        } else {
            legacy_directory.unwrap_or_else(|| data_dir.clone())
        };
        let config_path = source_directory.join("config.json");
        let mut config = AppConfig::load(&config_path);
        if !config.accounts_path.is_absolute() {
            config.accounts_path = source_directory.join(&config.accounts_path);
        }

        Self {
            runtime: Arc::new(Mutex::new(RuntimeState {
                is_first_install: !config.accounts_path.is_file()
                    && config.last_seen_version.is_none(),
                accounts: AccountStore::default(),
                config,
                config_path,
                session: None,
                unlocked: false,
                legacy_store: false,
                credential_revisions: std::collections::HashMap::new(),
            })),
            inventory_fetches: Arc::new(tokio::sync::Semaphore::new(4)),
            inventory_cache: Arc::new(ram_core::cache::ResponseCache::new(
                std::time::Duration::from_secs(15 * 60),
                64,
            )),
            presence_cache: Arc::new(ram_core::cache::ResponseCache::new(
                std::time::Duration::from_secs(2),
                2048,
            )),
            account_refresh: Arc::new(tokio::sync::Mutex::new(())),
            account_gates: Arc::new(AccountGates::default()),
            sign_outs: Arc::new(SignOuts::default()),
            startup_change: Arc::new(tokio::sync::Mutex::new(())),
            pending_additions: Arc::new(Mutex::new(std::collections::HashMap::new())),
            instances: Arc::new(Mutex::new(crate::instances::InstanceState::default())),
            mac_rotated: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            launch_queue: Arc::new(tokio::sync::Mutex::new(None)),
            history: Arc::new(Mutex::new(Default::default())),
            history_io: Arc::new(tokio::sync::Mutex::new(())),
            joins: Arc::new(Default::default()),
            discord: Arc::new(Default::default()),
            private_server_checks: Arc::new(Default::default()),
            friends: Arc::new(Default::default()),
            is_shutting_down: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            export_in_progress: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrelated_config_is_not_adopted_as_legacy_data() {
        let directory =
            std::env::temp_dir().join(format!("rm-legacy-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        ram_core::storage::atomic_write(
            &directory.join("config.json"),
            br#"{"otherApplication":true}"#,
        )
        .unwrap();
        assert!(!is_legacy_directory(&directory));
        AppConfig::default()
            .save(&directory.join("config.json"))
            .unwrap();
        assert!(is_legacy_directory(&directory));
        std::fs::remove_dir_all(directory).unwrap();
    }
}

#[cfg(test)]
mod sign_out_tests {
    use super::*;

    #[test]
    fn closing_waits_for_a_sign_out_and_that_sign_out_takes_the_exit() {
        let sign_outs = Arc::new(SignOuts::default());
        assert!(!sign_outs.hold_exit());
        assert!(!sign_outs.take_deferred_exit());
        let running = sign_outs.begin();
        assert!(sign_outs.hold_exit());
        // still running, so the exit is not taken yet
        assert!(!sign_outs.take_deferred_exit());
        drop(running);
        assert!(sign_outs.take_deferred_exit());
        assert!(!sign_outs.take_deferred_exit());
    }

    #[tokio::test]
    async fn one_account_waits_and_another_does_not() {
        let gates = AccountGates::default();
        let first = gates.lock(1).await;
        let other =
            tokio::time::timeout(std::time::Duration::from_millis(200), gates.lock(2)).await;
        assert!(other.is_ok());
        let same = tokio::time::timeout(std::time::Duration::from_millis(100), gates.lock(1)).await;
        assert!(same.is_err());
        drop(first);
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(200), gates.lock(1))
                .await
                .is_ok()
        );
    }
}
