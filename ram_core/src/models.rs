use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// A single Roblox account managed by RM.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    /// Roblox user ID.
    pub user_id: u64,
    /// Display name on Roblox.
    pub display_name: String,
    /// Roblox username.
    pub username: String,
    /// The encrypted `.ROBLOSECURITY` cookie (never stored in plaintext).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encrypted_cookie: Option<String>,
    /// Optional alias set by the user for quick identification.
    #[serde(default)]
    pub alias: String,
    /// Optional group for organizing accounts.
    #[serde(default)]
    pub group: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tag_ids: Vec<String>,
    /// Cached avatar thumbnail URL.
    #[serde(default)]
    pub avatar_url: String,
    /// Last known online presence.
    #[serde(default)]
    pub last_presence: Presence,
    /// Timestamp of the last successful login/validation.
    pub last_validated: Option<DateTime<Utc>>,
    /// Timestamp of the last launch requested for this account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used: Option<DateTime<Utc>>,
    /// Public Roblox account creation timestamp, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<DateTime<Utc>>,
    /// True if the last automatic revalidation found the cookie expired.
    #[serde(default)]
    pub cookie_expired: bool,
    /// Latest moderation state for the account (None = not moderated as of the
    /// last check, or never checked). Refreshed during periodic revalidation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moderation: Option<ModerationInfo>,
    /// Manual sort position (used in Custom sort mode). `u32::MAX` = not yet positioned.
    #[serde(default = "default_sort_order")]
    pub sort_order: u32,
    /// Whether this account is pinned (always shows at the top).
    #[serde(default)]
    pub is_pinned: bool,
    /// Kept in the list, but RM will not launch Roblox or open a browser as it.
    #[serde(default)]
    pub is_disabled: bool,
    /// Cached Roblox friend user IDs for this account. Small and cheap to keep
    /// in memory, and fast enough to use as a membership check before firing
    /// off a friends-only join attempt.
    #[serde(default)]
    pub friends_cache: HashSet<u64>,
}

impl Account {
    pub fn new(user_id: u64, username: String, display_name: String) -> Self {
        Self {
            user_id,
            display_name,
            username,
            encrypted_cookie: None,
            alias: String::new(),
            group: String::new(),
            tag_ids: Vec::new(),
            avatar_url: String::new(),
            last_presence: Presence::default(),
            last_validated: None,
            last_used: None,
            created_at: None,
            cookie_expired: false,
            moderation: None,
            sort_order: u32::MAX,
            is_pinned: false,
            is_disabled: false,
            friends_cache: HashSet::new(),
        }
    }

    pub fn can_launch(&self) -> bool {
        !self
            .moderation
            .as_ref()
            .is_some_and(ModerationInfo::is_active)
    }

    /// Returns the label shown in the sidebar (alias if set, otherwise username).
    pub fn label(&self) -> &str {
        if self.alias.is_empty() {
            &self.username
        } else {
            &self.alias
        }
    }
}

fn default_relaunch_delay() -> u32 {
    10
}

fn default_relaunch_attempts() -> u32 {
    3
}

#[cfg(test)]
mod tests {
    #[test]
    fn older_data_has_no_primary_or_disabled_accounts() {
        let mut config = serde_json::to_value(super::AppConfig::default()).unwrap();
        assert!(config
            .as_object_mut()
            .unwrap()
            .remove("primary_account_id")
            .is_some());
        let loaded: super::AppConfig = serde_json::from_value(config).unwrap();
        assert_eq!(loaded.primary_account_id, None);

        let account = super::Account::new(5, "synthetic".into(), "Synthetic".into());
        let mut value = serde_json::to_value(&account).unwrap();
        assert!(value
            .as_object_mut()
            .unwrap()
            .remove("is_disabled")
            .is_some());
        let loaded: super::Account = serde_json::from_value(value).unwrap();
        assert!(!loaded.is_disabled);
    }

    #[test]
    fn older_configs_load_with_auto_relaunch_off() {
        let mut value = serde_json::to_value(super::AppConfig::default()).unwrap();
        for key in [
            "auto_relaunch_on_crash",
            "auto_relaunch_on_close",
            "auto_relaunch_delay_secs",
            "auto_relaunch_max_attempts",
        ] {
            assert!(
                value.as_object_mut().unwrap().remove(key).is_some(),
                "{key}"
            );
        }
        let loaded: super::AppConfig = serde_json::from_value(value).unwrap();
        assert!(!loaded.auto_relaunch_on_crash && !loaded.auto_relaunch_on_close);
        assert_eq!(loaded.auto_relaunch_delay_secs, 10);
        assert_eq!(loaded.auto_relaunch_max_attempts, 3);
    }

