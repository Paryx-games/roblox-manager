#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(rm_demo, not(debug_assertions)))]
compile_error!("Demo mode is only available in debug builds");

#[cfg(debug_assertions)]
mod demo;
mod dry_run;

mod account_export;
mod accounts;
mod asset_manager;
mod background;
mod benchmark;
mod client_settings;
mod community;
mod crash;
mod diagnostics;
mod discord;
mod friends;
mod history;
mod instances;
mod join_user;
mod launcher;
mod lifecycle;
mod login;
mod page_visibility;
mod private_servers;
mod roblox_settings;
mod startup_actions;
mod state;
mod tray;
mod updates;
mod watchdog;
mod webview_recovery;

#[allow(dead_code)]
mod browser_login;

mod startup;

use base64::Engine;
use ram_core::api::{parse_private_server_url, ParsedPrivateServerUrl};
use ram_core::cookie_storage;
use ram_core::crypto;
use ram_core::group_api;
use ram_core::models::{
    Account, AccountStore, AppConfig, GroupMeta, LaunchPreset, LogLevel, MonitorGeometry,
    MonitorTarget, Presence, PrivateServer, TilingLayoutMode, TilingOptions,
};
use ram_core::{api, assets_api, auth::RobloxClient, process};
use serde::{Deserialize, Serialize};
use state::AppState;
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use tracing_subscriber::fmt::writer::{MakeWriter, MakeWriterExt};
use tracing_subscriber::EnvFilter;

const LOG_FILES_KEPT: usize = 7;

fn log_appender(data_dir: &Path) -> Option<tracing_appender::rolling::RollingFileAppender> {
    tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("rm")
        .filename_suffix("log")
        .max_log_files(LOG_FILES_KEPT)
        .build(data_dir)
        .ok()
}

struct Scrubbed<M>(M);

struct ColoredConsole<M> {
    inner: M,
    enabled: bool,
}

struct LevelColorWriter<W> {
    inner: W,
    level: tracing::Level,
    enabled: bool,
}

impl<'a, M: MakeWriter<'a>> MakeWriter<'a> for ColoredConsole<M> {
    type Writer = LevelColorWriter<M::Writer>;

    fn make_writer(&'a self) -> Self::Writer {
        LevelColorWriter {
            inner: self.inner.make_writer(),
            level: tracing::Level::INFO,
            enabled: self.enabled,
        }
    }

    fn make_writer_for(&'a self, metadata: &tracing::Metadata<'_>) -> Self::Writer {
        LevelColorWriter {
            inner: self.inner.make_writer_for(metadata),
            level: *metadata.level(),
            enabled: self.enabled,
        }
    }
}

impl<W: Write> Write for LevelColorWriter<W> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if !self.enabled {
            return self.inner.write(data);
        }
        let text = String::from_utf8_lossy(data);
        let level = self.level.as_str();
        let Some(position) = text.find(level) else {
            return self.inner.write(data);
        };
        let color = match self.level {
            tracing::Level::ERROR => "\x1b[31m",
            tracing::Level::WARN => "\x1b[33m",
            tracing::Level::INFO => "\x1b[32m",
            tracing::Level::DEBUG => "\x1b[36m",
            tracing::Level::TRACE => "\x1b[35m",
        };
        // add color only after the shared scrubbing writer has removed secrets
        self.inner.write_all(text[..position].as_bytes())?;
        self.inner.write_all(color.as_bytes())?;
        self.inner.write_all(level.as_bytes())?;
        self.inner.write_all(b"\x1b[0m")?;
        self.inner
            .write_all(text[position + level.len()..].as_bytes())?;
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

#[tauri::command]
fn logging_targets() -> Vec<String> {
    include_str!("../../../Cargo.lock")
        .lines()
        .filter_map(|line| {
            line.strip_prefix("name = \"")
                .and_then(|value| value.strip_suffix('"'))
        })
        .map(|name| name.replace('-', "_"))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn target_filter(level: LogLevel, targets: &[String], override_filter: Option<&str>) -> EnvFilter {
    let available = logging_targets();
    let directives = std::iter::once("warn".to_string())
        .chain(
            targets
                .iter()
                .filter(|target| available.contains(target))
                .map(|target| format!("{target}={}", level.clamp_for_profile().filter_string())),
        )
        .collect::<Vec<_>>()
        .join(",");
    override_filter
        .and_then(|value| EnvFilter::try_new(value).ok())
        .unwrap_or_else(|| EnvFilter::new(directives))
}

impl<'a, M: MakeWriter<'a>> MakeWriter<'a> for Scrubbed<M> {
    type Writer = ScrubbingWriter<M::Writer>;

    fn make_writer(&'a self) -> Self::Writer {
        ScrubbingWriter::new(self.0.make_writer())
    }

    fn make_writer_for(&'a self, metadata: &tracing::Metadata<'_>) -> Self::Writer {
        ScrubbingWriter::new(self.0.make_writer_for(metadata))
    }
}

struct ScrubbingWriter<W: Write> {
    inner: W,
    buffer: Vec<u8>,
}

impl<W: Write> ScrubbingWriter<W> {
    fn new(inner: W) -> Self {
        Self {
            inner,
            buffer: Vec::new(),
        }
    }
}

impl<W: Write> Write for ScrubbingWriter<W> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.buffer.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&self.buffer);
        self.inner
            .write_all(ram_core::redact::scrub(&text).as_bytes())?;
        self.buffer.clear();
        self.inner.flush()
    }
}