    #[test]
    fn older_configs_keep_the_advanced_options_menu() {
        let mut value = serde_json::to_value(AppConfig::default()).unwrap();
        value.as_object_mut().unwrap().remove("tools_menu_enabled");
        let loaded: AppConfig = serde_json::from_value(value).unwrap();
        assert!(loaded.tools_menu_enabled);
    }

    #[test]
    fn an_unreadable_config_is_preserved_and_recovered_from_backup() {
        let directory = std::env::temp_dir().join(format!(
            "ram_config_recovery_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let path = directory.join("config.json");
        let mut config = super::AppConfig {
            accounts_path: directory.join("custom.dat"),
            ..Default::default()
        };
        config.save(&path).unwrap();
        config.launch_delay_secs = 42;
        config.save(&path).unwrap();
        std::fs::write(&path, b"{ synthetic damage").unwrap();

        let recovered = super::AppConfig::load(&path);
        assert_eq!(recovered.accounts_path, config.accounts_path);
        assert_eq!(
            super::AppConfig::load(&path).accounts_path,
            config.accounts_path
        );
        let preserved = std::fs::read_dir(&directory)
            .unwrap()
            .filter_map(Result::ok)
            .find(|entry| entry.file_name().to_string_lossy().contains(".invalid-"))
            .unwrap();
        assert_eq!(
            std::fs::read(preserved.path()).unwrap(),
            b"{ synthetic damage"
        );

        std::fs::write(&path, b"{ synthetic damage").unwrap();
        std::fs::write(crate::storage::backup_path(&path), b"also damaged").unwrap();
        assert_eq!(
            super::AppConfig::load(&path).accounts_path,
            super::AppConfig::default().accounts_path
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    use super::*;

    #[test]
    fn older_configs_start_with_the_window_visible() {
        let mut old = serde_json::to_value(AppConfig::default()).unwrap();
        old.as_object_mut().unwrap().remove("start_minimised");
        let mut loaded: AppConfig = serde_json::from_value(old).unwrap();
        assert!(!loaded.start_minimised);
        loaded.start_minimised = true;
        let saved: AppConfig =
            serde_json::from_slice(&serde_json::to_vec(&loaded).unwrap()).unwrap();
        assert!(saved.start_minimised);
    }

    #[test]
    fn older_configs_leave_capture_exclusion_disabled_and_preserve_other_preferences() {
        let mut old = serde_json::to_value(AppConfig::default()).unwrap();
        old.as_object_mut()
            .unwrap()
            .remove("hide_from_screen_capture");
        old.as_object_mut()
            .unwrap()
            .remove("roblox_cpu_limit_percent");
        old.as_object_mut()
            .unwrap()
            .remove("roblox_memory_limit_mb");
        old.as_object_mut()
            .unwrap()
            .remove("roblox_cpu_limit_action");
        old.as_object_mut()
            .unwrap()
            .remove("roblox_memory_limit_action");
        old["anonymize_names"] = serde_json::json!(true);
        let mut loaded: AppConfig = serde_json::from_value(old).unwrap();
        assert!(!loaded.hide_from_screen_capture);
        assert_eq!(loaded.roblox_cpu_limit_percent, None);
        assert_eq!(loaded.roblox_memory_limit_mb, None);
        assert_eq!(loaded.roblox_cpu_limit_action, CpuLimitAction::Warn);
        assert_eq!(loaded.roblox_memory_limit_action, MemoryLimitAction::Warn);
        assert!(loaded.anonymize_names);
        loaded.hide_from_screen_capture = true;
        let saved: AppConfig =
            serde_json::from_slice(&serde_json::to_vec(&loaded).unwrap()).unwrap();
        assert!(saved.hide_from_screen_capture && saved.anonymize_names);
    }

    #[test]
    fn existing_resource_limits_are_preserved_as_thresholds_with_warn_actions() {
        let mut old = serde_json::to_value(AppConfig::default()).unwrap();
        old["roblox_cpu_limit_percent"] = serde_json::json!(35);
        old["roblox_memory_limit_mb"] = serde_json::json!(4096);
        old.as_object_mut()
            .unwrap()
            .remove("roblox_cpu_limit_action");
        old.as_object_mut()
            .unwrap()
            .remove("roblox_memory_limit_action");

        let loaded: AppConfig = serde_json::from_value(old).unwrap();
        assert_eq!(loaded.roblox_cpu_limit_percent, Some(35));
        assert_eq!(loaded.roblox_memory_limit_mb, Some(4096));
        assert_eq!(loaded.roblox_cpu_limit_action, CpuLimitAction::Warn);
        assert_eq!(loaded.roblox_memory_limit_action, MemoryLimitAction::Warn);
    }

    #[test]
    fn older_configs_get_quiet_dependency_logging_without_changing_saved_levels() {
        let config = AppConfig::default();
        let mut old = serde_json::to_value(&config).unwrap();
        old.as_object_mut().unwrap().remove("log_targets");
        old["log_level"] = serde_json::json!("Warn");
        let loaded: AppConfig = serde_json::from_value(old).unwrap();
        assert_eq!(loaded.log_targets, default_log_targets());
        assert_eq!(loaded.log_level, LogLevel::Warn);
        assert_eq!(config.log_level, default_log_level());
    }

    #[test]
    fn new_accounts_allow_launching() {
        let account = Account::new(1, "username".to_string(), "Display name".to_string());
        assert!(account.can_launch());
    }

    #[test]
    fn restricted_accounts_cannot_launch() {
        let mut account = Account::new(1, "username".to_string(), "Display name".to_string());
        account.moderation = Some(ModerationInfo {
            reason: Some("restricted".to_string()),
            ..Default::default()
        });
        assert!(!account.can_launch());
    }

    #[test]
    fn log_level_profile_rules_match_build_mode() {
        if cfg!(debug_assertions) {
            assert!(LogLevel::Error.allowed_in_profile());
            assert!(LogLevel::Warn.allowed_in_profile());
            assert!(LogLevel::Info.allowed_in_profile());
            assert!(LogLevel::Debug.allowed_in_profile());
            assert!(LogLevel::Trace.allowed_in_profile());
        } else {
            assert!(LogLevel::Error.allowed_in_profile());
            assert!(LogLevel::Warn.allowed_in_profile());
            assert!(LogLevel::Info.allowed_in_profile());
            assert!(!LogLevel::Debug.allowed_in_profile());
            assert!(!LogLevel::Trace.allowed_in_profile());
        }
    }
}

/// Moderation / enforcement state on a Roblox account.
///
/// Populated by the periodic revalidation scan. `is_banned` reflects the
/// public `isBanned` flag from `users.roblox.com/v1/users/{userId}` (permanent
/// terminations). `reason` / `expires_at` are best-effort: scraped from the
/// `/notapproved` page when the account is signed in, so they may be missing
/// even when the account is moderated (Roblox UI changes, network errors,
/// etc.). `last_checked` lets the UI age-gate the warning if the scan failed.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModerationInfo {
    /// True if the public profile reports the account as banned (terminated).
    #[serde(default)]
    pub is_banned: bool,
    /// True while Roblox holds the account until someone verifies it by hand.
    #[serde(default)]
    pub is_locked: bool,
    /// Human-readable reason from the moderation page, if we could scrape it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// When the moderation expires (None = permanent, or unknown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    /// Timestamp of the last moderation check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_checked: Option<DateTime<Utc>>,
}

impl ModerationInfo {
    /// True when the account is currently restricted in some way (perma or temp).
    pub fn is_active(&self) -> bool {
        self.is_banned || self.is_locked || self.reason.is_some()
    }
}

/// Roblox user presence information.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct Presence {
    /// 0 = Offline, 1 = Online, 2 = InGame, 3 = InStudio
    pub user_presence_type: u8,
    /// Place ID the user is currently in (if in-game).
    pub place_id: Option<u64>,
    /// Job/server ID (if in-game).
    pub game_id: Option<String>,
    /// Human-readable status text from Roblox.
    pub last_location: String,
}

impl Presence {
    pub fn status_text(&self) -> &str {
        match self.user_presence_type {
            0 => "Offline",
            1 => "Online",
            2 => "In Game",
            3 => "In Studio",
            _ => "Unknown",
        }
    }

    pub fn is_online(&self) -> bool {
        self.user_presence_type > 0
    }
}

/// The persistent store of all accounts, serialized to disk as encrypted JSON.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AccountStore {
    pub accounts: Vec<Account>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<AccountTag>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountTag {
    /// Stable across renames so saved preset targets keep their meaning.
    pub id: String,
    pub name: String,
    #[serde(default = "default_tag_color")]
    pub color: [u8; 3],
}

pub fn default_tag_color() -> [u8; 3] {
    [107, 112, 128]
}

impl AccountStore {
    pub fn find_by_id(&self, user_id: u64) -> Option<&Account> {
        self.accounts.iter().find(|a| a.user_id == user_id)
    }

    pub fn find_by_id_mut(&mut self, user_id: u64) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.user_id == user_id)
    }

    pub fn remove_by_id(&mut self, user_id: u64) -> bool {
        let before = self.accounts.len();
        self.accounts.retain(|a| a.user_id != user_id);
        self.accounts.len() < before
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CpuLimitAction {
    #[default]
    Warn,
    Throttle,
    Kill,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MemoryLimitAction {
    #[default]
    Warn,
    Kill,
}

/// Global application configuration persisted to `config.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppConfig {
    /// Retain observed activity history across application restarts.
    #[serde(default)]
    pub session_history_persist: bool,
    /// Verbosity for selected tracing targets. Release builds cap this at Info.
    #[serde(default = "default_log_level")]
    pub log_level: LogLevel,
    #[serde(default = "default_log_targets")]
    pub log_targets: Vec<String>,
    /// Open RM on the accounts workspace after startup.
    #[serde(default = "default_true")]
    pub start_on_accounts: bool,
    /// Prefer icon-only action buttons when the available width is limited.
    #[serde(default = "default_true")]
    pub compact_actions: bool,
    /// Refresh account status immediately after the store is unlocked.
    #[serde(default)]
    pub refresh_on_startup: bool,
    /// Show the release update link in the top bar.
    #[serde(default = "default_true")]
    pub show_update_notifications: bool,
    /// Stable release the user chose to skip in the startup prompt.
    #[serde(default)]
    pub skipped_update_version: Option<String>,
    /// Keep the last selected account available after restarting RM.
    #[serde(default)]
    pub remember_selected_account: bool,
    /// Include verbose launch and attribution diagnostics in the log.
    #[serde(default)]
    pub verbose_launch_diagnostics: bool,
    /// Path to the encrypted accounts file.
    pub accounts_path: PathBuf,
    /// Whether to use Windows Credential Manager instead of file-based encryption.
    pub use_credential_manager: bool,
    /// Enable multi-instance mutex patching (risky — user opt-in).
    pub multi_instance_enabled: bool,
    /// Launch RM automatically when the current Windows user signs in.
    #[serde(default)]
    pub startup_with_windows: bool,
    /// Start hidden in the tray when Windows launches RM.
    #[serde(default)]
    pub start_minimised: bool,
    /// Automatically kill Roblox background tray processes (`--launch-to-tray`).
    /// Always active when multi-instance is enabled; can also be used standalone.
    #[serde(default)]
    pub kill_background_roblox: bool,
    /// Ask for confirmation before terminating every Roblox client.
    #[serde(default)]
    pub confirm_kill_all: bool,
    /// Start an account's client again after Roblox crashes.
    #[serde(default)]
    pub auto_relaunch_on_crash: bool,
    /// Start it again after Roblox is closed by something other than RM.
    #[serde(default)]
    pub auto_relaunch_on_close: bool,
    /// Seconds to wait before an automatic relaunch.
    #[serde(default = "default_relaunch_delay")]
    pub auto_relaunch_delay_secs: u32,
    /// Relaunches in a row before RM gives up on a client that keeps leaving.
    #[serde(default = "default_relaunch_attempts")]
    pub auto_relaunch_max_attempts: u32,
    /// The account pickers start with when nothing else has been chosen.
    #[serde(default)]
    pub primary_account_id: Option<u64>,
    /// Minimum seconds between successive account launches. Applied to both
    /// single launches (UI gates the click) and bulk launches (sleeps between
    /// iterations). 0 = no throttling. Roblox rate-limits aggressive launching
    /// from some IPs, so users on those IPs set this to a safe interval.
    #[serde(default)]
    pub launch_delay_secs: u32,
    /// Automatically launch a selected account when RM starts. Off by default: auto-start is an attack surface.
    #[serde(default)]
    pub auto_launch_on_startup: bool,
    /// Account ID to auto-launch when RM starts, if auto_launch_on_startup is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_launch_account_id: Option<u64>,
    /// Place to launch once after the account store unlocks at startup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_launch_place_id: Option<u64>,
    /// Custom command-line arguments passed to RobloxPlayerBeta.exe during launch.
    #[serde(default)]
    pub custom_game_args: String,
    /// Per-client CPU usage threshold. `None` disables CPU monitoring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roblox_cpu_limit_percent: Option<u32>,
    /// Per-client resident memory threshold in MiB. `None` disables memory monitoring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roblox_memory_limit_mb: Option<u64>,
    /// Action to take when a Roblox client exceeds its CPU threshold.
    #[serde(default)]
    pub roblox_cpu_limit_action: CpuLimitAction,
    /// Action to take when a Roblox client exceeds its memory threshold.
    #[serde(default)]
    pub roblox_memory_limit_action: MemoryLimitAction,
    /// Custom Roblox player install path override.
    pub roblox_player_path: Option<PathBuf>,
    /// Per-account Roblox player install path overrides, stored in plain config.
    #[serde(default)]
    pub custom_player_paths: HashMap<u64, PathBuf>,
    /// Roblox fast flags (feature toggles) written to ClientSettings before launch.
    #[serde(default)]
    pub roblox_fast_flags: HashMap<String, String>,
    /// Saved window dimensions.
    pub window_width: f32,
    pub window_height: f32,
    /// Per-group color/tag metadata.
    #[serde(default)]
    pub groups: HashMap<String, GroupMeta>,
    /// Saved favorite places for quick launching.
    #[serde(default)]
    pub favorite_places: Vec<FavoritePlace>,
    /// Enable the selected privacy cleanup before launches.
    #[serde(default = "default_true")]
    pub privacy_mode: bool,
    /// Clear RobloxCookies.dat when privacy cleanup is enabled.
    #[serde(default = "default_true")]
    pub privacy_clean_cookies: bool,
    /// Clear Roblox LocalStorage before launches when selected.
    #[serde(default)]
    pub privacy_clean_local_storage: bool,
    /// Clear user-state directories under the Roblox profile when selected.
    #[serde(default)]
    pub privacy_clean_full_profile: bool,
    /// Apply the selected privacy cleanup when RM exits, if no Roblox client is running.
    #[serde(default)]
    pub privacy_clean_on_exit: bool,
    /// Clear the Windows clipboard after a successful launch to prevent join history from lingering.
    #[serde(default)]
    pub privacy_clear_clipboard: bool,
    /// Rotate the active adapter before the first launch in each RM session.
    #[serde(default)]
    pub mac_rotation_enabled: bool,
    /// Preserve the machine's current adapter OUI when rotating its MAC.
    #[serde(default = "default_true")]
    pub mac_preserve_oui: bool,
    /// Alternate well-known OUI used when `mac_preserve_oui` is disabled.
    #[serde(default = "default_mac_oui")]
    pub mac_alternate_oui: String,
    /// Automatically arrange Roblox windows in a grid after launching.
    #[serde(default)]
    pub auto_arrange_windows: bool,
    /// Target monitor for window tiling.
    #[serde(default)]
    pub tiling_target_monitor: MonitorTarget,
    /// Layout mode for window tiling.
    #[serde(default)]
    pub tiling_layout_mode: TilingLayoutMode,
    /// Custom column count when using fixed columns or custom grid.
    #[serde(default = "default_custom_cols")]
    pub tiling_custom_cols: u32,
    /// Custom row count when using fixed rows or custom grid.
    #[serde(default = "default_custom_rows")]
    pub tiling_custom_rows: u32,
    /// Padding/margin in pixels between tiled windows.
    #[serde(default)]
    pub tiling_padding: u32,
    /// Rename each attributed Roblox window after its account, so tiled clients
    /// are tellable apart. Off by default: it is the only feature that writes to
    /// a Roblox window rather than only reading or moving it, and Hyperion's
    /// tolerance for that is not something we can promise. It also changes what
    /// title-based capture (OBS game capture, for one) will match.
    #[serde(default)]
    pub rename_roblox_windows: bool,
    /// Replace usernames/display names with generic "Account 1", "Account 2", etc.
    #[serde(default)]
    pub anonymize_names: bool,
    /// Request Windows capture exclusion for RM's main window.
    #[serde(default)]
    pub hide_from_screen_capture: bool,
    /// Last version the user has seen — used to detect first launch after update.
    #[serde(default)]
    pub last_seen_version: Option<String>,
    /// Persisted sidebar sort mode: "Custom", "Name", or "Status".
    #[serde(default = "default_sort_mode")]
    pub sort_mode: String,
    /// Persisted direction for sortable sidebar modes: "Ascending" or "Descending".
    #[serde(default = "default_sort_direction")]
    pub sort_direction: String,
    /// Saved private servers for quick launching.
    #[serde(default)]
    pub private_servers: Vec<PrivateServer>,
    /// Show the Asset Manager tab. Off by default: uploading creates permanent,
    /// publicly moderated assets under a real account, which most users of this
    /// app never need.
    #[serde(default)]
    pub developer_options: bool,
    /// Show the Utility tab. The Assets view inside it is separately controlled
    /// by `developer_options`.
    #[serde(default)]
    pub utility_enabled: bool,
    /// Show the Advanced Options menu in the navigation rail. On by default
    /// because it holds Session history and Join user.
    #[serde(default = "default_true")]
    pub tools_menu_enabled: bool,
    /// Whether the one-time "stop asking for a password on this PC?" prompt has
    /// been shown. Set once the user answers either way, so declining is
    /// remembered and the prompt never nags. Defaults to false, which is
    /// correct for users upgrading from a release that predates it.
    #[serde(default)]
    pub offered_passwordless: bool,
    /// Discord webhook URL for notifications on launches and moderation events.
    /// Must match the pattern: https://discord.com/api/webhooks/{id}/{token}
    /// Stored encrypted; never logged in plaintext.
    #[serde(default, skip_serializing)]
    pub discord_webhook_url: String,
}

/// Filesystem cleanup selections used for a privacy-protected launch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl LogLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warn => "Warn",
            Self::Info => "Info",
            Self::Debug => "Debug",
            Self::Trace => "Trace",
        }
    }

    pub fn filter_string(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }

    pub fn allowed_in_profile(self) -> bool {
        if cfg!(debug_assertions) {
            matches!(
                self,
                Self::Error | Self::Warn | Self::Info | Self::Debug | Self::Trace
            )
        } else {
            matches!(self, Self::Error | Self::Warn | Self::Info)
        }
    }

    pub fn clamp_for_profile(self) -> Self {
        if self.allowed_in_profile() {
            self
        } else {
            Self::Info
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrivacyCleanupOptions {
    pub cookies: bool,
    pub local_storage: bool,
    pub full_profile: bool,
}

impl PrivacyCleanupOptions {
    pub fn is_empty(self) -> bool {
        !self.cookies && !self.local_storage && !self.full_profile
    }
}

/// Target monitor(s) for window arrangement / tiling.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum MonitorTarget {
    /// Tile on the primary monitor only (default).
    #[default]
    Primary,
    /// Distribute and tile windows across all detected monitors.
    All,
    /// Tile on a specific monitor index (0-indexed).
    Index(usize),
}

/// Layout mode for tiling Roblox client windows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum TilingLayoutMode {
    /// Auto grid (1 -> 1x1, 2 -> 1x2, 3 -> 2 top + 1 bottom centered, 4 -> 2x2, etc.).
    #[default]
    Auto,
    /// Fixed number of columns (rows computed automatically to fit count).
    FixedColumns(u32),
    /// Fixed number of rows (columns computed automatically to fit count).
    FixedRows(u32),
    /// Explicit grid dimensions (Columns x Rows).
    CustomGrid { cols: u32, rows: u32 },
    /// Side-by-side single row (1xN).
    SideBySide,
    /// Stacked single column (Nx1).
    Stacked,
}