impl<W: Write> Drop for ScrubbingWriter<W> {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

fn init_logging(level: LogLevel, targets: &[String]) {
    let override_filter = std::env::var("RUST_LOG").ok();
    let filter = || target_filter(level, targets, override_filter.as_deref());
    let color_enabled = std::env::var_os("NO_COLOR").is_none()
        && std::env::var("FORCE_COLOR").map_or(cfg!(debug_assertions), |value| value != "0");
    let console = || ColoredConsole {
        inner: std::io::stderr,
        enabled: color_enabled,
    };
    let data_dir = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("RM");

    if !ram_core::storage::is_dry_run() && std::fs::create_dir_all(&data_dir).is_ok() {
        if let Some(appender) = log_appender(&data_dir) {
            let subscriber = tracing_subscriber::fmt()
                .with_env_filter(filter())
                .with_target(true)
                .with_ansi(false);
            if cfg!(debug_assertions) {
                subscriber
                    .with_writer(Scrubbed(appender.and(console())))
                    .init();
            } else {
                subscriber.with_writer(Scrubbed(appender)).init();
            }
            return;
        }
    }

    tracing_subscriber::fmt()
        .with_env_filter(filter())
        .with_target(true)
        .with_ansi(false)
        .with_writer(Scrubbed(console()))
        .init();
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountSummary {
    user_id: u64,
    credential_revision: u64,
    label: String,
    username: String,
    display_name: String,
    alias: String,
    group: String,
    tag_ids: Vec<String>,
    avatar_url: String,
    is_pinned: bool,
    is_disabled: bool,
    is_primary: bool,
    sort_order: u32,
    cookie_expired: bool,
    moderation_active: bool,
    moderation_banned: bool,
    moderation_locked: bool,
    moderation_reason: Option<String>,
    moderation_expires_at: Option<String>,
    player_path: Option<String>,
    created_at: Option<String>,
    presence: &'static str,
    presence_text: String,
    presence_location: String,
    can_launch: bool,
    last_activity: Option<String>,
    last_used: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct StoreStatus {
    exists: bool,
    unlocked: bool,
    needs_password: bool,
    legacy: bool,
    account_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InventoryItem {
    asset_id: u64,
    name: String,
    asset_type: String,
    icon_url: Option<String>,
    price_robux: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InventorySnapshot {
    items: Vec<InventoryItem>,
    cached: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InventoryBrowserTarget {
    user_id: u64,
    asset_id: u64,
}

fn inventory_browser_destination(
    target: &InventoryBrowserTarget,
) -> Result<(String, String), String> {
    if target.user_id == 0 || target.asset_id == 0 {
        return Err("Select a valid account and marketplace item".to_string());
    }
    Ok((
        format!(
            "inventory-marketplace-{}-{}",
            target.user_id, target.asset_id
        ),
        format!("https://www.roblox.com/catalog/{}", target.asset_id),
    ))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionSearchResult {
    user_id: u64,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PresenceUpdate {
    user_id: u64,
    presence: &'static str,
    presence_text: String,
    location: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountGroupSummary {
    name: String,
    color: [u8; 3],
    sort_order: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PrivateServerSummary {
    index: usize,
    name: String,
    place_id: u64,
    place_name: String,
    icon_url: String,
    url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LaunchPresetSummary {
    index: usize,
    name: String,
    place_id: u64,
    icon_url: String,
    job_id: Option<String>,
    data: Option<String>,
    #[serde(default)]
    tag_ids: Vec<String>,
    #[serde(default)]
    privacy_mode: Option<bool>,
    #[serde(default)]
    multi_instance_enabled: Option<bool>,
    #[serde(default)]
    auto_arrange_windows: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsUpdate {
    use_credential_manager: bool,
    refresh_on_startup: bool,
    auto_launch_on_startup: bool,
    start_minimised: bool,
    auto_launch_account_id: Option<u64>,
    #[serde(default)]
    auto_launch_place_id: Option<u64>,
    multi_instance_enabled: bool,
    kill_background_roblox: bool,
    confirm_kill_all: bool,
    auto_relaunch_on_crash: bool,
    auto_relaunch_on_close: bool,
    auto_relaunch_delay_secs: u32,
    auto_relaunch_max_attempts: u32,
    launch_delay_secs: u32,
    custom_game_args: String,
    roblox_player_path: Option<String>,
    roblox_fast_flags: std::collections::HashMap<String, String>,
    privacy_mode: bool,
    privacy_clean_cookies: bool,
    privacy_clean_local_storage: bool,
    privacy_clean_full_profile: bool,
    privacy_clean_on_exit: bool,
    privacy_clear_clipboard: bool,
    mac_rotation_enabled: bool,
    mac_preserve_oui: bool,
    mac_alternate_oui: String,
    auto_arrange_windows: bool,
    tiling_target_monitor: MonitorTarget,
    tiling_layout_mode: TilingLayoutMode,
    tiling_custom_cols: u32,
    tiling_custom_rows: u32,
    tiling_padding: u32,
    rename_roblox_windows: bool,
    anonymize_names: bool,
    #[serde(default)]
    hide_from_screen_capture: bool,
    developer_options: bool,
    #[serde(default)]
    page_visibility: page_visibility::PageVisibility,
    utility_enabled: bool,
    tools_menu_enabled: bool,
    log_level: LogLevel,
    log_targets: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsConfig {
    session_history_persist: bool,
    use_credential_manager: bool,
    startup_with_windows: bool,
    refresh_on_startup: bool,
    auto_launch_on_startup: bool,
    start_minimised: bool,
    auto_launch_account_id: Option<u64>,
    #[serde(default)]
    auto_launch_place_id: Option<u64>,
    multi_instance_enabled: bool,
    kill_background_roblox: bool,
    confirm_kill_all: bool,
    auto_relaunch_on_crash: bool,
    auto_relaunch_on_close: bool,
    auto_relaunch_delay_secs: u32,
    auto_relaunch_max_attempts: u32,
    launch_delay_secs: u32,
    custom_game_args: String,
    roblox_player_path: Option<String>,
    roblox_fast_flags: std::collections::HashMap<String, String>,
    privacy_mode: bool,
    privacy_clean_cookies: bool,
    privacy_clean_local_storage: bool,
    privacy_clean_full_profile: bool,
    privacy_clean_on_exit: bool,
    privacy_clear_clipboard: bool,
    mac_rotation_enabled: bool,
    mac_preserve_oui: bool,
    mac_alternate_oui: String,
    auto_arrange_windows: bool,
    tiling_target_monitor: MonitorTarget,
    tiling_layout_mode: TilingLayoutMode,
    tiling_custom_cols: u32,
    tiling_custom_rows: u32,
    tiling_padding: u32,
    rename_roblox_windows: bool,
    anonymize_names: bool,
    hide_from_screen_capture: bool,
    developer_options: bool,
    #[serde(default)]
    page_visibility: page_visibility::PageVisibility,
    utility_enabled: bool,
    tools_menu_enabled: bool,
    log_level: LogLevel,
    log_targets: Vec<String>,
}

impl SettingsConfig {
    fn from_config(config: &AppConfig) -> Self {
        Self {
            use_credential_manager: config.use_credential_manager,
            session_history_persist: config.session_history_persist,
            startup_with_windows: config.startup_with_windows,
            refresh_on_startup: config.refresh_on_startup,
            auto_launch_on_startup: config.auto_launch_on_startup,
            start_minimised: config.start_minimised,
            auto_launch_account_id: config.auto_launch_account_id,
            auto_launch_place_id: config.auto_launch_place_id,
            multi_instance_enabled: config.multi_instance_enabled,
            kill_background_roblox: config.kill_background_roblox,
            confirm_kill_all: config.confirm_kill_all,
            auto_relaunch_on_crash: config.auto_relaunch_on_crash,
            auto_relaunch_on_close: config.auto_relaunch_on_close,
            auto_relaunch_delay_secs: config.auto_relaunch_delay_secs,
            auto_relaunch_max_attempts: config.auto_relaunch_max_attempts,
            launch_delay_secs: config.launch_delay_secs,
            custom_game_args: config.custom_game_args.clone(),
            roblox_player_path: config
                .roblox_player_path
                .as_ref()
                .map(|path| path.display().to_string()),
            roblox_fast_flags: config.roblox_fast_flags.clone(),
            privacy_mode: config.privacy_mode,
            privacy_clean_cookies: config.privacy_clean_cookies,
            privacy_clean_local_storage: config.privacy_clean_local_storage,
            privacy_clean_full_profile: config.privacy_clean_full_profile,
            privacy_clean_on_exit: config.privacy_clean_on_exit,
            privacy_clear_clipboard: config.privacy_clear_clipboard,
            mac_rotation_enabled: config.mac_rotation_enabled,
            mac_preserve_oui: config.mac_preserve_oui,
            mac_alternate_oui: config.mac_alternate_oui.clone(),
            auto_arrange_windows: config.auto_arrange_windows,
            tiling_target_monitor: config.tiling_target_monitor.clone(),
            tiling_layout_mode: config.tiling_layout_mode.clone(),
            tiling_custom_cols: config.tiling_custom_cols,
            tiling_custom_rows: config.tiling_custom_rows,
            tiling_padding: config.tiling_padding,
            rename_roblox_windows: config.rename_roblox_windows,
            anonymize_names: config.anonymize_names,
            hide_from_screen_capture: config.hide_from_screen_capture,
            developer_options: config.developer_options,
            page_visibility: page_visibility::PageVisibility::default(),
            utility_enabled: config.utility_enabled,
            tools_menu_enabled: config.tools_menu_enabled,
            log_level: config.log_level,
            log_targets: config.log_targets.clone(),
        }
    }
}

impl SettingsUpdate {
    fn apply_to_config(self, config: &mut AppConfig) -> Result<(), String> {
        ram_core::launch_options::parse_arguments(&self.custom_game_args).map_err(|_| {
            "Custom arguments have invalid quoting or reserved launch parameters".to_string()
        })?;
        ram_core::launch_options::validate_fast_flags(&self.roblox_fast_flags)
            .map_err(|_| "Fast flags must have valid names and values".to_string())?;
        if self
            .roblox_player_path
            .as_deref()
            .is_some_and(|path| path.chars().count() > 32768 || path.contains('\0'))
        {
            return Err(
                "Roblox player path is too long or contains an invalid character".to_string(),
            );
        }
        if self.launch_delay_secs > 300 {
            return Err("Launch delay must be between 0 and 300 seconds".to_string());
        }
        if !(5..=300).contains(&self.auto_relaunch_delay_secs) {
            return Err("Relaunch delay must be between 5 and 300 seconds".to_string());
        }
        if !(1..=10).contains(&self.auto_relaunch_max_attempts) {
            return Err("Relaunch attempts must be between 1 and 10".to_string());
        }
        if self.tiling_custom_cols == 0 || self.tiling_custom_cols > 12 {
            return Err("Tiling columns must be between 1 and 12".to_string());
        }
        if self.tiling_custom_rows == 0 || self.tiling_custom_rows > 12 {
            return Err("Tiling rows must be between 1 and 12".to_string());
        }
        if self.tiling_padding > 50 {
            return Err("Window padding must be between 0 and 50 pixels".to_string());
        }
        let known_targets = logging_targets();
        if self.log_targets.len() > known_targets.len()
            || self
                .log_targets
                .iter()
                .any(|target| !known_targets.contains(target))
        {
            return Err("Choose logging targets from the available crates".into());
        }
        if !self.log_level.allowed_in_profile() {
            return Err("That log level is unavailable in this build".to_string());
        }
        if !valid_mac_oui(&self.mac_alternate_oui) {
            return Err("Alternate OUI must use the format 00:1B:21".to_string());
        }

        if self.auto_launch_on_startup
            && (self.auto_launch_account_id.is_none_or(|id| id == 0)
                || self.auto_launch_place_id.is_none_or(|id| id == 0))
        {
            return Err("Choose a nonzero Account ID and Place ID for startup launch".into());
        }
        config.use_credential_manager = self.use_credential_manager;
        config.refresh_on_startup = self.refresh_on_startup;
        config.auto_launch_on_startup = self.auto_launch_on_startup;
        config.start_minimised = self.start_minimised;
        config.auto_launch_account_id = self.auto_launch_account_id;
        config.auto_launch_place_id = self.auto_launch_place_id;
        config.multi_instance_enabled = self.multi_instance_enabled;
        config.kill_background_roblox = self.kill_background_roblox;
        config.confirm_kill_all = self.confirm_kill_all;
        config.auto_relaunch_on_crash = self.auto_relaunch_on_crash;
        config.auto_relaunch_on_close = self.auto_relaunch_on_close;
        config.auto_relaunch_delay_secs = self.auto_relaunch_delay_secs;
        config.auto_relaunch_max_attempts = self.auto_relaunch_max_attempts;
        config.launch_delay_secs = self.launch_delay_secs;
        config.custom_game_args = self.custom_game_args;
        config.roblox_fast_flags = self.roblox_fast_flags;
        config.roblox_player_path = self
            .roblox_player_path
            .filter(|path| !path.trim().is_empty())
            .map(std::path::PathBuf::from);
        config.privacy_mode = self.privacy_mode;
        config.privacy_clean_cookies = self.privacy_clean_cookies;
        config.privacy_clean_local_storage = self.privacy_clean_local_storage;
        config.privacy_clean_full_profile = self.privacy_clean_full_profile;
        config.privacy_clean_on_exit = self.privacy_clean_on_exit;
        config.privacy_clear_clipboard = self.privacy_clear_clipboard;
        config.mac_rotation_enabled = self.mac_rotation_enabled;
        config.mac_preserve_oui = self.mac_preserve_oui;
        config.mac_alternate_oui = self.mac_alternate_oui;
        config.auto_arrange_windows = self.auto_arrange_windows;
        config.tiling_target_monitor = self.tiling_target_monitor;
        config.tiling_layout_mode = self.tiling_layout_mode;
        config.tiling_custom_cols = self.tiling_custom_cols;
        config.tiling_custom_rows = self.tiling_custom_rows;
        config.tiling_padding = self.tiling_padding;
        config.rename_roblox_windows = self.rename_roblox_windows;
        config.anonymize_names = self.anonymize_names;
        config.hide_from_screen_capture = self.hide_from_screen_capture;
        config.developer_options = self.developer_options;
        config.utility_enabled = self.utility_enabled;
        config.tools_menu_enabled = self.tools_menu_enabled;
        config.log_level = self.log_level;
        config.log_targets = self.log_targets;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsInfoCard {
    kind: String,
    text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsSnapshot {
    config: SettingsConfig,
    app_version: &'static str,
    system_architecture: &'static str,
    monitors: Vec<MonitorGeometry>,
    has_password: bool,
    has_discord_webhook: bool,
    roblox_running: bool,
    startup_registered: Option<bool>,
    info_cards: std::collections::HashMap<String, SettingsInfoCard>,
    diagnostics: diagnostics::Diagnostics,
}

#[derive(Debug, Deserialize)]
struct RawSettingsInfoCard {
    #[serde(rename = "type")]
    kind: String,
    text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GroupSearchResultDto {
    id: u64,
    name: String,
    description: String,
    member_count: u64,
    has_verified_badge: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GroupPosterDto {
    username: String,
    display_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GroupShoutDto {
    body: String,
    created: Option<String>,
    poster: Option<GroupPosterDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GroupOwnerDto {
    id: u64,
    username: String,
    display_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GroupInfoDto {
    id: u64,
    name: String,
    description: String,
    member_count: u64,
    public_entry_allowed: bool,
    has_verified_badge: bool,
    has_social_modules: bool,
    community_tier: Option<u8>,
    created: Option<String>,
    shout: Option<GroupShoutDto>,
    owner: Option<GroupOwnerDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GroupMembershipDto {
    user_id: u64,
    joined: bool,
    role_name: Option<String>,
    role_rank: u16,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GroupWorkspaceDto {
    group: GroupInfoDto,
    icon_data_url: Option<String>,
    memberships: Vec<GroupMembershipDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GroupMembershipResultDto {
    user_id: u64,
    join: bool,
    ok: bool,
    challenge: bool,
    message: Option<String>,
}

fn private_server_summary(
    index: usize,
    server: &PrivateServer,
    icon_url: String,
) -> PrivateServerSummary {
    PrivateServerSummary {
        index,
        name: server.name.clone(),
        place_id: server.place_id,
        place_name: server.place_name.clone(),
        icon_url,
        url: private_servers::bookmark_url(server.place_id, &server.link_code),
    }
}

fn group_poster_dto(poster: &group_api::GroupPoster) -> GroupPosterDto {
    GroupPosterDto {
        username: poster.username.clone(),
        display_name: poster.display_name.clone(),
    }
}

fn group_info_dto(group: &group_api::GroupInfo) -> GroupInfoDto {
    GroupInfoDto {
        id: group.id,
        name: group.name.clone(),
        description: group.description.clone(),
        member_count: group.member_count,
        public_entry_allowed: group.public_entry_allowed,
        has_verified_badge: group.has_verified_badge,
        has_social_modules: group.has_social_modules,
        community_tier: group.community_tier,
        created: group.created.map(|date| date.to_rfc3339()),
        shout: group.shout.as_ref().map(|shout| GroupShoutDto {
            body: shout.body.clone(),
            created: shout.created.map(|date| date.to_rfc3339()),
            poster: shout.poster.as_ref().map(group_poster_dto),
        }),
        owner: group.owner.as_ref().map(|owner| GroupOwnerDto {
            id: owner.id,
            username: owner.username.clone(),
            display_name: owner.display_name.clone(),
        }),
    }
}

fn group_membership_dto(membership: &group_api::GroupMembership) -> GroupMembershipDto {
    GroupMembershipDto {
        user_id: membership.user_id,
        joined: membership.joined,
        role_name: membership.role_name.clone(),
        role_rank: membership.role_rank,
    }
}

async fn enrich_private_server(server: &mut PrivateServer) -> String {
    let client = match RobloxClient::new() {
        Ok(client) => client,
        Err(_) => return String::new(),
    };
    if server.universe_id.is_none() {
        if let Ok(universe_id) =
            ram_core::cached_api::resolve_place_universe(&client, "", server.place_id).await
        {
            server.universe_id = Some(universe_id);
        }
    }
    let Some(universe_id) = server.universe_id else {
        return String::new();
    };
    if server.place_name.is_empty() {
        if let Ok(place_name) =
            ram_core::cached_api::resolve_universe_name(&client, universe_id).await
        {
            server.place_name = place_name;
        }
    }
    if let Ok(icons) = ram_core::cached_api::fetch_game_icons(&client, "", &[universe_id]).await {
        if let Some((_, icon_url)) = icons.into_iter().next() {
            return icon_url;
        }
    }
    String::new()
}

fn account_cookie(runtime: &state::RuntimeState, user_id: u64) -> Result<String, String> {
    if !runtime.unlocked {
        return Err("Account store is locked".to_string());
    }
    let account = runtime
        .accounts
        .find_by_id(user_id)
        .ok_or_else(|| "Account not found".to_string())?;
    cookie_storage::load(
        account,
        runtime.session.as_ref(),
        &cookie_storage::SystemVault,
    )
    .map_err(|error| error.to_string())
}

fn account_summary(
    account: &Account,
    player_path: Option<String>,
    config: &AppConfig,
    credential_revision: u64,
) -> AccountSummary {
    let anonymous_label = format!("Account {}", account.user_id);
    AccountSummary {
        user_id: account.user_id,
        credential_revision,
        label: if config.anonymize_names {
            anonymous_label.clone()
        } else {
            account.label().to_string()
        },
        username: if config.anonymize_names {
            anonymous_label.clone()
        } else {
            account.username.clone()
        },
        display_name: if config.anonymize_names {
            anonymous_label.clone()
        } else {
            account.display_name.clone()
        },
        alias: if config.anonymize_names {
            String::new()
        } else {
            account.alias.clone()
        },
        group: account.group.clone(),
        tag_ids: account.tag_ids.clone(),
        avatar_url: if config.anonymize_names {
            String::new()
        } else {
            account.avatar_url.clone()
        },
        is_pinned: account.is_pinned,
        is_disabled: account.is_disabled,
        is_primary: config.primary_account_id == Some(account.user_id),
        sort_order: account.sort_order,
        cookie_expired: account.cookie_expired,
        moderation_active: account
            .moderation
            .as_ref()
            .is_some_and(|info| info.is_active()),
        moderation_banned: account
            .moderation
            .as_ref()
            .is_some_and(|info| info.is_banned),
        moderation_locked: account
            .moderation
            .as_ref()
            .is_some_and(|info| info.is_locked),
        moderation_reason: account.moderation.as_ref().and_then(|info| {
            info.reason
                .as_deref()
                .map(|reason| ram_core::redact::scrub(reason).into_owned())
        }),
        moderation_expires_at: account
            .moderation
            .as_ref()
            .and_then(|info| info.expires_at.map(|value| value.to_rfc3339())),
        player_path,
        created_at: account.created_at.map(|value| value.to_rfc3339()),
        presence: presence_kind(&account.last_presence),
        presence_text: account.last_presence.status_text().to_string(),
        presence_location: account.last_presence.last_location.clone(),
        can_launch: !account.is_disabled && !account.cookie_expired && account.can_launch(),
        last_used: account.last_used.map(|timestamp| timestamp.to_rfc3339()),
        last_activity: account
            .last_used
            .or(account.last_validated)
            .map(|timestamp| timestamp.to_rfc3339()),
    }
}

#[tauri::command]
async fn store_status(state: tauri::State<'_, AppState>) -> Result<StoreStatus, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        let exists = runtime.config.accounts_path.is_file();
        let needs_password = if exists {
            crypto::peek_mode(&runtime.config.accounts_path)
                .map_err(|_| "Account store status unavailable".to_string())?
                .is_some_and(|mode| mode == crypto::StoreMode::Password)
        } else {
            false
        };
        Ok(StoreStatus {
            exists,
            unlocked: runtime.unlocked,
            needs_password,
            legacy: runtime.legacy_store,
            account_count: runtime.accounts.accounts.len(),
        })
    })
    .await
    .map_err(|_| "Account status task failed".to_string())?
}

#[tauri::command]
async fn unlock_device(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<StoreStatus, String> {
    let state = state.inner().clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        let (path, runtime_state) = {
            let runtime = state
                .runtime
                .lock()
                .map_err(|_| "Account state unavailable".to_string())?;
            (runtime.config.accounts_path.clone(), state.runtime.clone())
        };
        let (accounts, session) =
            crypto::unlock_with_device(&path).map_err(|error| error.to_string())?;
        let mut runtime = runtime_state
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        runtime.accounts = accounts;
        runtime.legacy_store = session.is_legacy();
        runtime.session = Some(session);
        runtime.unlocked = true;
        Ok::<StoreStatus, String>(StoreStatus {
            exists: true,
            unlocked: true,
            needs_password: false,
            legacy: runtime.legacy_store,
            account_count: runtime.accounts.accounts.len(),
        })
    })
    .await
    .map_err(|_| "Device unlock task failed".to_string())??;
    app.state::<AppState>().inventory_cache.clear();
    app.state::<AppState>().friends.clear();
    app.state::<AppState>().private_server_checks.clear();
    app.state::<AppState>().presence_cache.clear();
    let _ = app.emit("store-unlocked", ());
    Ok(status)
}

#[tauri::command]
async fn create_device_store(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<StoreStatus, String> {
    let state = state.inner().clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        if runtime.config.accounts_path.exists() {
            return Err("Account store already exists".to_string());
        }
        if let Some(parent) = runtime.config.accounts_path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let session = crypto::create_device_session().map_err(|error| error.to_string())?;
        crypto::save_store(&runtime.config.accounts_path, &runtime.accounts, &session)
            .map_err(|error| error.to_string())?;
        runtime.session = Some(session);
        runtime.unlocked = true;
        runtime.legacy_store = false;
        Ok(StoreStatus {
            exists: true,
            unlocked: true,
            needs_password: false,
            legacy: false,
            account_count: runtime.accounts.accounts.len(),
        })
    })
    .await
    .map_err(|_| "Device store task failed".to_string())??;
    app.state::<AppState>().inventory_cache.clear();
    app.state::<AppState>().friends.clear();
    app.state::<AppState>().private_server_checks.clear();
    app.state::<AppState>().presence_cache.clear();
    let _ = app.emit("store-unlocked", ());
    Ok(status)
}

#[tauri::command]
async fn unlock_password(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    password: String,
) -> Result<StoreStatus, String> {
    let (path, runtime_state) = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        (runtime.config.accounts_path.clone(), state.runtime.clone())
    };
    let (accounts, session) = tauri::async_runtime::spawn_blocking(move || {
        let (accounts, session) = crypto::unlock_with_password(&path, &password).map_err(|_| {
            "The password was not accepted or the store could not be opened".to_string()
        })?;
        if session.is_legacy() {
            let (upgraded, next_session) = crypto::upgrade_v1(&accounts, &session, Some(&password))
                .map_err(|_| {
                    "Legacy store upgrade failed. The original store is unchanged".to_string()
                })?;
            crypto::save_rekeyed(&path, &upgraded, &next_session).map_err(|_| {
                "The upgraded store could not be saved. Keep your original backup".to_string()
            })?;
            Ok::<_, String>((upgraded, next_session))
        } else {
            Ok((accounts, session))
        }
    })
    .await
    .map_err(|_| "Account unlock task failed".to_string())??;
    let mut runtime = runtime_state
        .lock()
        .map_err(|_| "Account state unavailable".to_string())?;
    runtime.accounts = accounts;
    runtime.legacy_store = session.is_legacy();
    runtime.session = Some(session);
    runtime.unlocked = true;
    app.state::<AppState>().inventory_cache.clear();
    app.state::<AppState>().friends.clear();
    app.state::<AppState>().private_server_checks.clear();
    app.state::<AppState>().presence_cache.clear();
    let _ = app.emit("store-unlocked", ());
    Ok(StoreStatus {
        exists: true,
        unlocked: true,
        needs_password: true,
        legacy: runtime.legacy_store,
        account_count: runtime.accounts.accounts.len(),
    })
}

const DISABLED_ACCOUNT: &str =
    "This account is disabled. Enable it on the Accounts page to launch or open Roblox as it.";

/// Every path that starts Roblox, or a browser, as an account goes through this.
fn ensure_enabled(accounts: &AccountStore, user_id: u64) -> Result<(), String> {
    if accounts
        .find_by_id(user_id)
        .is_some_and(|account| account.is_disabled)
    {
        return Err(DISABLED_ACCOUNT.into());
    }
    Ok(())
}

fn account_summaries(runtime: &state::RuntimeState) -> Vec<AccountSummary> {
    runtime
        .accounts
        .accounts
        .iter()
        .map(|account| {
            account_summary(
                account,
                configured_player_path(runtime, account.user_id),
                &runtime.config,
                *runtime
                    .credential_revisions
                    .get(&account.user_id)
                    .unwrap_or(&0),
            )
        })
        .collect()
}

#[tauri::command(async)]
fn list_accounts(state: tauri::State<'_, AppState>) -> Result<Vec<AccountSummary>, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable".to_string())?;
    if !runtime.unlocked {
        return Err("Account store is locked".to_string());
    }
    Ok(account_summaries(&runtime))
}

fn save_primary_account(
    runtime: &mut state::RuntimeState,
    user_id: Option<u64>,
) -> Result<(), String> {
    let mut config = runtime.config.clone();
    config.primary_account_id = user_id;
    config
        .save(&runtime.config_path)
        .map_err(|_| "The primary account could not be saved".to_string())?;
    runtime.config = config;
    Ok(())
}

#[tauri::command]
async fn set_primary_account(app: tauri::AppHandle, user_id: Option<u64>) -> Result<(), String> {
    let state = app.state::<AppState>().inner().clone();
    let accounts = tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        if !runtime.unlocked {
            return Err("Account store is locked".to_string());
        }
        if user_id.is_some_and(|id| runtime.accounts.find_by_id(id).is_none()) {
            return Err("Account not found".to_string());
        }
        save_primary_account(&mut runtime, user_id)?;
        Ok(account_summaries(&runtime))
    })
    .await
    .map_err(|_| "Primary account task failed".to_string())??;
    let _ = app.emit("accounts-updated", &accounts);
    Ok(())
}

#[tauri::command]
async fn set_account_disabled(
    app: tauri::AppHandle,
    user_id: u64,
    disabled: bool,
) -> Result<(), String> {
    let state = app.state::<AppState>().inner().clone();
    let accounts = tauri::async_runtime::spawn_blocking(move || {
        let accounts = {
            let mut runtime = state
                .runtime
                .lock()
                .map_err(|_| "Account state unavailable".to_string())?;
            commit_accounts(&mut runtime, |accounts| {
                accounts
                    .find_by_id_mut(user_id)
                    .ok_or_else(|| "Account not found".to_string())?
                    .is_disabled = disabled;
                Ok(())
            })?;
            account_summaries(&runtime)
        };
        if disabled {
            instances::forget_account_relaunch(&state, user_id);
        }
        Ok::<_, String>(accounts)
    })
    .await
    .map_err(|_| "Account update task failed".to_string())??;
    let _ = app.emit("accounts-updated", &accounts);
    Ok(())
}

fn save_runtime(runtime: &state::RuntimeState) -> Result<(), String> {
    let session = runtime
        .session
        .as_ref()
        .ok_or_else(|| "Account store is locked".to_string())?;
    crypto::save_store(&runtime.config.accounts_path, &runtime.accounts, session)
        .map_err(|error| error.to_string())
}

/// Apply an account change to a copy and keep it only once it is saved, so a
/// failed save cannot leave a change in memory for a later save to write.
fn commit_accounts<T>(
    runtime: &mut state::RuntimeState,
    update: impl FnOnce(&mut AccountStore) -> Result<T, String>,
) -> Result<T, String> {
    let session = runtime
        .session
        .as_ref()
        .ok_or_else(|| "Account store is locked".to_string())?;
    let mut candidate = runtime.accounts.clone();
    let output = update(&mut candidate)?;
    crypto::save_store(&runtime.config.accounts_path, &candidate, session)
        .map_err(|error| error.to_string())?;
    runtime.accounts = candidate;
    Ok(output)
}

/// Remove a saved account. Returns false when its Credential Manager entry
/// could not be deleted after the removal was saved.
fn commit_removal(
    runtime: &mut state::RuntimeState,
    user_id: u64,
    vault: &dyn cookie_storage::CookieVault,
) -> Result<bool, String> {
    commit_accounts(runtime, |accounts| {
        accounts
            .remove_by_id(user_id)
            .then_some(())
            .ok_or_else(|| "Account not found".to_string())
    })?;
    *runtime.credential_revisions.entry(user_id).or_default() += 1;
    Ok(vault.delete(user_id).is_ok())
}

fn configured_player_path(runtime: &state::RuntimeState, user_id: u64) -> Option<String> {
    runtime
        .config
        .custom_player_paths
        .get(&user_id)
        .map(|path| path.display().to_string())
}

#[tauri::command]
async fn update_account_alias(
    state: tauri::State<'_, AppState>,
    user_id: u64,
    alias: String,
) -> Result<AccountSummary, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        if alias.chars().count() > 64 {
            return Err("Alias must be 64 characters or fewer".to_string());
        }
        let player_path = configured_player_path(&runtime, user_id);
        let presentation_config = runtime.config.clone();
        let credential_revision = *runtime.credential_revisions.get(&user_id).unwrap_or(&0);
        let summary = commit_accounts(&mut runtime, |accounts| {
            let account = accounts
                .find_by_id_mut(user_id)
                .ok_or_else(|| "Account not found".to_string())?;
            account.alias = alias.trim().to_string();
            Ok(account_summary(
                account,
                player_path,
                &presentation_config,
                credential_revision,
            ))
        })?;
        Ok(summary)
    })
    .await
    .map_err(|_| "Account alias task failed".to_string())?
}

#[tauri::command]
async fn toggle_account_pin(
    state: tauri::State<'_, AppState>,
    user_id: u64,
) -> Result<AccountSummary, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        let player_path = configured_player_path(&runtime, user_id);
        let presentation_config = runtime.config.clone();
        let credential_revision = *runtime.credential_revisions.get(&user_id).unwrap_or(&0);
        let summary = commit_accounts(&mut runtime, |accounts| {
            let account = accounts
                .find_by_id_mut(user_id)
                .ok_or_else(|| "Account not found".to_string())?;
            account.is_pinned = !account.is_pinned;
            Ok(account_summary(
                account,
                player_path,
                &presentation_config,
                credential_revision,
            ))
        })?;
        Ok(summary)
    })
    .await
    .map_err(|_| "Account pin task failed".to_string())?
}

#[tauri::command]
async fn update_account_group(
    state: tauri::State<'_, AppState>,
    user_id: u64,
    group: String,
) -> Result<AccountSummary, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        let group = group.trim();
        if group.chars().count() > 64 {
            return Err("Group name must be 64 characters or fewer".to_string());
        }
        let player_path = configured_player_path(&runtime, user_id);
        let presentation_config = runtime.config.clone();
        let credential_revision = *runtime.credential_revisions.get(&user_id).unwrap_or(&0);
        let summary = commit_accounts(&mut runtime, |accounts| {
            let account = accounts
                .find_by_id_mut(user_id)
                .ok_or_else(|| "Account not found".to_string())?;
            account.group = group.to_string();
            Ok(account_summary(
                account,
                player_path,
                &presentation_config,
                credential_revision,
            ))
        })?;
        Ok(summary)
    })
    .await
    .map_err(|_| "Account group task failed".to_string())?
}

#[tauri::command]
async fn reorder_accounts(
    state: tauri::State<'_, AppState>,
    user_ids: Vec<u64>,
) -> Result<Vec<AccountSummary>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        commit_accounts(&mut runtime, |accounts| {
            for (sort_order, user_id) in user_ids.iter().enumerate() {
                if let Some(account) = accounts.find_by_id_mut(*user_id) {
                    account.sort_order = sort_order as u32;
                }
            }
            Ok(())
        })?;
        let summaries = runtime
            .accounts
            .accounts
            .iter()
            .map(|account| {
                account_summary(
                    account,
                    configured_player_path(&runtime, account.user_id),
                    &runtime.config,
                    *runtime
                        .credential_revisions
                        .get(&account.user_id)
                        .unwrap_or(&0),
                )
            })
            .collect::<Vec<_>>();
        Ok(summaries)
    })
    .await
    .map_err(|_| "Account ordering task failed".to_string())?
}

#[tauri::command]
async fn update_player_path(
    state: tauri::State<'_, AppState>,
    user_id: u64,
    path: Option<String>,
) -> Result<AccountSummary, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        let path = path.map(std::path::PathBuf::from);
        if let Some(candidate) = path.as_ref() {
            if !candidate.is_dir() && !candidate.is_file() {
                return Err("The Roblox player path does not exist".to_string());
            }
        }
        if let Some(candidate) = path {
            runtime
                .config
                .custom_player_paths
                .insert(user_id, candidate);
        } else {
            runtime.config.custom_player_paths.remove(&user_id);
        }
        runtime
            .config
            .save(&runtime.config_path)
            .map_err(|error| error.to_string())?;
        let account = runtime
            .accounts
            .find_by_id(user_id)
            .ok_or_else(|| "Account not found".to_string())?;
        let player_path = configured_player_path(&runtime, user_id);
        Ok(account_summary(
            account,
            player_path,
            &runtime.config,
            *runtime.credential_revisions.get(&user_id).unwrap_or(&0),
        ))
    })
    .await
    .map_err(|_| "Player path task failed".to_string())?
}

fn save_config(runtime: &state::RuntimeState) -> Result<(), String> {
    runtime
        .config
        .save(&runtime.config_path)
        .map_err(|error| error.to_string())
}

fn save_group_changes(
    runtime: &mut state::RuntimeState,
    accounts: AccountStore,
    config: AppConfig,
) -> Result<(), String> {
    let session = runtime
        .session
        .as_ref()
        .ok_or_else(|| "Account store is locked".to_string())?;
    config
        .save(&runtime.config_path)
        .map_err(|_| "Group settings could not be saved".to_string())?;
    if crypto::save_store(&runtime.config.accounts_path, &accounts, session).is_err() {
        runtime.config.save(&runtime.config_path).map_err(|_| {
            "Account store could not be saved, and group settings could not be restored".to_string()
        })?;
        return Err("Account store could not be saved".to_string());
    }
    runtime.config = config;
    runtime.accounts = accounts;
    Ok(())
}

#[cfg(test)]
mod disabled_account_tests {
    use super::*;

    #[test]
    fn only_a_disabled_account_is_refused() {
        let mut accounts = AccountStore::default();
        accounts
            .accounts
            .push(Account::new(1, "enabled".into(), "Enabled".into()));
        let mut disabled = Account::new(2, "disabled".into(), "Disabled".into());
        disabled.is_disabled = true;
        accounts.accounts.push(disabled);
        assert!(ensure_enabled(&accounts, 1).is_ok());
        assert_eq!(ensure_enabled(&accounts, 2), Err(DISABLED_ACCOUNT.into()));
        // a missing account is reported by the caller, not as disabled
        assert!(ensure_enabled(&accounts, 3).is_ok());
    }
}

#[cfg(test)]
mod group_persistence_tests {
    use super::*;

    #[test]
    fn failed_account_save_restores_group_config_and_memory() {
        let directory =
            std::env::temp_dir().join(format!("rm-group-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let config_path = directory.join("config.json");
        let mut config = AppConfig {
            accounts_path: directory.clone(),
            ..AppConfig::default()
        };
        config.groups.insert(
            "Original".to_string(),
            GroupMeta {
                color: [1, 2, 3],
                description: String::new(),
                sort_order: 0,
            },
        );
        config.save(&config_path).unwrap();
        let mut runtime = state::RuntimeState {
            accounts: AccountStore::default(),
            config: config.clone(),
            config_path: config_path.clone(),
            session: Some(
                crypto::create_password_session(&uuid::Uuid::new_v4().to_string()).unwrap(),
            ),
            unlocked: true,
            legacy_store: false,
            is_first_install: false,
            credential_revisions: std::collections::HashMap::new(),
        };
        let mut candidate = config;
        candidate.groups.clear();

        assert!(save_group_changes(&mut runtime, AccountStore::default(), candidate).is_err());
        assert!(runtime.config.groups.contains_key("Original"));
        assert!(AppConfig::load(&config_path)
            .groups
            .contains_key("Original"));
        std::fs::remove_dir_all(directory).unwrap();
    }
}

fn settings_info_cards() -> std::collections::HashMap<String, SettingsInfoCard> {
    serde_json::from_str::<std::collections::HashMap<String, RawSettingsInfoCard>>(include_str!(
        "../../../infocards.json"
    ))
    .unwrap_or_default()
    .into_iter()
    .map(|(key, card)| {
        (
            key,
            SettingsInfoCard {
                kind: card.kind,
                text: card.text,
            },
        )
    })
    .collect()
}

fn valid_discord_webhook_url(url: &str) -> bool {
    let Some(path) = url.strip_prefix("https://discord.com/api/webhooks/") else {
        return false;
    };
    let Some((webhook_id, token)) = path.split_once('/') else {
        return false;
    };
    webhook_id.len() >= 18
        && webhook_id
            .chars()
            .all(|character| character.is_ascii_digit())
        && !token.is_empty()
        && token
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

fn valid_mac_oui(oui: &str) -> bool {
    oui.len() == 8
        && oui.chars().enumerate().all(|(index, character)| {
            (index == 2 || index == 5) && character == ':'
                || (index != 2 && index != 5 && character.is_ascii_hexdigit())
        })
}

fn validate_tiling_options(options: &TilingOptions) -> Result<(), String> {
    if options.custom_cols == 0 || options.custom_cols > 12 {
        return Err("Tiling columns must be between 1 and 12".to_string());
    }
    if options.custom_rows == 0 || options.custom_rows > 12 {
        return Err("Tiling rows must be between 1 and 12".to_string());
    }
    if options.padding > 50 {
        return Err("Window padding must be between 0 and 50 pixels".to_string());
    }
    match &options.layout_mode {
        TilingLayoutMode::FixedColumns(columns) if !(1..=12).contains(columns) => {
            Err("Fixed columns must be between 1 and 12".to_string())
        }
        TilingLayoutMode::FixedRows(rows) if !(1..=12).contains(rows) => {
            Err("Fixed rows must be between 1 and 12".to_string())
        }
        TilingLayoutMode::CustomGrid { cols, rows }
            if !(1..=12).contains(cols) || !(1..=12).contains(rows) =>
        {
            Err("Custom grid dimensions must be between 1 and 12".to_string())
        }
        _ => Ok(()),
    }
}

#[tauri::command]
async fn get_settings(state: tauri::State<'_, AppState>) -> Result<SettingsSnapshot, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        let has_password = runtime
            .session
            .as_ref()
            .is_some_and(|session| session.needs_password());
        let has_discord_webhook = discord::configured(&runtime.config_path)?;
        let account_count = runtime.accounts.accounts.len();
        let mut settings_config = SettingsConfig::from_config(&runtime.config);
        settings_config.page_visibility = page_visibility::load(&runtime.config_path);
        // process, registry and webview lookups do not need the state lock
        drop(runtime);
        Ok(SettingsSnapshot {
            config: settings_config,
            app_version: env!("CARGO_PKG_VERSION"),
            system_architecture: std::env::consts::ARCH,
            monitors: process::enumerate_monitors(),
            has_password,
            has_discord_webhook,
            roblox_running: process::is_roblox_running(),
            startup_registered: startup::is_enabled().ok(),
            info_cards: settings_info_cards(),
            diagnostics: diagnostics::collect(account_count),
        })
    })
    .await
    .map_err(|_| "Settings task failed".to_string())?
}

#[tauri::command]
async fn browse_roblox_directory(app: tauri::AppHandle) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app
            .dialog()
            .file()
            .set_title("Select the folder containing RobloxPlayerBeta.exe");
        if let Some(player) = process::find_roblox_player() {
            if let Some(directory) = player.parent() {
                dialog = dialog.set_directory(directory);
            }
        }
        let Some(directory) = dialog.blocking_pick_folder() else {
            return Ok(None);
        };
        let directory = directory
            .into_path()
            .map_err(|_| "Choose a local Roblox installation folder".to_string())?;
        let player = directory.join(process::ROBLOX_PLAYER_EXE);
        if !directory.is_absolute() || !player.is_file() {
            return Err(
                "Choose the installation folder containing RobloxPlayerBeta.exe, usually inside Roblox\\Versions".to_string(),
            );
        }
        let player = player
            .to_str()
            .ok_or_else(|| "The Roblox player path contains unsupported characters".to_string())?;
        Ok(Some(player.to_string()))
    })
    .await
    .map_err(|_| "The Roblox folder picker could not be opened. Try again".to_string())?
}

/// Save settings, moving account cookies first when their storage location
/// changes. Cookies are never deleted from one place until the other is durable.
fn persist_settings(
    runtime: &mut state::RuntimeState,
    candidate: AppConfig,
    pages: &page_visibility::PageVisibility,
    vault: &dyn cookie_storage::CookieVault,
) -> Result<(), String> {
    if candidate.use_credential_manager == runtime.config.use_credential_manager {
        page_visibility::save_settings(&runtime.config_path, &candidate, pages)?;
        runtime.config = candidate;
        return Ok(());
    }
    if !runtime.unlocked {
        return Err("Unlock the account store before changing where logins are kept".into());
    }
    let session = runtime
        .session
        .clone()
        .ok_or("Unlock the account store before changing where logins are kept")?;
    let to_vault = candidate.use_credential_manager;
    let moved = if to_vault {
        cookie_storage::move_to_vault(&runtime.accounts, &session, vault)
    } else {
        cookie_storage::copy_from_vault(&runtime.accounts, &session, vault)
    }
    .map_err(|_| "Account logins could not be moved. Nothing was changed.")?;
    let ids: Vec<u64> = moved
        .accounts
        .iter()
        .map(|account| account.user_id)
        .collect();
    let path = candidate.accounts_path.clone();
    let saved = if to_vault {
        crypto::save_store(&path, &moved, &session)
    } else {
        // the backup must hold the cookies too before their vault entries go
        crypto::save_rekeyed(&path, &moved, &session)
    };
    if saved.is_err() {
        if to_vault {
            cookie_storage::delete_all(&ids, vault);
        }
        return Err("Account logins could not be saved. Your previous setting was kept.".into());
    }
    if let Err(error) = page_visibility::save_settings(&runtime.config_path, &candidate, pages) {
        if crypto::save_store(&path, &runtime.accounts, &session).is_err() {
            // both locations stay readable, so keep memory matching the disk
            runtime.accounts = moved;
        } else if to_vault {
            cookie_storage::delete_all(&ids, vault);
        }
        return Err(error);
    }
    runtime.accounts = moved;
    runtime.config = candidate;
    if !to_vault && cookie_storage::delete_all(&ids, vault) > 0 {
        tracing::warn!("Some unused Credential Manager entries could not be removed");
    }
    Ok(())
}