/// Information about a connected display monitor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorGeometry {
    pub index: usize,
    pub name: String,
    pub is_primary: bool,
    pub total_x: i32,
    pub total_y: i32,
    pub total_w: i32,
    pub total_h: i32,
    pub work_x: i32,
    pub work_y: i32,
    pub work_w: i32,
    pub work_h: i32,
}

/// A target rectangle for a window placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// User options for window arrangement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TilingOptions {
    pub target_monitor: MonitorTarget,
    pub layout_mode: TilingLayoutMode,
    pub custom_cols: u32,
    pub custom_rows: u32,
    pub padding: u32,
}

impl Default for TilingOptions {
    fn default() -> Self {
        Self {
            target_monitor: MonitorTarget::Primary,
            layout_mode: TilingLayoutMode::Auto,
            custom_cols: 2,
            custom_rows: 2,
            padding: 0,
        }
    }
}

fn default_custom_cols() -> u32 {
    2
}

fn default_custom_rows() -> u32 {
    2
}

fn default_sort_mode() -> String {
    "Custom".to_string()
}

fn default_sort_direction() -> String {
    "Ascending".to_string()
}

fn default_true() -> bool {
    true
}

fn default_log_level() -> LogLevel {
    if cfg!(debug_assertions) {
        LogLevel::Debug
    } else {
        LogLevel::Info
    }
}

pub fn default_log_targets() -> Vec<String> {
    vec!["ram_core".into(), "rm_tauri".into()]
}

fn default_mac_oui() -> String {
    "00:1B:21".to_string()
}

fn default_sort_order() -> u32 {
    u32::MAX
}

impl Default for AppConfig {
    fn default() -> Self {
        let data_dir = std::env::var("APPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from("."));
        Self {
            log_level: default_log_level(),
            log_targets: default_log_targets(),
            session_history_persist: false,
            accounts_path: data_dir.join("RM").join("accounts.dat"),
            start_on_accounts: true,
            compact_actions: true,
            refresh_on_startup: false,
            show_update_notifications: true,
            skipped_update_version: None,
            remember_selected_account: false,
            verbose_launch_diagnostics: false,
            use_credential_manager: false,
            multi_instance_enabled: false,
            startup_with_windows: false,
            start_minimised: false,
            kill_background_roblox: false,
            confirm_kill_all: true,
            auto_relaunch_on_crash: false,
            auto_relaunch_on_close: false,
            auto_relaunch_delay_secs: default_relaunch_delay(),
            auto_relaunch_max_attempts: default_relaunch_attempts(),
            primary_account_id: None,
            launch_delay_secs: 0,
            auto_launch_on_startup: false,
            auto_launch_account_id: None,
            auto_launch_place_id: None,
            custom_game_args: String::new(),
            roblox_cpu_limit_percent: None,
            roblox_memory_limit_mb: None,
            roblox_cpu_limit_action: CpuLimitAction::Warn,
            roblox_memory_limit_action: MemoryLimitAction::Warn,
            roblox_player_path: None,
            custom_player_paths: HashMap::new(),
            roblox_fast_flags: HashMap::new(),
            window_width: 1280.0,
            window_height: 720.0,
            groups: HashMap::new(),
            favorite_places: Vec::new(),
            privacy_mode: true,
            privacy_clean_cookies: true,
            privacy_clean_local_storage: false,
            privacy_clean_full_profile: false,
            privacy_clean_on_exit: false,
            privacy_clear_clipboard: false,
            mac_rotation_enabled: false,
            mac_preserve_oui: true,
            mac_alternate_oui: default_mac_oui(),
            auto_arrange_windows: false,
            tiling_target_monitor: MonitorTarget::Primary,
            tiling_layout_mode: TilingLayoutMode::Auto,
            tiling_custom_cols: 2,
            tiling_custom_rows: 2,
            tiling_padding: 0,
            rename_roblox_windows: false,
            anonymize_names: false,
            hide_from_screen_capture: false,
            last_seen_version: None,
            sort_mode: "Custom".to_string(),
            sort_direction: "Ascending".to_string(),
            private_servers: Vec::new(),
            developer_options: false,
            utility_enabled: false,
            tools_menu_enabled: true,
            // A fresh install is passwordless from the start, so there is
            // nothing to offer to switch away from.
            offered_passwordless: true,
            discord_webhook_url: String::new(),
        }
    }
}

impl AppConfig {
    pub fn privacy_cleanup_options(&self) -> PrivacyCleanupOptions {
        if !self.privacy_mode {
            return PrivacyCleanupOptions::default();
        }
        PrivacyCleanupOptions {
            cookies: self.privacy_clean_cookies,
            local_storage: self.privacy_clean_local_storage,
            full_profile: self.privacy_clean_full_profile,
        }
    }
    /// Retrieve the current tiling options configuration.
    pub fn tiling_options(&self) -> TilingOptions {
        TilingOptions {
            target_monitor: self.tiling_target_monitor.clone(),
            layout_mode: self.tiling_layout_mode.clone(),
            custom_cols: self.tiling_custom_cols,
            custom_rows: self.tiling_custom_rows,
            padding: self.tiling_padding,
        }
    }