#[cfg(test)]
mod cookie_storage_setting_tests {
    use super::*;
    use std::{cell::RefCell, collections::HashMap};

    #[derive(Default)]
    struct FakeVault(RefCell<HashMap<u64, String>>);

    impl cookie_storage::CookieVault for FakeVault {
        fn find(&self, user_id: u64) -> Result<Option<String>, ram_core::CoreError> {
            Ok(self.0.borrow().get(&user_id).cloned())
        }
        fn store(&self, user_id: u64, cookie: &str) -> Result<(), ram_core::CoreError> {
            self.0.borrow_mut().insert(user_id, cookie.into());
            Ok(())
        }
        fn delete(&self, user_id: u64) -> Result<(), ram_core::CoreError> {
            self.0.borrow_mut().remove(&user_id);
            Ok(())
        }
    }

    fn runtime(directory: &Path) -> state::RuntimeState {
        let session = crypto::create_password_session("synthetic-password").unwrap();
        let mut account = ram_core::models::Account::new(1, "synthetic".into(), "S".into());
        account.encrypted_cookie =
            Some(crypto::encrypt_cookie("SYNTHETIC-COOKIE", &session).unwrap());
        let accounts = AccountStore {
            accounts: vec![account],
            ..Default::default()
        };
        let config = AppConfig {
            accounts_path: directory.join("accounts.dat"),
            ..AppConfig::default()
        };
        crypto::save_store(&config.accounts_path, &accounts, &session).unwrap();
        state::RuntimeState {
            accounts,
            config,
            config_path: directory.join("config.json"),
            session: Some(session),
            unlocked: true,
            legacy_store: false,
            is_first_install: false,
            credential_revisions: Default::default(),
        }
    }

    fn toggled(runtime: &state::RuntimeState) -> AppConfig {
        AppConfig {
            use_credential_manager: !runtime.config.use_credential_manager,
            ..runtime.config.clone()
        }
    }

    #[test]
    fn toggling_storage_moves_logins_both_ways() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&directory).unwrap();
        let mut runtime = runtime(&directory);
        let vault = FakeVault::default();
        let pages = page_visibility::PageVisibility::default();

        let enabled = toggled(&runtime);
        persist_settings(&mut runtime, enabled, &pages, &vault).unwrap();
        assert!(runtime.accounts.accounts[0].encrypted_cookie.is_none());
        assert_eq!(vault.0.borrow()[&1], "SYNTHETIC-COOKIE");

        let disabled = toggled(&runtime);
        persist_settings(&mut runtime, disabled, &pages, &vault).unwrap();
        assert!(vault.0.borrow().is_empty());
        for path in [
            runtime.config.accounts_path.clone(),
            ram_core::storage::backup_path(&runtime.config.accounts_path),
        ] {
            let (store, session) =
                crypto::unlock_with_password(&path, "synthetic-password").unwrap();
            let cookie = cookie_storage::load(&store.accounts[0], Some(&session), &vault);
            assert_eq!(cookie.unwrap(), "SYNTHETIC-COOKIE");
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn removal_changes_nothing_unless_it_can_be_saved() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&directory).unwrap();
        let mut runtime = runtime(&directory);
        let vault = FakeVault::default();
        cookie_storage::CookieVault::store(&vault, 1, "SYNTHETIC-COOKIE").unwrap();
        let path = runtime.config.accounts_path.clone();

        // a path below a file cannot be written
        runtime.config.accounts_path = path.join("blocked.dat");
        assert!(commit_removal(&mut runtime, 1, &vault).is_err());
        assert_eq!(runtime.accounts.accounts.len(), 1);
        assert_eq!(vault.0.borrow().len(), 1);

        runtime.config.accounts_path = path;
        assert!(commit_removal(&mut runtime, 1, &vault).unwrap());
        assert!(runtime.accounts.accounts.is_empty());
        assert!(vault.0.borrow().is_empty());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_failed_account_edit_does_not_linger_in_memory() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&directory).unwrap();
        let mut runtime = runtime(&directory);
        // a path below a file cannot be written
        runtime.config.accounts_path = runtime.config.accounts_path.join("blocked.dat");
        let result = commit_accounts(&mut runtime, |accounts| {
            accounts.accounts[0].alias = "Unsaved".into();
            Ok(())
        });
        assert!(result.is_err());
        assert!(runtime.accounts.accounts[0].alias.is_empty());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_failed_settings_save_keeps_logins_where_they_were() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&directory).unwrap();
        let mut runtime = runtime(&directory);
        // a directory in place of the config file makes the settings save fail
        std::fs::create_dir_all(&runtime.config_path).unwrap();
        let vault = FakeVault::default();
        let enabled = toggled(&runtime);
        let pages = page_visibility::PageVisibility::default();
        assert!(persist_settings(&mut runtime, enabled, &pages, &vault).is_err());
        assert!(!runtime.config.use_credential_manager);
        assert!(runtime.accounts.accounts[0].encrypted_cookie.is_some());
        assert!(vault.0.borrow().is_empty());
        std::fs::remove_dir_all(directory).unwrap();
    }
}

#[tauri::command]
async fn save_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    settings: SettingsUpdate,
) -> Result<SettingsConfig, String> {
    let state = state.inner().clone();
    let settings_app = app.clone();
    let (settings, anonymize_names_changed) = tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        let mut candidate = runtime.config.clone();
        let pages = settings.page_visibility.clone();
        settings.apply_to_config(&mut candidate)?;
        let anonymize_names_changed = candidate.anonymize_names != runtime.config.anonymize_names;
        let capture_changed = candidate.hide_from_screen_capture != runtime.config.hide_from_screen_capture;
        let window = if capture_changed {
            let window = settings_app.get_webview_window("main").ok_or("RM's main window is unavailable. Try saving again.")?;
            window.set_content_protected(candidate.hide_from_screen_capture)
                .map_err(|_| "Windows capture protection could not be updated. Settings were not saved.")?;
            Some(window)
        } else { None };
        if let Err(error) = persist_settings(&mut runtime, candidate, &pages, &cookie_storage::SystemVault) {
            if let Some(window) = window {
                window.set_content_protected(runtime.config.hide_from_screen_capture)
                    .map_err(|_| "Settings could not be saved and capture protection could not be restored. Restart RM before relying on this setting.")?;
            }
            return Err(error);
        }
        let mut config = SettingsConfig::from_config(&runtime.config);
        config.page_visibility = pages;
        Ok::<(SettingsConfig, bool), String>((config, anonymize_names_changed))
    })
    .await
    .map_err(|_| "Settings save task failed".to_string())??;
    if anonymize_names_changed {
        accounts::publish_summaries(&app);
        // shown player lists were built under the old setting
        app.state::<AppState>().private_server_checks.wake_players();
    }
    let _ = app.emit("settings-updated", &settings);
    Ok(settings)
}

#[cfg(test)]
mod settings_validation_tests {
    use super::*;

    #[test]
    fn popup_profile_destinations_only_accept_valid_numeric_targets() {
        assert_eq!(
            browse_destination(1, false, Some(2)).unwrap().as_deref(),
            Some("https://www.roblox.com/users/2/profile")
        );
        assert!(browse_destination(1, false, None).unwrap().is_none());
        assert!(browse_destination(0, false, Some(2)).is_err());
        assert!(browse_destination(1, false, Some(0)).is_err());
        assert!(browse_destination(1, true, Some(2)).is_err());
    }

    #[test]
    fn capture_exclusion_round_trips_through_the_settings_draft() {
        let mut config = AppConfig::default();
        for enabled in [true, false] {
            let mut payload = serde_json::to_value(SettingsConfig::from_config(&config)).unwrap();
            payload["hideFromScreenCapture"] = serde_json::json!(enabled);
            let update: SettingsUpdate = serde_json::from_value(payload).unwrap();
            update.apply_to_config(&mut config).unwrap();
            assert_eq!(config.hide_from_screen_capture, enabled);
            assert_eq!(
                SettingsConfig::from_config(&config).hide_from_screen_capture,
                enabled
            );
        }
    }

    #[test]
    fn unknown_logging_targets_cannot_partially_change_preferences() {
        let mut config = AppConfig::default();
        let original = serde_json::to_value(&config).unwrap();
        let mut payload = serde_json::to_value(SettingsConfig::from_config(&config)).unwrap();
        payload["logTargets"] = serde_json::json!(["h2=trace,synthetic-invalid"]);
        payload["utilityEnabled"] = serde_json::json!(!config.utility_enabled);
        let update: SettingsUpdate = serde_json::from_value(payload).unwrap();
        assert!(update.apply_to_config(&mut config).is_err());
        assert_eq!(serde_json::to_value(&config).unwrap(), original);
    }

    #[test]
    fn startup_launch_requires_both_targets_and_does_not_partially_apply_invalid_settings() {
        let mut config = AppConfig::default();
        let mut payload = serde_json::to_value(SettingsConfig::from_config(&config)).unwrap();
        payload["autoLaunchOnStartup"] = serde_json::json!(true);
        payload["autoLaunchAccountId"] = serde_json::json!(1);
        for place in [serde_json::Value::Null, serde_json::json!(0)] {
            payload["autoLaunchPlaceId"] = place;
            let update: SettingsUpdate = serde_json::from_value(payload.clone()).unwrap();
            assert!(update.apply_to_config(&mut config).is_err());
            assert!(!config.auto_launch_on_startup);
        }
        payload["autoLaunchPlaceId"] = serde_json::json!(2);
        let update: SettingsUpdate = serde_json::from_value(payload).unwrap();
        update.apply_to_config(&mut config).unwrap();
        assert_eq!(config.auto_launch_account_id, Some(1));
        assert_eq!(config.auto_launch_place_id, Some(2));
        assert!(config.auto_launch_on_startup);
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartupChange {
    enabled: bool,
}

#[tauri::command]
async fn set_startup_with_windows(
    state: tauri::State<'_, AppState>,
    change: StartupChange,
) -> Result<bool, String> {
    let enabled = change.enabled;
    let state = state.inner().clone();
    let _startup_change = state.startup_change.lock().await;
    let previous = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        runtime.config.startup_with_windows
    };
    tauri::async_runtime::spawn_blocking(move || startup::set_enabled(enabled))
        .await
        .map_err(|error| format!("Startup task failed: {error}"))?
        .map_err(|error| error.to_string())?;

    let save_error = match state.runtime.lock() {
        Ok(mut runtime) => {
            runtime.config.startup_with_windows = enabled;
            match save_config(&runtime) {
                Ok(()) => None,
                Err(error) => {
                    runtime.config.startup_with_windows = previous;
                    Some(error)
                }
            }
        }
        Err(_) => Some("Application state unavailable".to_string()),
    };
    if let Some(error) = save_error {
        let rollback =
            tauri::async_runtime::spawn_blocking(move || startup::set_enabled(previous)).await;
        if !matches!(rollback, Ok(Ok(()))) {
            return Err(format!(
                "{error}. Windows startup registration could not be rolled back."
            ));
        }
        return Err(error);
    }
    tauri::async_runtime::spawn_blocking(startup::is_enabled)
        .await
        .map_err(|_| "Startup status task failed".to_string())?
        .map_err(|_| "Windows startup registration status is unavailable".to_string())
}

#[tauri::command]
async fn clean_privacy_now(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let state = state.inner().clone();
    // a launch moves the same files, so the two never overlap
    let _launch_guard = state.launch_queue.lock().await;
    let options = state
        .runtime
        .lock()
        .map_err(|_| "Application state unavailable".to_string())?
        .config
        .privacy_cleanup_options();
    tauri::async_runtime::spawn_blocking(move || process::clean_privacy_now(options))
        .await
        .map_err(|_| "Privacy cleanup task failed".to_string())?
        .map_err(|error| {
            tracing::warn!(error = %error, "Manual privacy cleanup failed");
            match error {
                ram_core::CoreError::Process(reason) => reason,
                other => other.to_string(),
            }
        })
}

#[tauri::command]
async fn enable_multi_instance(state: tauri::State<'_, AppState>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        process::kill_tray_roblox();
        std::thread::sleep(std::time::Duration::from_millis(500));
        if process::is_roblox_running() {
            return Err(
                "Close all Roblox instances (including tray) before enabling multi-instance."
                    .to_string(),
            );
        }
        process::enable_multi_instance().map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("Multi-instance task failed: {error}"))??;