    /// Load from a JSON file. An unreadable file is set aside and its backup
    /// restored; defaults are used only when neither can be read.
    pub fn load(path: &std::path::Path) -> Self {
        match std::fs::read(path) {
            Ok(bytes) => match Self::parse(&bytes) {
                Ok(config) => {
                    tracing::debug!(path = %path.display(), "loaded application configuration");
                    config
                }
                Err(e) => {
                    tracing::warn!(path = %path.display(), error = %e, "failed to parse config JSON");
                    Self::recover(path, &bytes)
                }
            },
            Err(e) => {
                tracing::debug!(path = %path.display(), error = %e, "config file not readable; using defaults");
                Self::default()
            }
        }
    }

    fn parse(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let mut config = serde_json::from_slice::<Self>(bytes)?;
        config.log_level = config.log_level.clamp_for_profile();
        Ok(config)
    }

    fn recover(path: &std::path::Path, invalid: &[u8]) -> Self {
        // keep the unreadable file before any later save can rotate it away
        let mut preserved = path.as_os_str().to_owned();
        preserved.push(format!(".invalid-{}", Utc::now().timestamp_millis()));
        let is_preserved =
            crate::storage::atomic_swap(std::path::Path::new(&preserved), invalid).is_ok();

        let backup = std::fs::read(crate::storage::backup_path(path))
            .ok()
            .and_then(|bytes| Self::parse(&bytes).ok().map(|config| (config, bytes)));
        let Some((config, bytes)) = backup else {
            tracing::warn!("no readable configuration backup; using defaults");
            return Self::default();
        };
        if is_preserved && crate::storage::atomic_swap(path, &bytes).is_err() {
            tracing::warn!("configuration backup could not be restored to disk");
        }
        tracing::warn!("recovered configuration from its backup");
        config
    }