    let mut runtime = state
        .runtime
        .lock()
        .map_err(|_| "Application state unavailable".to_string())?;
    runtime.config.multi_instance_enabled = true;
    save_config(&runtime)
}

#[tauri::command]
async fn force_release_multi_instance(
    state: tauri::State<'_, AppState>,
) -> Result<process::ForceReleaseMultiInstanceReport, String> {
    let state = state.inner().clone();
    let keep_singleton = state
        .runtime
        .lock()
        .map_err(|_| "Application state unavailable".to_string())?
        .config
        .multi_instance_enabled;
    let worker_state = state.clone();
    let _launch_guard = state.launch_queue.lock().await;
    tauri::async_runtime::spawn_blocking(move || {
        instances::forget_relaunches(&worker_state);
        process::force_release_multi_instance(keep_singleton)
    })
    .await
    .map_err(|error| format!("Roblox singleton cleanup task failed: {error}"))?
    .map_err(|error| error.to_string())
}

#[tauri::command]
async fn arrange_settings_windows(options: TilingOptions) -> Result<(), String> {
    validate_tiling_options(&options)?;
    tauri::async_runtime::spawn_blocking(move || process::arrange_roblox_windows(&options))
        .await
        .map_err(|error| format!("Window arrangement task failed: {error}"))?;
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MacAddressRotation {
    preserve_oui: bool,
    alternate_oui: String,
}

#[tauri::command]
async fn rotate_mac_address(
    state: tauri::State<'_, AppState>,
    rotation: MacAddressRotation,
) -> Result<(), String> {
    if !valid_mac_oui(&rotation.alternate_oui) {
        return Err("Alternate OUI must use the format 00:1B:21".to_string());
    }
    let _queue = state.launch_queue.lock().await;
    let rotated = tauri::async_runtime::spawn_blocking(move || {
        if process::is_roblox_running() { return Err("Close Roblox before rotating the adapter MAC address".to_string()); }
        process::rotate_mac_address(rotation.preserve_oui, &rotation.alternate_oui)
            .map_err(|_| "MAC rotation failed or was cancelled. Check administrator permission and adapter support.".to_string())
    }).await.map_err(|_| "MAC rotation task failed")?;
    rotated?;
    state
        .mac_rotated
        .store(true, std::sync::atomic::Ordering::Release);
    Ok(())
}

#[tauri::command]
async fn open_data_folder() -> Result<(), String> {
    let data_folder = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("RM");
    tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new("explorer.exe")
            .arg(data_folder)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("Folder open task failed: {error}"))?
}

#[tauri::command]
async fn open_presets_folder() -> Result<(), String> {
    let presets_folder = ram_core::presets::presets_dir(&preset_data_dir());
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::create_dir_all(&presets_folder)?;
        std::process::Command::new("explorer.exe")
            .arg(presets_folder)
            .spawn()
            .map(|_| ())
    })
    .await
    .map_err(|_| "Preset folder open task failed".to_string())?
    .map_err(|error: std::io::Error| error.to_string())
}

#[tauri::command]
async fn clean_orphaned_data(state: tauri::State<'_, AppState>) -> Result<usize, String> {
    let known_user_ids = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        runtime
            .accounts
            .accounts
            .iter()
            .map(|account| account.user_id)
            .collect::<std::collections::HashSet<_>>()
    };
    let data_folder = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("RM");
    tauri::async_runtime::spawn_blocking(move || {
        browser_login::clean_orphaned_browse_as_data(&data_folder, &known_user_ids)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("Orphan cleanup task failed: {error}"))?
}

#[tauri::command]
async fn clear_application_caches(state: tauri::State<'_, AppState>) -> Result<usize, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        Ok(ram_core::cached_api::clear()
            + state.friends.clear()
            + state.private_server_checks.clear()
            + state.inventory_cache.clear()
            + state.presence_cache.clear())
    })
    .await
    .map_err(|_| "Cache clearing task failed".to_string())?
}

#[tauri::command]
fn restart_app(app: tauri::AppHandle) -> Result<(), String> {
    // A restart is an exit with a code, which the exit handler cannot hold back,
    // so it is refused here while a sign-out is still saving its result.
    if app.state::<AppState>().sign_outs.is_active() {
        return Err("A sign-out is still being saved. Try again in a moment.".into());
    }
    std::env::set_var(startup::RESTARTED_ENV, "1");
    // goes through the exit event, so history is saved and shutdown cleanup runs
    app.request_restart();
    Ok(())
}

#[tauri::command]
async fn save_discord_webhook(
    state: tauri::State<'_, AppState>,
    url: String,
) -> Result<(), String> {
    if !valid_discord_webhook_url(&url) {
        return Err("Enter a valid Discord webhook URL".to_string());
    }
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        crypto::set_discord_webhook(&url)
            .map_err(|_| "Discord webhook could not be saved".to_string())?;
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        runtime.config.discord_webhook_url.clear();
        Ok(())
    })
    .await
    .map_err(|_| "Webhook save task failed".to_string())?
}

#[tauri::command]
async fn remove_discord_webhook() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        crypto::delete_discord_webhook()
            .map_err(|_| "Discord webhook could not be removed".to_string())
    })
    .await
    .map_err(|_| "Webhook removal task failed".to_string())?
}

#[tauri::command]
async fn test_discord_webhook(url: String) -> Result<(), String> {
    discord::test(url.trim().to_owned()).await
}

async fn rekey_store(
    state: tauri::State<'_, AppState>,
    password: Option<String>,
) -> Result<(), String> {
    let runtime_state = state.runtime.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = runtime_state
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        let session = runtime
            .session
            .as_ref()
            .ok_or("Unlock the account store first")?;
        let (accounts, next_session) = if session.is_legacy() {
            crypto::upgrade_v1(&runtime.accounts, session, password.as_deref())
        } else {
            crypto::rewrap(session, password.as_deref())
                .map(|session| (runtime.accounts.clone(), session))
        }
        .map_err(|_| "The store encryption could not be changed".to_string())?;
        crypto::save_rekeyed(&runtime.config.accounts_path, &accounts, &next_session)
            .map_err(|_| "The rekeyed account store could not be saved".to_string())?;
        runtime.accounts = accounts;
        runtime.session = Some(next_session);
        runtime.legacy_store = false;
        Ok::<_, String>(())
    })
    .await
    .map_err(|_| "Encryption task failed".to_string())??;
    Ok(())
}

#[tauri::command]
async fn change_password(
    state: tauri::State<'_, AppState>,
    new_password: String,
) -> Result<(), String> {
    if new_password.is_empty() {
        return Err("Enter a password before saving".to_string());
    }
    if new_password.chars().count() > 1024 {
        return Err("Password must be 1024 characters or fewer".to_string());
    }
    rekey_store(state, Some(new_password)).await
}

#[tauri::command]
async fn clear_password(state: tauri::State<'_, AppState>) -> Result<(), String> {
    rekey_store(state, None).await
}

#[tauri::command]
async fn list_private_servers(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<PrivateServerSummary>, String> {
    let original_servers = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        runtime.config.private_servers.clone()
    };
    let mut servers = original_servers.clone();
    let mut icon_urls = Vec::with_capacity(servers.len());
    for server in &mut servers {
        icon_urls.push(enrich_private_server(server).await);
    }
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        if runtime.config.private_servers != original_servers {
            return Ok(runtime
                .config
                .private_servers
                .iter()
                .enumerate()
                .map(|(index, server)| private_server_summary(index, server, String::new()))
                .collect());
        }
        if original_servers != servers {
            let mut candidate = runtime.config.clone();
            candidate.private_servers = servers.clone();
            candidate
                .save(&runtime.config_path)
                .map_err(|_| "Private server details could not be saved".to_string())?;
            runtime.config = candidate;
        }
        Ok(servers
            .iter()
            .enumerate()
            .zip(icon_urls)
            .map(|((index, server), icon_url)| private_server_summary(index, server, icon_url))
            .collect())
    })
    .await
    .map_err(|_| "Private server list task failed".to_string())?
}

async fn build_private_server(
    state: &AppState,
    name: &str,
    url: &str,
) -> Result<(PrivateServer, String), String> {
    let mut server = match parse_private_server_url(url).map_err(str::to_string)? {
        ParsedPrivateServerUrl::Direct {
            place_id,
            link_code,
        } => PrivateServer {
            name: name.to_string(),
            place_id,
            universe_id: None,
            link_code,
            access_code: String::new(),
            place_name: String::new(),
        },
        ParsedPrivateServerUrl::Share { share_code } => {
            let credential_state = state.clone();
            let cookie = tauri::async_runtime::spawn_blocking(move || {
                let runtime = credential_state.runtime.lock().map_err(|_| "Application state unavailable")?;
                let user_id = runtime.accounts.accounts.iter().find(|account| !account.cookie_expired)
                    .map(|account| account.user_id).ok_or("Refresh a working account before using a share link")?;
                account_cookie(&runtime, user_id).map_err(|_| "A working account credential is unavailable. Unlock or refresh accounts and retry")
            }).await.map_err(|_| "Private server credential task failed")??;
            let client = RobloxClient::new().map_err(|_| "Roblox client unavailable")?;
            let (place_id, universe_id, link_code, access_code) =
                api::resolve_share_link(&client, &cookie, &share_code)
                    .await
                    .map_err(|_| {
                        "The private server share link could not be resolved".to_string()
                    })?;
            PrivateServer {
                name: name.to_string(),
                place_id,
                universe_id,
                link_code,
                access_code,
                place_name: String::new(),
            }
        }
    };
    let icon_url = enrich_private_server(&mut server).await;
    Ok((server, icon_url))
}

#[tauri::command]
async fn add_private_server(
    state: tauri::State<'_, AppState>,
    name: String,
    url: String,
) -> Result<PrivateServerSummary, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err("Server name must be between 1 and 64 characters".to_string());
    }
    let (server, icon_url) = build_private_server(&state, name, &url).await?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable")?;
        let mut candidate = runtime.config.clone();
        let index = candidate.private_servers.len();
        candidate.private_servers.push(server);
        candidate
            .save(&runtime.config_path)
            .map_err(|_| "Private server could not be saved")?;
        runtime.config = candidate;
        Ok(private_server_summary(
            index,
            &runtime.config.private_servers[index],
            icon_url,
        ))
    })
    .await
    .map_err(|_| "Private server save task failed")?
}

#[tauri::command]
async fn update_private_server(
    state: tauri::State<'_, AppState>,
    index: usize,
    name: String,
    url: String,
) -> Result<PrivateServerSummary, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err("Server name must be between 1 and 64 characters".to_string());
    }
    let original = state
        .runtime
        .lock()
        .map_err(|_| "Application state unavailable")?
        .config
        .private_servers
        .get(index)
        .cloned()
        .ok_or("Private server not found")?;
    let (server, icon_url) = build_private_server(&state, name, &url).await?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable")?;
        if runtime.config.private_servers.get(index) != Some(&original) {
            return Err("Private servers changed. Refresh the list before editing again".into());
        }
        let mut candidate = runtime.config.clone();
        candidate.private_servers[index] = server;
        candidate
            .save(&runtime.config_path)
            .map_err(|_| "Private server edits could not be saved")?;
        runtime.config = candidate;
        Ok(private_server_summary(
            index,
            &runtime.config.private_servers[index],
            icon_url,
        ))
    })
    .await
    .map_err(|_| "Private server save task failed")?
}

#[tauri::command]
async fn remove_private_server(
    state: tauri::State<'_, AppState>,
    index: usize,
) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        if index >= runtime.config.private_servers.len() {
            return Err("Private server not found".to_string());
        }
        let mut candidate = runtime.config.clone();
        candidate.private_servers.remove(index);
        candidate
            .save(&runtime.config_path)
            .map_err(|_| "Private server removal could not be saved".to_string())?;
        runtime.config = candidate;
        Ok(())
    })
    .await
    .map_err(|_| "Private server removal task failed".to_string())?
}

#[tauri::command]
async fn rename_private_server(
    state: tauri::State<'_, AppState>,
    index: usize,
    name: String,
) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err("Server name must be between 1 and 64 characters".to_string());
        }
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        let server = runtime
            .config
            .private_servers
            .get_mut(index)
            .ok_or_else(|| "Private server not found".to_string())?;
        server.name = name.to_string();
        save_config(&runtime)
    })
    .await
    .map_err(|_| "Private server rename task failed".to_string())?
}

#[tauri::command]
async fn create_account_group(
    state: tauri::State<'_, AppState>,
    name: String,
) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err("Group name must be between 1 and 64 characters".to_string());
        }
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        if runtime.config.groups.contains_key(name) {
            return Err("A group with that name already exists".to_string());
        }
        runtime.config.groups.insert(
            name.to_string(),
            GroupMeta {
                color: [59, 130, 246],
                description: String::new(),
                sort_order: u32::MAX,
            },
        );
        save_config(&runtime)
    })
    .await
    .map_err(|_| "Group creation task failed".to_string())?
}

#[tauri::command]
async fn delete_account_group(
    state: tauri::State<'_, AppState>,
    name: String,
) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        let mut config = runtime.config.clone();
        let mut accounts = runtime.accounts.clone();
        config.groups.remove(name.trim());
        for account in &mut accounts.accounts {
            if account.group == name.trim() {
                account.group.clear();
            }
        }
        save_group_changes(&mut runtime, accounts, config)
    })
    .await
    .map_err(|_| "Group deletion task failed".to_string())?
}

#[tauri::command]
async fn update_account_group_meta(
    state: tauri::State<'_, AppState>,
    old_name: String,
    new_name: String,
    color: [u8; 3],
) -> Result<Vec<AccountGroupSummary>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let old_name = old_name.trim();
        let new_name = new_name.trim();
        if new_name.is_empty() || new_name.chars().count() > 64 {
            return Err("Group name must be between 1 and 64 characters".to_string());
        }
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        if old_name.is_empty() || !runtime.config.groups.contains_key(old_name) {
            return Err("Group not found".to_string());
        }
        if old_name != new_name && runtime.config.groups.contains_key(new_name) {
            return Err("A group with that name already exists".to_string());
        }
        let mut config = runtime.config.clone();
        let mut accounts = runtime.accounts.clone();
        let mut metadata = config
            .groups
            .remove(old_name)
            .ok_or_else(|| "Group not found".to_string())?;
        metadata.color = color;
        config.groups.insert(new_name.to_string(), metadata);
        for account in &mut accounts.accounts {
            if account.group == old_name {
                account.group = new_name.to_string();
            }
        }
        save_group_changes(&mut runtime, accounts, config)?;
        let mut groups = runtime
            .config
            .groups
            .iter()
            .map(|(name, meta)| AccountGroupSummary {
                name: name.clone(),
                color: meta.color,
                sort_order: meta.sort_order,
            })
            .collect::<Vec<_>>();
        groups.sort_by_key(|group| (group.sort_order, group.name.clone()));
        Ok(groups)
    })
    .await
    .map_err(|_| "Group update task failed".to_string())?
}

#[tauri::command]
fn open_account_guide() -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg("https://roblox-manager.gitbook.io/docs/guides/manage-accounts")
        .spawn()
        .map(|_| ())
        .map_err(|_| "Could not open the account guide".to_string())
}

#[tauri::command]
fn open_account_url(user_id: u64, inventory: bool) -> Result<(), String> {
    let path = if inventory { "inventory" } else { "profile" };
    let url = format!("https://www.roblox.com/users/{user_id}/{path}");
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .map_err(|error| format!("Could not open Roblox: {error}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Err("Opening Roblox is only supported on Windows".to_string())
    }
}

#[tauri::command]
async fn open_inventory_assets(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    targets: Vec<InventoryBrowserTarget>,
) -> Result<(), String> {
    if targets.is_empty() || targets.len() > 20 {
        return Err("Select between 1 and 20 inventory browser destinations".to_string());
    }

    let destinations = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        targets
            .iter()
            .map(|target| {
                let account = runtime
                    .accounts
                    .find_by_id(target.user_id)
                    .ok_or_else(|| "Account not found".to_string())?;
                let (label, url) = inventory_browser_destination(target)?;
                Ok((
                    label,
                    url,
                    format!(
                        "Roblox - {}",
                        account_summary(
                            account,
                            None,
                            &runtime.config,
                            *runtime
                                .credential_revisions
                                .get(&account.user_id)
                                .unwrap_or(&0)
                        )
                        .label
                    ),
                ))
            })
            .collect::<Result<Vec<_>, String>>()?
    };
    use tauri::Manager;
    for (label, url, title) in destinations {
        if let Some(window) = app.get_webview_window(&label) {
            window
                .set_focus()
                .map_err(|_| "The Roblox item window could not be focused".to_string())?;
            continue;
        }
        let url = url
            .parse()
            .map_err(|_| "The Roblox item URL is invalid".to_string())?;
        tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::External(url))
            .general_autofill_enabled(false)
            .title(title)
            .inner_size(1000.0, 760.0)
            .incognito(true)
            .build()
            .map_err(|_| "The Roblox item window could not be opened".to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn remove_account(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    user_id: u64,
) -> Result<(), String> {
    let state = state.inner().clone();
    let is_clean = tauri::async_runtime::spawn_blocking(move || {
        let is_credential_deleted = {
            let mut runtime = state
                .runtime
                .lock()
                .map_err(|_| "Account state unavailable".to_string())?;
            let is_deleted = commit_removal(&mut runtime, user_id, &cookie_storage::SystemVault)?;
            if runtime.config.primary_account_id == Some(user_id) {
                // a stale choice matches no account, so a failed save is harmless
                let _ = save_primary_account(&mut runtime, None);
            }
            is_deleted
        };
        let is_profile_deleted =
            browser_login::remove_browse_as_profile(&lifecycle::data_directory(), user_id).is_ok();
        Ok::<_, String>(is_credential_deleted && is_profile_deleted)
    })
    .await
    .map_err(|_| "Account removal task failed".to_string())??;
    if !is_clean {
        let _ = app.emit(
            "background-notice",
            "The account was removed, but some of its saved sign-in data remains. Close its browser window, then use Clean orphaned data in Settings.",
        );
    }
    Ok(())
}

#[tauri::command]
async fn launch_account(
    app: tauri::AppHandle,
    user_id: u64,
    place_id: u64,
    job_id: Option<String>,
    data: Option<String>,
    link_code: Option<String>,
    access_code: Option<String>,
    private_server_input: Option<String>,
) -> Result<(), String> {
    let (place_id, parsed_link_code, share_code) = launcher::parse_private_server_target(
        private_server_input.as_deref().unwrap_or_default(),
        place_id,
    )?;
    if parsed_link_code.is_some() && (link_code.is_some() || access_code.is_some()) {
        return Err(
            "Use either the private-server link field or the existing access-code fields".into(),
        );
    }
    launcher::launch(
        &app,
        launcher::LaunchRequest {
            user_id,
            place_id,
            job_id,
            data,
            link_code: parsed_link_code.or(link_code),
            access_code,
            share_code,
            overrides: launcher::LaunchOverrides::default(),
        },
    )
    .await
}

#[tauri::command]
async fn launch_private_server(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    index: usize,
    user_ids: Vec<u64>,
) -> Result<(), String> {
    if user_ids.is_empty() {
        return Err("Select at least one account before launching".to_string());
    }
    let (place_id, link_code, access_code) = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable".to_string())?;
        let server = runtime
            .config
            .private_servers
            .get(index)
            .ok_or_else(|| "Private server not found".to_string())?;
        (
            server.place_id,
            server.link_code.clone(),
            (!server.access_code.is_empty()).then(|| server.access_code.clone()),
        )
    };
    launcher::batch(
        &app,
        user_ids
            .into_iter()
            .map(|user_id| launcher::LaunchRequest {
                user_id,
                place_id,
                job_id: None,
                data: None,
                link_code: Some(link_code.clone()),
                access_code: access_code.clone(),
                share_code: None,
                overrides: launcher::LaunchOverrides::default(),
            })
            .collect(),
    )
    .await
}

#[tauri::command]
async fn fetch_account_inventory(
    state: tauri::State<'_, AppState>,
    user_id: u64,
    force_refresh: Option<bool>,
) -> Result<InventorySnapshot, String> {
    let revision = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        if !runtime.unlocked
            || runtime
                .accounts
                .find_by_id(user_id)
                .is_none_or(|account| account.cookie_expired)
        {
            return Err("Unlock the store and select a managed account".into());
        }
        *runtime.credential_revisions.get(&user_id).unwrap_or(&0)
    };
    let key = (user_id, revision);
    let gate = state.inventory_cache.key_gate(&key);
    let _gate = gate.lock().await;
    {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        if !runtime.unlocked
            || runtime
                .accounts
                .find_by_id(user_id)
                .is_none_or(|account| account.cookie_expired)
            || *runtime.credential_revisions.get(&user_id).unwrap_or(&0) != revision
        {
            return Err("The selected account changed. Reload its inventory.".into());
        }
        if !force_refresh.unwrap_or(false) {
            if let Some(items) = state.inventory_cache.get(&key) {
                return Ok(InventorySnapshot {
                    items,
                    cached: true,
                });
            }
        }
    }
    let _permit = state
        .inventory_fetches
        .acquire()
        .await
        .map_err(|_| "Inventory requests unavailable")?;
    let credential_state = state.inner().clone();
    let (cookie, current_revision) = tauri::async_runtime::spawn_blocking(move || {
        let runtime = credential_state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        Ok::<_, String>((
            account_cookie(&runtime, user_id)?,
            *runtime.credential_revisions.get(&user_id).unwrap_or(&0),
        ))
    })
    .await
    .map_err(|_| "Inventory credential task failed")??;
    if current_revision != revision {
        return Err("The selected account changed. Reload its inventory.".into());
    }
    let generation = state.inventory_cache.generation();
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable")?;
    let items = assets_api::fetch_account_inventory(&client, &cookie, user_id)
        .await
        .map_err(|_| {
            "Inventory could not be loaded. Check your connection and refresh the account."
        })?;
    drop(cookie);
    let items: Vec<_> = items
        .into_iter()
        .map(|item| InventoryItem {
            asset_id: item.asset_id,
            name: item.name,
            asset_type: item.asset_type,
            icon_url: item.icon_url,
            price_robux: item.price_robux,
        })
        .collect();
    {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        if !runtime.unlocked
            || runtime
                .accounts
                .find_by_id(user_id)
                .is_none_or(|account| account.cookie_expired)
            || *runtime.credential_revisions.get(&user_id).unwrap_or(&0) != revision
        {
            return Err(
                "The selected account changed. Select it again to reload its inventory.".into(),
            );
        }
        state.inventory_cache.insert(generation, key, items.clone());
    }
    Ok(InventorySnapshot {
        items,
        cached: false,
    })
}

#[tauri::command]
async fn search_connection_users(keyword: String) -> Result<Vec<ConnectionSearchResult>, String> {
    let client = RobloxClient::new().map_err(|error| error.to_string())?;
    let users = api::search_users(&client, &keyword)
        .await
        .map_err(|error| error.to_string())?;
    let user_ids: Vec<u64> = users.iter().map(|user| user.user_id).collect();
    let avatars: std::collections::HashMap<u64, String> =
        ram_core::cached_api::fetch_avatars(&client, &user_ids)
            .await
            .unwrap_or_default()
            .into_iter()
            .collect();
    Ok(users
        .into_iter()
        .map(|user| ConnectionSearchResult {
            user_id: user.user_id,
            username: user.username,
            display_name: user.display_name,
            avatar_url: avatars.get(&user.user_id).cloned(),
        })
        .collect())
}

#[tauri::command]
async fn refresh_account_presence(
    app: tauri::AppHandle,
    user_ids: Vec<u64>,
) -> Result<Vec<PresenceUpdate>, String> {
    background::refresh_presence(&app, user_ids).await
}

#[tauri::command]
async fn revalidate_accounts(
    app: tauri::AppHandle,
    user_ids: Vec<u64>,
) -> Result<Vec<AccountSummary>, String> {
    accounts::refresh(&app, user_ids).await
}

#[tauri::command]
async fn kill_all_accounts(state: tauri::State<'_, AppState>) -> Result<usize, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        instances::forget_relaunches(&state);
        process::kill_all_roblox()
    })
    .await
    .map_err(|_| "Roblox termination task failed".to_string())?
    .map_err(|error| error.to_string())
}

#[tauri::command]
async fn arrange_account_windows(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let options = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        runtime.config.tiling_options()
    };
    tauri::async_runtime::spawn_blocking(move || process::arrange_roblox_windows(&options))
        .await
        .map_err(|_| "Window arrangement task failed".to_string())?;
    Ok(())
}

#[tauri::command]
async fn connection_action(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    user_id: u64,
    target_user_id: u64,
    action: String,
) -> Result<(), String> {
    if user_id == 0 || target_user_id == 0 || user_id == target_user_id {
        return Err("Choose another valid player".into());
    }
    let _queue = state.joins.queue.lock().await;
    let cleanup_pending = if matches!(action.as_str(), "follow" | "unfollow") {
        join_user::check_manual_follow(&state, user_id, target_user_id).await?
    } else {
        false
    };
    if action == "follow" && cleanup_pending {
        return Err(
            "Resolve the pending temporary follow in Join user before following this player again"
                .into(),
        );
    }
    let worker = state.inner().clone();
    let (cookie, revision) = tauri::async_runtime::spawn_blocking(move || {
        let runtime = worker
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        account_cookie(&runtime, user_id).map(|cookie| {
            (
                cookie,
                *runtime.credential_revisions.get(&user_id).unwrap_or(&0),
            )
        })
    })
    .await
    .map_err(|_| "Connection credential task failed")??;
    let client = RobloxClient::new().map_err(|error| error.to_string())?;
    let friendship_action = matches!(action.as_str(), "friend" | "block");
    if friendship_action {
        state.friends.invalidate();
    }
    let result = match action.as_str() {
        "follow" => api::follow_user(&client, &cookie, target_user_id).await,
        "unfollow" => api::unfollow_user(&client, &cookie, target_user_id).await,
        "friend" => api::send_friend_request(&client, &cookie, target_user_id).await,
        "block" => api::block_user(&client, &cookie, target_user_id).await,
        _ => return Err("Unsupported connection action".to_string()),
    };
    if friendship_action {
        state.friends.invalidate();
    }
    result.map_err(|_| "Roblox could not complete the connection action. Check the account, connection, and rate limits.".to_string())?;
    if friendship_action {
        if !friends::current(&state, user_id, revision) {
            return Err(
                "The action may have completed, but this account changed. Refresh before retrying."
                    .into(),
            );
        }
        let event = if action == "block" {
            state.friends.record_action(
                (user_id, revision),
                target_user_id,
                ram_core::friends::FriendAction::Block,
            );
            discord::Event::UserBlocked
        } else {
            discord::Event::FriendRequestSent
        };
        discord::friendship(&app, event, user_id, target_user_id, false);
    }
    if action == "unfollow" && cleanup_pending {
        join_user::finish_manual_unfollow(&state, user_id, target_user_id).await?;
    }
    Ok(())
}

#[tauri::command]
async fn join_user_game(
    app: tauri::AppHandle,
    user_id: u64,
    target_user_id: u64,
) -> Result<(), String> {
    if target_user_id == 0 || user_id == target_user_id {
        return Err("Choose another player to join".into());
    }
    let state = app.state::<AppState>().inner().clone();
    let _queue = state.joins.queue.lock().await;
    let credential_state = state.clone();
    let (cookie, viewer, revision) = tauri::async_runtime::spawn_blocking(move || {
        let runtime = credential_state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        let viewers: Vec<_> = runtime
            .accounts
            .accounts
            .iter()
            .filter(|account| !account.cookie_expired)
            .map(|account| account.user_id)
            .collect();
        let viewer = background::presence_viewer(target_user_id, &viewers, user_id);
        let cookie = account_cookie(&runtime, viewer)?;
        Ok::<_, String>((
            cookie,
            viewer,
            *runtime.credential_revisions.get(&viewer).unwrap_or(&0),
        ))
    })
    .await
    .map_err(|_| "Join credential task failed")??;
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable")?;
    let presence = api::fetch_presences(&client, &cookie, &[target_user_id])
        .await
        .map_err(|_| "The target player's server could not be checked")?
        .into_iter()
        .find(|(id, _)| *id == target_user_id)
        .map(|(_, presence)| presence)
        .ok_or("The target player is not reporting a live presence")?;
    drop(cookie);
    if !friends::current(&state, viewer, revision) {
        return Err("Presence account changed. Refresh before joining.".into());
    }
    if presence.user_presence_type != 2 {
        return Err("Roblox is not reporting a joinable game for this player. They may have left or hidden their presence.".into());
    }
    let (place_id, job_id) = ram_core::session_history::server(&presence).ok_or(
        "Roblox is not reporting a valid target server. Their join privacy may be hiding it.",
    )?;
    launcher::launch(
        &app,
        launcher::LaunchRequest {
            user_id,
            place_id,
            job_id: Some(job_id),
            data: None,
            link_code: None,
            access_code: None,
            share_code: None,
            overrides: launcher::LaunchOverrides::default(),
        },
    )
    .await
}

#[tauri::command]
async fn add_account(
    app: tauri::AppHandle,
    cookie: String,
) -> Result<accounts::AdditionOutcome, String> {
    if cookie.trim().is_empty() {
        return Err("Enter a Roblox security cookie".to_string());
    }
    let observed = accounts::revision_snapshot(&app);
    let client = RobloxClient::new().map_err(|error| error.to_string())?;
    let (user_id, username, display_name) = client
        .validate_cookie(cookie.trim())
        .await
        .map_err(|_| "Roblox rejected this account credential".to_string())?;
    let mut account = Account::new(user_id, username, display_name);
    account.last_validated = Some(chrono::Utc::now());
    accounts::stage_addition(&app, cookie.trim(), account, &observed).await
}

#[tauri::command]
async fn add_account_anyway(
    app: tauri::AppHandle,
    cookie: String,
    username: String,
) -> Result<accounts::AdditionOutcome, String> {
    if cookie.trim().is_empty() || username.trim().is_empty() {
        return Err("Enter both the cookie and Roblox username".to_string());
    }
    let observed = accounts::revision_snapshot(&app);
    let client = RobloxClient::new().map_err(|error| error.to_string())?;
    let candidates = api::search_users(&client, username.trim())
        .await
        .map_err(|_| "Roblox username lookup failed".to_string())?;
    let candidate = candidates
        .into_iter()
        .find(|user| user.username.eq_ignore_ascii_case(username.trim()))
        .ok_or_else(|| "That Roblox username could not be found".to_string())?;
    let mut account = Account::new(
        candidate.user_id,
        candidate.username,
        candidate.display_name,
    );
    account.cookie_expired = true;
    accounts::stage_addition(&app, cookie.trim(), account, &observed).await
}

#[tauri::command]
async fn login_and_add_account(
    app: tauri::AppHandle,
) -> Result<Option<accounts::AdditionOutcome>, String> {
    let cookie = login::capture_cookie(&app).await?;
    let Some(cookie) = cookie else {
        return Ok(None);
    };
    let observed = accounts::revision_snapshot(&app);
    let client = RobloxClient::new().map_err(|error| error.to_string())?;
    let (user_id, username, display_name) = client
        .validate_cookie(&cookie)
        .await
        .map_err(|_| "Roblox rejected this account credential".to_string())?;
    let mut account = Account::new(user_id, username, display_name);
    account.last_validated = Some(chrono::Utc::now());
    accounts::stage_addition(&app, &cookie, account, &observed)
        .await
        .map(Some)
}