    /// Persist to a JSON file via an atomic write (temp + fsync + rename) so a
    /// concurrent read or a crash never sees a half-written config.
    pub fn save(&self, path: &std::path::Path) -> Result<(), crate::CoreError> {
        let json = serde_json::to_string_pretty(self)?;
        crate::storage::atomic_write(path, json.as_bytes())?;
        tracing::debug!(path = %path.display(), "persisted application configuration");
        Ok(())
    }
}

/// Optional metadata for account groupings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupMeta {
    pub color: [u8; 3],
    pub description: String,
    /// Manual sort position for group ordering. `u32::MAX` = not yet positioned.
    #[serde(default = "default_sort_order")]
    pub sort_order: u32,
}

/// A saved favorite place for quick launching.
///
/// Superseded by [`LaunchPreset`] (stored as standalone JSON files under
/// `presets/`). Kept on `AppConfig` only for backwards-compat migration on
/// first launch after upgrade; new code should use `LaunchPreset`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoritePlace {
    pub name: String,
    pub place_id: u64,
}

/// A user-defined launch preset — name + Place ID + optional launch details.
/// Persisted as individual JSON files under `<data_dir>/presets/<slug>.json`
/// so users can hand-edit, share, or back them up directly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LaunchPreset {
    pub name: String,
    pub place_id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tag_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub privacy_mode: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multi_instance_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_arrange_windows: Option<bool>,
}

/// A saved private server for quick launching.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrivateServer {
    /// User-assigned name for this private server.
    pub name: String,
    /// The Roblox place ID.
    pub place_id: u64,
    /// The universe (experience) ID — used to resolve game name and icon without auth.
    #[serde(default)]
    pub universe_id: Option<u64>,
    /// The private server link code (from the URL parameter `privateServerLinkCode`).
    pub link_code: String,
    /// The UUID access code needed for launching (scraped from game page).
    #[serde(default)]
    pub access_code: String,
    /// Resolved place name from Roblox API (cached).
    #[serde(default)]
    pub place_name: String,
}