fn browse_destination(
    user_id: u64,
    inventory: bool,
    profile_user_id: Option<u64>,
) -> Result<Option<String>, String> {
    if user_id == 0 || profile_user_id == Some(0) || (inventory && profile_user_id.is_some()) {
        return Err("Choose a valid account and one browser destination".into());
    }
    Ok(if let Some(target) = profile_user_id {
        Some(format!("https://www.roblox.com/users/{target}/profile"))
    } else if inventory {
        Some(format!("https://www.roblox.com/users/{user_id}/inventory"))
    } else {
        None
    })
}

#[tauri::command]
async fn browse_as_account(
    state: tauri::State<'_, AppState>,
    user_id: u64,
    inventory: bool,
    profile_user_id: Option<u64>,
) -> Result<(), String> {
    let destination = browse_destination(user_id, inventory, profile_user_id)?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (cookie, label) = {
            let runtime = state
                .runtime
                .lock()
                .map_err(|_| "Account state unavailable".to_string())?;
            ensure_enabled(&runtime.accounts, user_id)?;
            let account = runtime
                .accounts
                .find_by_id(user_id)
                .ok_or_else(|| "Account not found".to_string())?;
            (
                account_cookie(&runtime, user_id)?,
                account_summary(
                    account,
                    None,
                    &runtime.config,
                    *runtime
                        .credential_revisions
                        .get(&account.user_id)
                        .unwrap_or(&0),
                )
                .label,
            )
        };
        let profile_dir = std::env::var_os("APPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("RM")
            .join("webview_browse_as")
            .join(user_id.to_string());
        browser_login::spawn_browse_as_to(profile_dir, cookie, label, destination)
    })
    .await
    .map_err(|_| "Browser launch task failed".to_string())??;
    Ok(())
}

fn preset_data_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("RM")
}

fn preset_summary(index: usize, preset: &LaunchPreset, icon_url: String) -> LaunchPresetSummary {
    LaunchPresetSummary {
        index,
        name: preset.name.clone(),
        place_id: preset.place_id,
        icon_url,
        job_id: preset.job_id.clone(),
        data: preset.data.clone(),
        tag_ids: preset.tag_ids.clone(),
        privacy_mode: preset.privacy_mode,
        multi_instance_enabled: preset.multi_instance_enabled,
        auto_arrange_windows: preset.auto_arrange_windows,
    }
}

async fn fetch_preset_icon(place_id: u64) -> String {
    let client = match RobloxClient::new() {
        Ok(client) => client,
        Err(_) => return String::new(),
    };
    let universe_id =
        match ram_core::cached_api::resolve_place_universe(&client, "", place_id).await {
            Ok(universe_id) => universe_id,
            Err(_) => return String::new(),
        };
    match ram_core::cached_api::fetch_game_icons(&client, "", &[universe_id]).await {
        Ok(icons) => icons
            .into_iter()
            .next()
            .map(|(_, icon_url)| icon_url)
            .unwrap_or_default(),
        Err(_) => String::new(),
    }
}

fn load_preset_entries() -> Result<ram_core::presets::LoadedPresets, String> {
    ram_core::presets::load_all(&preset_data_dir()).map_err(|error| error.to_string())
}

#[tauri::command]
async fn list_launch_presets() -> Result<Vec<LaunchPresetSummary>, String> {
    let (presets, _) = load_preset_entries()?;
    let mut summaries = Vec::with_capacity(presets.len());
    for (index, (_, preset)) in presets.iter().enumerate() {
        summaries.push(preset_summary(
            index,
            preset,
            fetch_preset_icon(preset.place_id).await,
        ));
    }
    Ok(summaries)
}

#[tauri::command]
async fn save_launch_preset(
    state: tauri::State<'_, AppState>,
    name: String,
    place_id: u64,
    job_id: Option<String>,
    data: Option<String>,
    tag_ids: Option<Vec<String>>,
    privacy_mode: Option<bool>,
    multi_instance_enabled: Option<bool>,
    auto_arrange_windows: Option<bool>,
) -> Result<(), String> {
    let tag_ids = tag_ids.unwrap_or_default();
    {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        ram_core::account_tags::validate_ids(&runtime.accounts, &tag_ids)
            .map_err(|error| error.to_string())?;
    }
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() || trimmed_name.chars().count() > 80 {
        return Err("Preset name must be between 1 and 80 characters".to_string());
    }
    if place_id == 0 {
        return Err("Enter a valid Roblox place ID".to_string());
    }
    let preset = LaunchPreset {
        name: trimmed_name.to_string(),
        place_id,
        job_id: job_id.filter(|value| !value.trim().is_empty()),
        data: data.filter(|value| !value.trim().is_empty()),
        tag_ids,
        privacy_mode,
        multi_instance_enabled,
        auto_arrange_windows,
    };
    tauri::async_runtime::spawn_blocking(move || {
        ram_core::presets::save(&preset_data_dir(), &preset, None)
            .map(|_| ())
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|_| "Preset save task failed".to_string())?
}

#[tauri::command]
async fn update_launch_preset(
    state: tauri::State<'_, AppState>,
    index: usize,
    name: String,
    place_id: u64,
    job_id: Option<String>,
    data: Option<String>,
    tag_ids: Option<Vec<String>>,
    privacy_mode: Option<bool>,
    multi_instance_enabled: Option<bool>,
    auto_arrange_windows: Option<bool>,
) -> Result<LaunchPresetSummary, String> {
    let tag_ids = tag_ids.unwrap_or_default();
    {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        ram_core::account_tags::validate_ids(&runtime.accounts, &tag_ids)
            .map_err(|error| error.to_string())?;
    }
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() || trimmed_name.chars().count() > 80 {
        return Err("Preset name must be between 1 and 80 characters".to_string());
    }
    if place_id == 0 {
        return Err("Enter a valid Roblox place ID".to_string());
    }
    let preset = LaunchPreset {
        name: trimmed_name.to_string(),
        place_id,
        job_id: job_id.filter(|value| !value.trim().is_empty()),
        data: data.filter(|value| !value.trim().is_empty()),
        tag_ids,
        privacy_mode,
        multi_instance_enabled,
        auto_arrange_windows,
    };
    let saved = preset.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (presets, _) = load_preset_entries()?;
        let (path, _) = presets.get(index).ok_or("Preset not found")?;
        ram_core::presets::save(&preset_data_dir(), &saved, Some(path))
            .map(|_| ())
            .map_err(|_| "Preset could not be saved".to_string())
    })
    .await
    .map_err(|_| "Preset save task failed")??;
    Ok(preset_summary(
        index,
        &preset,
        fetch_preset_icon(preset.place_id).await,
    ))
}

#[tauri::command]
async fn remove_launch_preset(index: usize) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (presets, _) = load_preset_entries()?;
        let (path, _) = presets
            .get(index)
            .ok_or_else(|| "Preset not found".to_string())?;
        ram_core::presets::delete(path).map_err(|error| error.to_string())
    })
    .await
    .map_err(|_| "Preset deletion task failed".to_string())?
}

#[tauri::command]
async fn launch_launch_preset(
    app: tauri::AppHandle,
    index: usize,
    user_ids: Vec<u64>,
) -> Result<(), String> {
    let preset = tauri::async_runtime::spawn_blocking(move || {
        let (presets, _) = load_preset_entries()?;
        presets
            .get(index)
            .map(|(_, preset)| preset.clone())
            .ok_or_else(|| "Preset not found".to_string())
    })
    .await
    .map_err(|_| "Preset loading task failed")??;
    let user_ids = if preset.tag_ids.is_empty() {
        user_ids
    } else {
        let state = app.state::<AppState>();
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        if !runtime.unlocked {
            return Err("Unlock accounts before launching".into());
        }
        let mut matching =
            ram_core::account_tags::matching_accounts(&runtime.accounts, &preset.tag_ids)
                .map_err(|error| error.to_string())?;
        matching.retain(|user_id| ensure_enabled(&runtime.accounts, *user_id).is_ok());
        matching
    };
    if user_ids.is_empty() {
        return Err("No accounts selected or matching this preset's tags".to_string());
    }
    launcher::batch(
        &app,
        user_ids
            .into_iter()
            .map(|user_id| launcher::LaunchRequest {
                user_id,
                place_id: preset.place_id,
                job_id: preset.job_id.clone(),
                data: preset.data.clone(),
                link_code: None,
                access_code: None,
                share_code: None,
                overrides: launcher::LaunchOverrides {
                    privacy_mode: preset.privacy_mode,
                    multi_instance_enabled: preset.multi_instance_enabled,
                    auto_arrange_windows: preset.auto_arrange_windows,
                },
            })
            .collect(),
    )
    .await
}

fn presence_kind(presence: &Presence) -> &'static str {
    match presence.user_presence_type {
        1..=3 => "online",
        _ => "neutral",
    }
}

#[tauri::command(async)]
fn list_account_group_colors(
    state: tauri::State<'_, AppState>,
) -> Result<std::collections::HashMap<String, [u8; 3]>, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable".to_string())?;
    Ok(runtime
        .config
        .groups
        .iter()
        .map(|(name, meta)| (name.clone(), meta.color))
        .collect())
}

#[tauri::command(async)]
fn list_account_groups(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<AccountGroupSummary>, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable".to_string())?;
    let mut groups = runtime
        .config
        .groups
        .iter()
        .map(|(name, meta)| AccountGroupSummary {
            name: name.clone(),
            color: meta.color,
            sort_order: meta.sort_order,
        })
        .collect::<Vec<_>>();
    groups.sort_by_key(|group| (group.sort_order, group.name.clone()));
    Ok(groups)
}

#[tauri::command]
async fn reorder_account_groups(
    state: tauri::State<'_, AppState>,
    names: Vec<String>,
) -> Result<Vec<AccountGroupSummary>, String> {
    let state_clone = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state_clone
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        for (sort_order, name) in names.iter().enumerate() {
            if let Some(group) = runtime.config.groups.get_mut(name) {
                group.sort_order = sort_order as u32;
            }
        }
        save_config(&runtime)
    })
    .await
    .map_err(|_| "Group ordering task failed".to_string())??;
    list_account_groups(state)
}

#[tauri::command]
async fn search_groups(keyword: String) -> Result<Vec<GroupSearchResultDto>, String> {
    let keyword = keyword.trim().to_string();
    if keyword.is_empty() {
        return Err("Enter a group name to search".to_string());
    }
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable".to_string())?;
    group_api::search_groups(&client, &keyword)
        .await
        .map(|groups| {
            groups
                .into_iter()
                .map(|group| GroupSearchResultDto {
                    id: group.id,
                    name: group.name,
                    description: group.description,
                    member_count: group.member_count,
                    has_verified_badge: group.has_verified_badge,
                })
                .collect()
        })
        .map_err(|_| "Roblox group search failed".to_string())
}

#[tauri::command]
async fn load_group(group_id: u64, user_ids: Vec<u64>) -> Result<GroupWorkspaceDto, String> {
    if group_id == 0 {
        return Err("Enter a valid Roblox group ID".to_string());
    }
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable".to_string())?;
    let group = ram_core::cached_api::fetch_group(&client, group_id)
        .await
        .map_err(|_| "Roblox group could not be loaded".to_string())?;
    let icon_data_url = ram_core::cached_api::fetch_group_icon(&client, group_id)
        .await
        .ok()
        .flatten()
        .map(|bytes| {
            format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )
        });
    let mut memberships = Vec::new();
    for user_id in user_ids {
        if let Ok(membership) = group_api::fetch_membership(&client, group_id, user_id).await {
            memberships.push(group_membership_dto(&membership));
        }
    }
    Ok(GroupWorkspaceDto {
        group: group_info_dto(&group),
        icon_data_url,
        memberships,
    })
}

#[tauri::command]
async fn change_group_membership(
    state: tauri::State<'_, AppState>,
    group_id: u64,
    join: bool,
    user_ids: Vec<u64>,
) -> Result<Vec<GroupMembershipResultDto>, String> {
    let accounts = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        if !runtime.unlocked {
            return Err("Unlock the account store before managing groups".to_string());
        }
        user_ids
            .into_iter()
            .map(|user_id| {
                runtime
                    .accounts
                    .find_by_id(user_id)
                    .map(|_| user_id)
                    .ok_or_else(|| "Selected account is no longer available".to_string())
            })
            .collect::<Result<Vec<_>, String>>()?
    };
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable".to_string())?;
    let mut results = Vec::with_capacity(accounts.len());
    for user_id in accounts {
        let cookie = {
            let runtime = state
                .runtime
                .lock()
                .map_err(|_| "Account state unavailable".to_string())?;
            account_cookie(&runtime, user_id)
        };
        let (ok, challenge) = match cookie {
            Ok(cookie) => {
                match group_api::change_membership(&client, &cookie, group_id, user_id, join).await
                {
                    Ok(()) => (true, false),
                    Err(ram_core::CoreError::RobloxApi { message, .. }) => {
                        (false, message.to_lowercase().contains("challenge"))
                    }
                    Err(_) => (false, false),
                }
            }
            Err(_) => (false, false),
        };
        if ok {
            ram_core::cached_api::invalidate_group(group_id);
        }
        results.push(GroupMembershipResultDto {
            user_id,
            join,
            ok,
            challenge,
            message: (!ok).then(|| {
                if challenge {
                    "Roblox requires additional verification".to_string()
                } else {
                    "The group membership request failed".to_string()
                }
            }),
        });
    }
    Ok(results)
}

#[tauri::command]
async fn open_group_challenge(
    state: tauri::State<'_, AppState>,
    group_id: u64,
    user_id: u64,
) -> Result<(), String> {
    let (cookie, label) = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable".to_string())?;
        ensure_enabled(&runtime.accounts, user_id)?;
        let account = runtime
            .accounts
            .find_by_id(user_id)
            .ok_or_else(|| "Account not found".to_string())?;
        (
            account_cookie(&runtime, user_id)?,
            account_summary(
                account,
                None,
                &runtime.config,
                *runtime
                    .credential_revisions
                    .get(&account.user_id)
                    .unwrap_or(&0),
            )
            .label,
        )
    };
    let profile_dir = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("RM")
        .join("webview_browse_as")
        .join(user_id.to_string());
    let destination = format!("https://www.roblox.com/communities/{group_id}");
    tauri::async_runtime::spawn_blocking(move || {
        browser_login::spawn_browse_as_to(profile_dir, cookie, label, Some(destination))
    })
    .await
    .map_err(|_| "Browser launch task failed".to_string())??;
    Ok(())
}

#[cfg(test)]
mod command_threading_tests {
    #[test]
    fn commands_that_lock_state_never_run_on_the_window_thread() {
        for source in [
            include_str!("main.rs"),
            include_str!("accounts.rs"),
            include_str!("join_user.rs"),
            include_str!("private_servers.rs"),
        ] {
            // a plain attribute on a non-async fn runs it on the thread that draws the window
            for block in source
                .lines()
                .collect::<Vec<_>>()
                .join("\n")
                .split("#[tauri::command]\n")
                .skip(1)
            {
                let signature = block.split('{').next().unwrap_or_default();
                assert!(
                    signature.contains("async fn") || !signature.contains("tauri::State"),
                    "{signature}"
                );
            }
        }
    }
}

#[cfg(test)]
mod logging_tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct SharedOutput(Arc<Mutex<Vec<u8>>>);

    impl Write for SharedOutput {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .expect("test output lock")
                .extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn console_and_file_receive_the_same_redacted_diagnostics() {
        let console = Arc::new(Mutex::new(Vec::new()));
        let file = Arc::new(Mutex::new(Vec::new()));
        let console_output = Arc::clone(&console);
        let file_output = Arc::clone(&file);
        let writer = (move || SharedOutput(Arc::clone(&file_output))).and(ColoredConsole {
            inner: move || SharedOutput(Arc::clone(&console_output)),
            enabled: true,
        });
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_writer(Scrubbed(writer))
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(
                "Synthetic diagnostic .ROBLOSECURITY={} gameinfo:{} x-csrf-token={}",
                "synthetic-cookie",
                "synthetic-ticket",
                "synthetic-csrf"
            );
        });
        let console = console.lock().expect("test output lock");
        let file = file.lock().expect("test output lock");
        let console = String::from_utf8_lossy(&console);
        let text = String::from_utf8_lossy(&file);
        assert_eq!(console.replace("\x1b[33m", "").replace("\x1b[0m", ""), text);
        assert!(console.contains("\x1b[33mWARN\x1b[0m"));
        assert!(!text.contains('\x1b'));
        assert!(text.contains("Synthetic diagnostic"));
        assert_eq!(text.matches("<redacted>").count(), 3);
        for secret in ["synthetic-cookie", "synthetic-ticket", "synthetic-csrf"] {
            assert!(!text.contains(secret));
            assert!(!console.contains(secret));
        }
    }

    fn captured_levels(
        level: LogLevel,
        override_filter: Option<&str>,
        colored: bool,
    ) -> (String, String) {
        let console = Arc::new(Mutex::new(Vec::new()));
        let file = Arc::new(Mutex::new(Vec::new()));
        let console_output = Arc::clone(&console);
        let file_output = Arc::clone(&file);
        let writer = (move || SharedOutput(Arc::clone(&file_output))).and(ColoredConsole {
            inner: move || SharedOutput(Arc::clone(&console_output)),
            enabled: colored,
        });
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_env_filter(target_filter(
                level,
                &ram_core::models::default_log_targets(),
                override_filter,
            ))
            .with_writer(Scrubbed(writer))
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            tracing::trace!(target: "ram_core::logging_test", "synthetic trace");
            tracing::debug!(target: "ram_core::logging_test", "synthetic debug");
            tracing::info!(target: "ram_core::logging_test", "synthetic info");
            tracing::warn!(target: "rm_tauri::logging_test", "synthetic warn");
            tracing::error!(target: "rm_tauri::logging_test", "synthetic error");
        });
        let console_text = String::from_utf8(console.lock().unwrap().clone()).unwrap();
        let file_text = String::from_utf8(file.lock().unwrap().clone()).unwrap();
        (console_text, file_text)
    }

    #[test]
    fn selected_crates_keep_dependency_debug_noise_out() {
        let output = Arc::new(Mutex::new(Vec::new()));
        let writer = output.clone();
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_env_filter(target_filter(
                LogLevel::Debug,
                &ram_core::models::default_log_targets(),
                None,
            ))
            .with_writer(move || SharedOutput(writer.clone()))
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            tracing::debug!(target: "ram_core::api", "app diagnostic");
            tracing::debug!(target: "h2::codec", "dependency debug");
            tracing::warn!(target: "h2::codec", "dependency warning");
        });
        let text = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        assert_eq!(text.contains("app diagnostic"), cfg!(debug_assertions));
        assert!(!text.contains("dependency debug"));
        assert!(text.contains("dependency warning"));
        let targets = logging_targets();
        assert!(targets.contains(&"ram_core".into()));
        assert!(targets.contains(&"rm_tauri".into()));
        assert!(targets.contains(&"h2".into()));
        assert!(targets.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn all_severity_levels_have_console_colors_and_plain_files() {
        let (console, file) = captured_levels(LogLevel::Info, Some("trace"), true);
        for (color, level) in [
            ("35", "TRACE"),
            ("36", "DEBUG"),
            ("32", "INFO"),
            ("33", "WARN"),
            ("31", "ERROR"),
        ] {
            assert!(console.contains(&format!("\x1b[{color}m{level}\x1b[0m")));
            assert!(file.contains(level));
        }
        assert!(!file.contains('\x1b'));
        let (plain_console, plain_file) = captured_levels(LogLevel::Info, Some("trace"), false);
        assert_eq!(plain_console, plain_file);
    }

    #[test]
    fn configured_levels_filter_core_and_host_events_with_explicit_overrides() {
        for level in [
            LogLevel::Error,
            LogLevel::Warn,
            LogLevel::Info,
            LogLevel::Debug,
            LogLevel::Trace,
        ] {
            let (_, output) = captured_levels(level, None, false);
            let effective = level.clamp_for_profile();
            assert!(output.contains("synthetic error"));
            assert_eq!(
                output.contains("synthetic warn"),
                effective != LogLevel::Error
            );
            assert_eq!(
                output.contains("synthetic info"),
                matches!(
                    effective,
                    LogLevel::Info | LogLevel::Debug | LogLevel::Trace
                )
            );
            assert_eq!(
                output.contains("synthetic debug"),
                matches!(effective, LogLevel::Debug | LogLevel::Trace)
            );
            assert_eq!(
                output.contains("synthetic trace"),
                effective == LogLevel::Trace
            );
        }
        let (_, override_output) = captured_levels(LogLevel::Error, Some("trace"), false);
        assert!(override_output.contains("synthetic trace"));
        let (_, invalid_override) = captured_levels(LogLevel::Warn, Some("[invalid"), false);
        assert!(invalid_override.contains("synthetic warn"));
        assert!(!invalid_override.contains("synthetic info"));
    }
}

#[cfg(test)]
mod account_presentation_tests {
    use super::*;

    #[test]
    fn anonymisation_hides_names_and_avatars_without_changing_identity() {
        let mut account = Account::new(42, "SyntheticUser".into(), "Synthetic Name".into());
        account.alias = "Private alias".into();
        account.avatar_url = "https://example.invalid/avatar.png".into();
        let config = AppConfig {
            anonymize_names: true,
            ..AppConfig::default()
        };
        let summary = account_summary(&account, None, &config, 3);
        assert_eq!(summary.credential_revision, 3);
        assert_eq!(summary.user_id, 42);
        assert_eq!(summary.username, "Account 42");
        assert_eq!(summary.display_name, "Account 42");
        assert!(summary.alias.is_empty());
        assert!(summary.avatar_url.is_empty());
        assert_eq!(account.username, "SyntheticUser");
    }
}

fn main() {
    let is_demo_requested = std::env::args().any(|argument| argument == "--demo");
    #[cfg(debug_assertions)]
    if cfg!(rm_demo) || is_demo_requested {
        demo::run();
        return;
    }
    if is_demo_requested {
        eprintln!("Demo mode is only available in debug builds");
        std::process::exit(1);
    }
    let is_dry_requested = std::env::args().any(|argument| argument == "--dry")
        || std::env::var("RM_DRY").is_ok_and(|value| value == "1");
    if is_dry_requested {
        // a release build must not start normally when asked for a dry run
        if !cfg!(debug_assertions) {
            eprintln!("Dry mode is only available in debug builds");
            std::process::exit(1);
        }
        ram_core::storage::enable_dry_run();
    }
    let is_dry = ram_core::storage::is_dry_run();
    let app_state = AppState::default();
    let log_level = app_state
        .runtime
        .lock()
        .map(|runtime| (runtime.config.log_level, runtime.config.log_targets.clone()))
        .unwrap_or_default();
    init_logging(log_level.0, &log_level.1);
    if let Some(folder) = std::env::var_os("APPDATA").filter(|_| !is_dry) {
        crash::install(PathBuf::from(folder).join("RM"));
    }
    tracing::info!(
        event = "startup",
        version = env!("CARGO_PKG_VERSION"),
        profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        "RM Tauri process started"
    );

    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == browser_login::BROWSE_AS_FLAG {
        let code = browser_login::run_browse_as_child(
            std::path::PathBuf::from(&args[2]),
            args.get(3).cloned().unwrap_or_default(),
            args.get(4).cloned(),
        );
        std::process::exit(code);
    }
    let launched_by_windows = args
        .iter()
        .any(|argument| argument == startup::STARTUP_FLAG);
    let restarted = std::env::var_os(startup::RESTARTED_ENV).is_some();
    // after the browse-as branch, which is RM starting itself
    if !is_dry && !launched_by_windows && !restarted && process::request_hidden_instance() {
        return;
    }
    if !is_dry {
        browser_login::remove_handoff_leftovers(&lifecycle::data_directory());
    }
    let mut context = tauri::generate_context!();
    if let Some(window) = context
        .config_mut()
        .app
        .windows
        .iter_mut()
        .find(|window| window.label == "main")
    {
        window.create = false;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(app_state)
        .manage(asset_manager::AssetManager::default())
        .setup(move |app| {
            app.manage(webview_recovery::RecoveryState::default());
            let configuration = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == "main")
                .ok_or("Main window configuration unavailable")?;
            // a throwaway profile keeps a dry run out of the real interface storage
            let profile = if is_dry {
                std::env::temp_dir().join(format!("rm-dry-{}", std::process::id()))
            } else {
                app.path().app_local_data_dir()?.join("interface-webview")
            };
            let (capture_protected, start_minimised) = {
                let state = app.state::<AppState>();
                let runtime = state
                    .runtime
                    .lock()
                    .map_err(|_| "Application state unavailable")?;
                (
                    runtime.config.hide_from_screen_capture,
                    runtime.config.start_minimised,
                )
            };
            let hidden =
                !is_dry && startup::starts_hidden(launched_by_windows, restarted, start_minimised);
            let show_requests = hidden.then(|| tray::listen(app.handle()));
            let mut builder =
                tauri::WebviewWindowBuilder::from_config(app.handle(), configuration)?
                    .content_protected(capture_protected)
                    .visible(!hidden)
                    .data_directory(profile);
            if benchmark::event_name().is_some() {
                builder = builder.initialization_script("window.__RM_BENCHMARK__ = true;");
            }
            let window = builder.build()?;
            webview_recovery::monitor(app.handle(), &window)?;
            if is_dry {
                window.set_title("Roblox Manager - Dry run")?;
                app.manage(background::BackgroundTasks::idle());
                return Ok(());
            }
            if let Some(show_requests) = show_requests {
                let started = show_requests
                    .and_then(|requested| tray::start_hidden(app.handle(), &requested));
                if let Err(error) = started {
                    tracing::warn!(%error, "Could not start minimised; showing the window");
                    window.show()?;
                }
            }
            if let Err(error) = startup::refresh() {
                tracing::warn!(%error, "Windows startup entry could not be refreshed");
            }
            app.manage(background::start(app.handle()));
            match watchdog::start(app.handle()) {
                Ok(watchdog) => {
                    app.manage(watchdog);
                }
                Err(error) => tracing::warn!(%error, "Freeze watchdog could not start"),
            }
            Ok(())
        })
        .invoke_handler(dry_run::guard(tauri::generate_handler![
            logging_targets,
            community::load_group_announcements,
            community::load_group_forum_categories,
            community::load_group_forum_posts,
            community::load_group_forum_comments,
            friends::get_friends,
            friends::get_friend_requests,
            friends::get_friend_details,
            friends::friend_action,
            friends::join_friend_game,
            join_user::join_user_accounts,
            join_user::cancel_user_join,
            join_user::get_join_cleanups,
            join_user::retry_join_cleanup,
            join_user::reset_join_cleanup_journal,
            history::get_session_history,
            history::set_history_persistence,
            history::clear_session_history,
            benchmark::benchmark_ready,
            asset_manager::list_asset_workspace,
            asset_manager::add_asset_files,
            asset_manager::upload_assets,
            asset_manager::change_asset_queue,
            asset_manager::list_asset_universes,
            asset_manager::list_asset_creators,
            asset_manager::update_asset_row,
            asset_manager::list_asset_creations,
            asset_manager::grant_asset_access,
            asset_manager::reveal_asset_file,
            instances::list_instances,
            instances::get_resource_monitor_settings,
            instances::save_resource_monitor_settings,
            client_settings::get_client_launch_settings,
            client_settings::save_client_launch_settings,
            instances::focus_instance,
            instances::kill_instance,
            accounts::confirm_account_addition,
            accounts::cancel_account_addition,
            roblox_settings::change_display_names,
            roblox_settings::check_roblox_display_name,
            roblox_settings::get_roblox_privacy,
            roblox_settings::change_roblox_privacy,
            discord::get_discord_notifications,
            discord::get_discord_destination_origins,
            discord::open_discord_channel,
            discord::reset_discord_notifications,
            discord::save_discord_notifications,
            launcher::launch_accounts,
            lifecycle::startup_status,
            lifecycle::acknowledge_startup,
            lifecycle::migrate_legacy_data,
            lifecycle::reset_account_store,
            lifecycle::check_release_update,
            lifecycle::skip_release_update,
            lifecycle::install_release_update,
            lifecycle::open_release_page,
            list_accounts,
            account_export::export_accounts,
            store_status,
            create_device_store,
            unlock_device,
            unlock_password,
            get_settings,
            browse_roblox_directory,
            save_settings,
            set_startup_with_windows,
            clean_privacy_now,
            enable_multi_instance,
            force_release_multi_instance,
            arrange_settings_windows,
            rotate_mac_address,
            open_data_folder,
            open_presets_folder,
            clean_orphaned_data,
            clear_application_caches,
            restart_app,
            save_discord_webhook,
            remove_discord_webhook,
            test_discord_webhook,
            discord::save_discord_destination,
            discord::remove_discord_destination,
            discord::test_discord_destination,
            change_password,
            clear_password,
            update_account_alias,
            toggle_account_pin,
            set_primary_account,
            set_account_disabled,
            update_account_group,
            accounts::list_account_tags,
            accounts::copy_account_cookie,
            accounts::sign_out_account_sessions,
            accounts::save_account_tag,
            accounts::delete_account_tag,
            accounts::assign_account_tags,
            reorder_accounts,
            update_player_path,
            create_account_group,
            delete_account_group,
            update_account_group_meta,
            open_account_url,
            open_account_guide,
            open_inventory_assets,
            remove_account,
            launch_account,
            list_private_servers,
            private_servers::check_private_server,
            private_servers::cached_private_server_players,
            private_servers::set_private_server_players_active,
            private_servers::cached_private_server_checks,
            add_private_server,
            remove_private_server,
            rename_private_server,
            update_private_server,
            launch_private_server,
            fetch_account_inventory,
            search_connection_users,
            refresh_account_presence,
            revalidate_accounts,
            kill_all_accounts,
            arrange_account_windows,
            connection_action,
            join_user_game,
            add_account,
            add_account_anyway,
            login_and_add_account,
            browse_as_account,
            launcher::open_account_home,
            list_launch_presets,
            save_launch_preset,
            update_launch_preset,
            remove_launch_preset,
            launch_launch_preset,
            list_account_group_colors,
            list_account_groups,
            reorder_account_groups,
            search_groups,
            load_group,
            change_group_membership,
            open_group_challenge
        ]))
        .build(context)
        .expect("error while building RM")
        .run(move |app, event| match event {
            tauri::RunEvent::ExitRequested {
                api, code: None, ..
            } if app
                .state::<webview_recovery::RecoveryState>()
                .is_recovering() =>
            {
                api.prevent_exit();
            }
            // a sign-out saves the login Roblox replaced once it answers
            tauri::RunEvent::ExitRequested {
                api, code: None, ..
            } if app.state::<AppState>().sign_outs.hold_exit() => {
                api.prevent_exit();
            }
            tauri::RunEvent::Exit if !is_dry => {
                app.state::<background::BackgroundTasks>().stop();
                let state = app.state::<AppState>().inner().clone();
                let _ = tauri::async_runtime::block_on(history::flush(&state));
                instances::shutdown(&app.state::<AppState>());
                client_settings::restore_on_exit(&app.state::<AppState>());
            }
            _ => {}
        });
}
