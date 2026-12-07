use crate::state::AppState;
use ram_core::{crypto, models::ModerationInfo, storage};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::Duration};
use tauri::{Emitter, Manager};

static DELIVERY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static SETTINGS_IO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const BLUE: u32 = 0x3E63F6;
const GREEN: u32 = 0x3FB27F;
const AMBER: u32 = 0xE0A93E;
const RED: u32 = 0xE0555A;
const GREY: u32 = 0x8A8A93;
const LISTED_ACCOUNTS: usize = 10;
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(6);

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Event {
    ModerationDetected,
    BatchLaunchFinished,
    HomeLaunchRequested,
    SessionExpired,
    LaunchFailed,
    ClientExited,
    FriendRequestReceived,
    FriendRequestSent,
    FriendAdded,
    FriendRemoved,
    FriendRequestDeclined,
    UserBlocked,
    ResourceLimitExceeded,
}

impl Event {
    const ALL: [Self; 12] = [
        Self::ModerationDetected,
        Self::BatchLaunchFinished,
        Self::SessionExpired,
        Self::LaunchFailed,
        Self::ClientExited,
        Self::FriendRequestReceived,
        Self::FriendRequestSent,
        Self::FriendAdded,
        Self::FriendRemoved,
        Self::FriendRequestDeclined,
        Self::UserBlocked,
        Self::ResourceLimitExceeded,
    ];
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    id: String,
    name: String,
    enabled: bool,
    events: Vec<Event>,
}

impl Destination {
    fn new(id: String, name: String) -> Self {
        Self {
            id,
            name,
            enabled: true,
            events: Event::ALL.to_vec(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationSettings {
    enabled: bool,
    moderation_detected: bool,
    batch_launch_finished: bool,
    session_expired: bool,
    launch_failed: bool,
    client_exited: bool,
    friend_request_received: bool,
    friend_request_sent: bool,
    friend_added: bool,
    friend_removed: bool,
    friend_request_declined: bool,
    user_blocked: bool,
    resource_limit_exceeded: bool,
    destinations: Vec<Destination>,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            moderation_detected: true,
            batch_launch_finished: true,
            session_expired: false,
            launch_failed: false,
            client_exited: false,
            friend_request_received: false,
            friend_request_sent: false,
            friend_added: false,
            friend_removed: false,
            friend_request_declined: false,
            user_blocked: false,
            resource_limit_exceeded: false,
            destinations: Vec::new(),
        }
    }
}

impl NotificationSettings {
    fn friendship_sources(&self) -> (bool, bool) {
        (
            !self.routes(Event::FriendAdded).is_empty()
                || !self.routes(Event::FriendRemoved).is_empty(),
            !self.routes(Event::FriendRequestReceived).is_empty(),
        )
    }

    fn routes(&self, event: Event) -> Vec<&Destination> {
        let enabled = match event {
            Event::ModerationDetected => self.moderation_detected,
            Event::BatchLaunchFinished => self.batch_launch_finished,
            // Keep older preference files readable without delivering this retired event.
            Event::HomeLaunchRequested => false,
            Event::SessionExpired => self.session_expired,
            Event::LaunchFailed => self.launch_failed,
            Event::ClientExited => self.client_exited,
            Event::FriendRequestReceived => self.friend_request_received,
            Event::FriendRequestSent => self.friend_request_sent,
            Event::FriendAdded => self.friend_added,
            Event::FriendRemoved => self.friend_removed,
            Event::FriendRequestDeclined => self.friend_request_declined,
            Event::UserBlocked => self.user_blocked,
            Event::ResourceLimitExceeded => self.resource_limit_exceeded,
        };
        self.destinations
            .iter()
            .filter(|destination| {
                self.enabled
                    && enabled
                    && destination.enabled
                    && destination.events.contains(&event)
            })
            .collect()
    }

    fn validate(&self) -> Result<(), String> {
        if self.destinations.len() > 16 {
            return Err("Save up to 16 Discord destinations".into());
        }
        let mut ids = std::collections::HashSet::new();
        for destination in &self.destinations {
            if !valid_destination_id(&destination.id)
                || !ids.insert(&destination.id)
                || destination.name.trim().is_empty()
                || destination.name.chars().count() > 40
                || destination.name.chars().any(char::is_control)
                || destination.events.len() > Event::ALL.len() + 1
                || destination
                    .events
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len()
                    != destination.events.len()
            {
                return Err("Discord destination settings are invalid".into());
            }
        }
        Ok(())
    }
}

fn valid_destination_id(id: &str) -> bool {
    id == "default" || uuid::Uuid::parse_str(id).is_ok_and(|value| value.to_string() == id)
}

fn preference_path(state: &AppState) -> Result<PathBuf, String> {
    state
        .runtime
        .lock()
        .map_err(|_| "Application state unavailable")?
        .config_path
        .parent()
        .map(|directory| directory.join("discord-notifications.json"))
        .ok_or_else(|| "Discord notification settings location unavailable".into())
}

fn load(path: &std::path::Path) -> Result<NotificationSettings, String> {
    match std::fs::read(path) {
        Ok(data) => serde_json::from_slice(&data).map_err(|_| {
            "Discord notification settings are invalid. Use Reset notification preferences to recover".into()
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(NotificationSettings::default())
        }
        Err(_) => Err("Discord notification settings could not be read".into()),
    }
}

fn load_connected(path: &std::path::Path) -> Result<NotificationSettings, String> {
    let mut settings = load(path)?;
    settings.validate()?;
    if !settings
        .destinations
        .iter()
        .any(|destination| destination.id == "default")
        && crypto::discord_webhook()
            .map_err(|_| "Saved Discord webhook could not be read")?
            .is_some()
    {
        settings
            .destinations
            .push(Destination::new("default".into(), "Primary webhook".into()));
    }
    Ok(settings)
}

pub fn configured(config_path: &std::path::Path) -> Result<bool, String> {
    let legacy = crypto::discord_webhook()
        .map_err(|_| "Saved Discord webhook could not be read")?
        .is_some();
    // The integration reports unreadable preferences itself; other settings must remain accessible.
    Ok(legacy
        || load(&config_path.with_file_name("discord-notifications.json"))
            .is_ok_and(|settings| !settings.destinations.is_empty()))
}

fn save_preferences(path: &std::path::Path, settings: &NotificationSettings) -> Result<(), String> {
    settings.validate()?;
    let data = serde_json::to_vec_pretty(settings)
        .map_err(|_| "Notification settings could not be encoded")?;
    storage::atomic_write(path, &data)
        .map_err(|_| "Notification settings could not be saved".into())
}

fn reset_preferences(
    path: &std::path::Path,
    primary_connected: bool,
) -> Result<NotificationSettings, String> {
    let original = std::fs::read(path)
        .map_err(|_| "Saved notification preferences could not be backed up. Nothing was reset")?;
    if serde_json::from_slice::<NotificationSettings>(&original)
        .is_ok_and(|settings| settings.validate().is_ok())
    {
        return Err(
            "Notification preferences are valid now. Reload them instead of resetting".into(),
        );
    }
    let mut settings = NotificationSettings {
        enabled: false,
        ..Default::default()
    };
    if primary_connected {
        settings
            .destinations
            .push(Destination::new("default".into(), "Primary webhook".into()));
    }
    let recovery = path.with_file_name(format!(
        "discord-notifications.recovery-{}.json",
        uuid::Uuid::new_v4()
    ));
    let encoded = serde_json::to_vec_pretty(&settings)
        .map_err(|_| "Recovery preferences could not be encoded")?;
    storage::atomic_swap(&recovery, &original)
        .map_err(|_| "Saved notification preferences could not be backed up. Nothing was reset")?;
    // The separate recovery copy is durable; leave an existing .bak untouched.
    storage::atomic_swap(path, &encoded).map_err(|_| {
        "Notification preferences could not be reset. The original and recovery copy were kept"
    })?;
    Ok(settings)
}

#[tauri::command]
pub async fn reset_discord_notifications(
    state: tauri::State<'_, AppState>,
) -> Result<NotificationSettings, String> {
    let _settings = SETTINGS_IO.lock().await;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let primary_connected = crypto::discord_webhook()
            .map_err(|_| "Saved primary webhook could not be checked. Nothing was reset")?
            .is_some();
        let settings = reset_preferences(&preference_path(&state)?, primary_connected)?;
        state.friends.reset_notifications();
        Ok(settings)
    })
    .await
    .map_err(|_| "Notification recovery task failed")?
}

#[tauri::command]
pub async fn get_discord_notifications(
    state: tauri::State<'_, AppState>,
) -> Result<NotificationSettings, String> {
    let state = state.inner().clone();
    let _settings = SETTINGS_IO.lock().await;
    tauri::async_runtime::spawn_blocking(move || load_connected(&preference_path(&state)?))
        .await
        .map_err(|_| "Notification settings task failed")?
}

pub async fn friendship_watch(state: &AppState) -> Result<(bool, bool), String> {
    let _settings = SETTINGS_IO.lock().await;
    let state = state.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = load_connected(&preference_path(&state)?)?;
        Ok(settings.friendship_sources())
    })
    .await
    .map_err(|_| "Friendship notification preferences could not be read")?
}

#[tauri::command]
pub async fn save_discord_notifications(
    state: tauri::State<'_, AppState>,
    settings: NotificationSettings,
) -> Result<(), String> {
    let _settings = SETTINGS_IO.lock().await;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = preference_path(&state)?;
        let current = load_connected(&path)?;
        let ids: std::collections::HashSet<_> = current
            .destinations
            .iter()
            .map(|destination| &destination.id)
            .collect();
        let next_ids: std::collections::HashSet<_> = settings
            .destinations
            .iter()
            .map(|destination| &destination.id)
            .collect();
        if ids != next_ids {
            return Err("Discord destinations changed. Reload preferences before saving".into());
        }
        save_preferences(&path, &settings)?;
        if current.friendship_sources() != settings.friendship_sources() {
            state.friends.reset_notifications();
        }
        Ok(())
    })
    .await
    .map_err(|_| "Notification settings task failed")?
}

fn commit_change(
    update: impl FnOnce() -> Result<(), String>,
    persist: impl FnOnce() -> Result<(), String>,
    rollback: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    update()?;
    if let Err(error) = persist() {
        if rollback().is_err() {
            return Err("Webhook storage changed, but preferences and recovery could not be saved. Reopen Integrations and check each destination".into());
        }
        return Err(error);
    }
    Ok(())
}

#[tauri::command]
pub async fn save_discord_destination(
    state: tauri::State<'_, AppState>,
    id: Option<String>,
    name: String,
    url: String,
) -> Result<NotificationSettings, String> {
    if !crate::valid_discord_webhook_url(url.trim()) {
        return Err("Enter a valid Discord webhook URL".into());
    }
    let _settings = SETTINGS_IO.lock().await;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = preference_path(&state)?;
        let mut settings = load_connected(&path)?;
        let previous_sources = settings.friendship_sources();
        let id = match id {
            Some(id)
                if settings
                    .destinations
                    .iter()
                    .any(|destination| destination.id == id) =>
            {
                id
            }
            Some(_) => return Err("Discord destination not found. Reload preferences".into()),
            None => uuid::Uuid::new_v4().to_string(),
        };
        if let Some(destination) = settings
            .destinations
            .iter_mut()
            .find(|destination| destination.id == id)
        {
            destination.name = name.trim().into();
        } else {
            settings
                .destinations
                .push(Destination::new(id.clone(), name.trim().into()));
        }
        settings.validate()?;
        let previous =
            crypto::discord_destination(&id).map_err(|_| "Saved webhook could not be read")?;
        commit_change(
            || {
                crypto::set_discord_destination(&id, url.trim())
                    .map_err(|_| "Webhook could not be saved".into())
            },
            || save_preferences(&path, &settings),
            || {
                match &previous {
                    Some(previous) => crypto::set_discord_destination(&id, previous),
                    None => crypto::delete_discord_destination(&id),
                }
                .map_err(|_| "Webhook recovery failed".into())
            },
        )?;
        if previous_sources != settings.friendship_sources() {
            state.friends.reset_notifications();
        }
        Ok(settings)
    })
    .await
    .map_err(|_| "Webhook save task failed")?
}

#[tauri::command]
pub async fn remove_discord_destination(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<NotificationSettings, String> {
    let _settings = SETTINGS_IO.lock().await;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = preference_path(&state)?;
        let mut settings = load_connected(&path)?;
        let previous_sources = settings.friendship_sources();
        if !settings
            .destinations
            .iter()
            .any(|destination| destination.id == id)
        {
            return Err("Discord destination not found".into());
        }
        settings
            .destinations
            .retain(|destination| destination.id != id);
        let previous =
            crypto::discord_destination(&id).map_err(|_| "Saved webhook could not be read")?;
        commit_change(
            || {
                crypto::delete_discord_destination(&id)
                    .map_err(|_| "Webhook could not be removed".into())
            },
            || save_preferences(&path, &settings),
            || {
                match &previous {
                    Some(previous) => crypto::set_discord_destination(&id, previous),
                    None => Ok(()),
                }
                .map_err(|_| "Webhook recovery failed".into())
            },
        )?;
        if previous_sources != settings.friendship_sources() {
            state.friends.reset_notifications();
        }
        Ok(settings)
    })
    .await
    .map_err(|_| "Webhook removal task failed")?
}

#[tauri::command]
pub async fn test_discord_destination(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let _delivery = DELIVERY.lock().await;
    let _settings = SETTINGS_IO.lock().await;
    let state = state.inner().clone();
    let url = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        if !load_connected(&preference_path(&state)?)?
            .destinations
            .iter()
            .any(|destination| destination.id == id)
        {
            return Err("Discord destination not found".into());
        }
        crypto::discord_destination(&id)
            .map_err(|_| "Saved webhook could not be read")?
            .ok_or_else(|| "Saved webhook is missing. Replace this destination's URL".into())
    })
    .await
    .map_err(|_| "Webhook test task failed")??;
    drop(_settings);
    send(&url, &payload("Webhook connected", "This saved Discord destination is working. Test messages can be sent while notifications are disabled.")).await
}

/// Where a saved webhook posts. Discord describes an incoming webhook's server
/// and channel by ID only; the lookup also returns the token, which is not read.
#[derive(Serialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DestinationOrigin {
    id: String,
    webhook_name: Option<String>,
    server_id: Option<String>,
    channel_id: Option<String>,
}

#[derive(Default, Deserialize)]
struct WebhookResponse {
    name: Option<String>,
    guild_id: Option<String>,
    channel_id: Option<String>,
}

fn valid_snowflake(value: &str) -> bool {
    (15..=22).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn origin(id: String, body: &[u8]) -> DestinationOrigin {
    let response: WebhookResponse = serde_json::from_slice(body).unwrap_or_default();
    DestinationOrigin {
        id,
        webhook_name: response
            .name
            .map(|name| name.chars().filter(|c| !c.is_control()).take(80).collect()),
        server_id: response.guild_id.filter(|value| valid_snowflake(value)),
        channel_id: response.channel_id.filter(|value| valid_snowflake(value)),
    }
}

async fn describe(client: &reqwest::Client, url: &str) -> Vec<u8> {
    if !crate::valid_discord_webhook_url(url) {
        return Vec::new();
    }
    match client.get(url).send().await {
        Ok(response) if response.status().is_success() => response
            .bytes()
            .await
            .map(|body| body.to_vec())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

#[tauri::command]
pub async fn get_discord_destination_origins(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<DestinationOrigin>, String> {
    let settings_guard = SETTINGS_IO.lock().await;
    let state = state.inner().clone();
    let saved = tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        Ok(load_connected(&preference_path(&state)?)?
            .destinations
            .into_iter()
            .map(|destination| {
                let url = crypto::discord_destination(&destination.id)
                    .ok()
                    .flatten()
                    .unwrap_or_default();
                (destination.id, url)
            })
            .collect::<Vec<_>>())
    })
    .await
    .map_err(|_| "Webhook lookup task failed")??;
    drop(settings_guard);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Discord client unavailable")?;
    let mut origins = Vec::with_capacity(saved.len());
    // one at a time, so a full list does not burst Discord's rate limit
    for (id, url) in saved {
        let body = describe(&client, &url).await;
        origins.push(origin(id, &body));
    }
    Ok(origins)
}

#[tauri::command]
pub async fn open_discord_channel(server_id: String, channel_id: String) -> Result<(), String> {
    if !valid_snowflake(&server_id) || !valid_snowflake(&channel_id) {
        return Err("That Discord channel is not valid".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        // both parts are digits, so nothing here can reach the shell as syntax
        std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(format!(
                "https://discord.com/channels/{server_id}/{channel_id}"
            ))
            .spawn()
            .map(drop)
            .map_err(|_| "Discord could not be opened".to_string())
    })
    .await
    .map_err(|_| "Discord could not be opened")?
}

fn safe_label(label: &str) -> String {
    safe_text(label, 100)
}

fn safe_text(value: &str, limit: usize) -> String {
    ram_core::redact::scrub(value)
        .chars()
        .filter(|character| !character.is_control())
        .take(limit)
        .map(|character| {
            if "\\`*_~<>[]()#@|".contains(character) {
                ' '
            } else {
                character
            }
        })
        .collect()
}

/// One Components V2 container, with a picture beside the text when there is one.
fn frame(accent: u32, text: String, picture: Option<&str>) -> serde_json::Value {
    let text = serde_json::json!({ "type": 10, "content": text });
    let body = match picture {
        Some(url) => serde_json::json!({
            "type": 9,
            "components": [text],
            "accessory": { "type": 11, "media": { "url": url } }
        }),
        None => text,
    };
    serde_json::json!({
        "username": "Roblox Manager",
        "flags": 32768,
        "allowed_mentions": { "parse": [] },
        "components": [{ "type": 17, "accent_color": accent, "components": [body] }]
    })
}

fn footer(at: i64) -> String {
    format!(
        "-# <t:{at}:f> - Roblox Manager {}",
        env!("CARGO_PKG_VERSION")
    )
}

pub fn payload(title: &str, detail: &str) -> serde_json::Value {
    let at = chrono::Utc::now().timestamp();
    frame(BLUE, format!("# {title}\n{detail}\n{}", footer(at)), None)
}

/// What happened. Names and pictures are looked up when the message is delivered.
#[derive(Clone, Default)]
pub struct Notice {
    title: &'static str,
    accent: u32,
    at: i64,
    account: Option<u64>,
    /// A client known only by its process, matched to an account at delivery.
    pid: Option<u32>,
    other_user: Option<u64>,
    place: Option<u64>,
    launched: Vec<u64>,
    failed: Vec<u64>,
    lines: Vec<String>,
    note: &'static str,
}

/// What RM can add to a notice. Names and pictures stay empty when anonymized.
#[derive(Default)]
struct Details {
    account: Option<u64>,
    name: Option<String>,
    username: Option<String>,
    group: Option<String>,
    picture: Option<String>,
    place_name: Option<String>,
    other_name: Option<(String, String)>,
    launched: Vec<String>,
    failed: Vec<String>,
}

fn profile_url(user_id: u64) -> String {
    format!("https://www.roblox.com/users/{user_id}/profile")
}

/// Roblox usernames are letters, digits and underscores; anything else is dropped.
fn handle(username: &str) -> String {
    username
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(30)
        .collect::<String>()
        .replace('_', "\\_")
}

fn name_list(title: &str, names: &[String]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let shown = names
        .iter()
        .take(LISTED_ACCOUNTS)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let rest = names.len().saturating_sub(LISTED_ACCOUNTS);
    let more = if rest > 0 {
        format!(" and {rest} more")
    } else {
        String::new()
    };
    Some(format!("**{title}:** {shown}{more}"))
}

fn render(notice: &Notice, details: &Details) -> serde_json::Value {
    let mut text = match &details.name {
        Some(name) => vec![format!("# {name}"), format!("**{}**", notice.title)],
        None => vec![format!("# {}", notice.title)],
    };
    if let Some(id) = details.account {
        let mut identity = match &details.username {
            Some(username) => format!("[@{}]({}) - ID `{id}`", handle(username), profile_url(id)),
            None => format!("Account ID `{id}`"),
        };
        if let Some(group) = &details.group {
            identity.push_str(&format!(" - {group}"));
        }
        text.push(identity);
    }
    if let Some(id) = notice.other_user {
        let label = match &details.other_name {
            Some((display, username)) => {
                format!("{} @{}", safe_label(display), handle(username))
            }
            None => "Profile".into(),
        };
        text.push(format!(
            "**Other user:** [{label}]({}) - ID `{id}`",
            profile_url(id)
        ));
    }
    if let Some(place) = notice.place {
        let url = format!("https://www.roblox.com/games/{place}");
        text.push(match &details.place_name {
            Some(name) => format!("**Game:** [{}]({url}) - `{place}`", safe_label(name)),
            None => format!("**Place ID:** [{place}]({url})"),
        });
    }
    text.extend(notice.lines.iter().cloned());
    text.extend(name_list("Launched", &details.launched));
    text.extend(name_list("Failed or blocked", &details.failed));
    if !notice.note.is_empty() {
        text.push(notice.note.into());
    }
    text.push(footer(notice.at));
    frame(notice.accent, text.join("\n"), details.picture.as_deref())
}

/// Discord fetches the picture itself, so only Roblox's image host is passed on.
fn roblox_picture(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    (parsed.scheme() == "https"
        && parsed
            .host_str()
            .is_some_and(|host| host.ends_with(".rbxcdn.com")))
    .then(|| url.to_string())
}

/// What RM already knows, without asking Roblox. The flag is name anonymization.
fn local_details(state: &AppState, notice: &Notice) -> (Details, bool) {
    let account = notice.account.or_else(|| {
        notice
            .pid
            .and_then(|pid| crate::instances::process_account(state, pid))
    });
    let mut details = Details {
        account,
        ..Default::default()
    };
    let Ok(runtime) = state.runtime.lock() else {
        return (details, true);
    };
    let anonymous = runtime.config.anonymize_names;
    let label = |id: u64| match runtime.accounts.find_by_id(id) {
        Some(account) if !anonymous => safe_label(account.label()),
        _ => format!("Account {id}"),
    };
    details.launched = notice.launched.iter().map(|id| label(*id)).collect();
    details.failed = notice.failed.iter().map(|id| label(*id)).collect();
    if let Some(id) = account {
        details.name = Some(label(id));
        if let Some(account) = runtime.accounts.find_by_id(id).filter(|_| !anonymous) {
            details.username = Some(account.username.clone());
            details.group =
                Some(safe_label(&account.group)).filter(|group| !group.trim().is_empty());
            details.picture = roblox_picture(&account.avatar_url);
        }
    }
    (details, anonymous)
}

/// Public lookups only. Anything slow or refused is left out of the message.
async fn gather(state: &AppState, notice: &Notice) -> Details {
    let (mut details, anonymous) = local_details(state, notice);
    let Ok(client) = ram_core::auth::RobloxClient::new() else {
        return details;
    };
    let account = details.account;
    let picture = async {
        match account {
            Some(id) if !anonymous => ram_core::cached_api::fetch_avatars(&client, &[id])
                .await
                .ok()?
                .pop(),
            // a message about no single account shows the game instead
            None => ram_core::cached_api::fetch_place_icons(&client, &[notice.place?])
                .await
                .ok()?
                .pop(),
            Some(_) => None,
        }
    };
    let place_name = async {
        let universe = ram_core::cached_api::resolve_place_universe(&client, "", notice.place?)
            .await
            .ok()?;
        ram_core::cached_api::resolve_universe_name(&client, universe)
            .await
            .ok()
    };
    let other_name = async {
        let id = notice.other_user.filter(|_| !anonymous)?;
        ram_core::api::fetch_public_name(&client, id).await.ok()
    };
    let (picture, place_name, other_name) = tokio::join!(
        tokio::time::timeout(LOOKUP_TIMEOUT, picture),
        tokio::time::timeout(LOOKUP_TIMEOUT, place_name),
        tokio::time::timeout(LOOKUP_TIMEOUT, other_name),
    );
    if let Some(url) = picture
        .ok()
        .flatten()
        .and_then(|(_, url)| roblox_picture(&url))
    {
        details.picture = Some(url);
    }
    details.place_name = place_name.ok().flatten();
    details.other_name = other_name.ok().flatten();
    details
}

pub async fn send(url: &str, message: &serde_json::Value) -> Result<(), String> {
    if !crate::valid_discord_webhook_url(url) {
        return Err("Enter a valid Discord webhook URL".into());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Discord client unavailable")?;
    let response = client.post(format!("{url}?wait=true&with_components=true")).json(message)
        .send().await.map_err(|_| "Discord notification could not be delivered. Check your connection and test the webhook")?;
    if !response.status().is_success() {
        return Err(format!(
            "Discord rejected the notification (HTTP {}). Test or replace the webhook",
            response.status().as_u16()
        ));
    }
    Ok(())
}

pub async fn test(url: String) -> Result<(), String> {
    let url = if url.is_empty() {
        tauri::async_runtime::spawn_blocking(|| {
            crypto::discord_webhook().map_err(|_| "Saved Discord webhook could not be read")
        })
        .await
        .map_err(|_| "Webhook lookup task failed")??
        .ok_or("Configure a Discord webhook first")?
    } else {
        url
    };
    let _delivery = DELIVERY.lock().await;
    send(&url, &payload("Webhook connected", "Discord Components V2 notifications are working.\n\nEnabled events will be sent here while Roblox Manager is running.")).await
}

#[derive(Default)]
pub struct NotificationQueue {
    messages: std::sync::Mutex<std::collections::VecDeque<(Event, Notice)>>,
    ready: tokio::sync::Notify,
}

fn dispatch(app: &tauri::AppHandle, event: Event, mut notice: Notice) {
    notice.at = chrono::Utc::now().timestamp();
    let state = app.state::<AppState>();
    if state
        .is_shutting_down
        .load(std::sync::atomic::Ordering::Acquire)
    {
        return;
    }
    if let Ok(mut messages) = state.discord.messages.lock() {
        if messages.len() >= 128 {
            let _ = app.emit(
                "background-notice",
                "Discord notification queue is full. Some events could not be queued",
            );
            return;
        }
        messages.push_back((event, notice));
        state.discord.ready.notify_one();
    };
}

pub async fn run(app: tauri::AppHandle) {
    let state = app.state::<AppState>().inner().clone();
    loop {
        let notification = state.discord.ready.notified();
        let pending = state
            .discord
            .messages
            .lock()
            .ok()
            .and_then(|mut messages| messages.pop_front());
        let Some((event, notice)) = pending else {
            notification.await;
            continue;
        };
        if state
            .is_shutting_down
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return;
        }
        let _delivery = DELIVERY.lock().await;
        let settings_guard = SETTINGS_IO.lock().await;
        let settings_state = state.clone();
        let routes = tauri::async_runtime::spawn_blocking(move || {
            let settings = load_connected(&preference_path(&settings_state)?)?;
            Ok::<_, String>(
                settings
                    .routes(event)
                    .iter()
                    .map(|destination| destination.id.clone())
                    .collect::<Vec<_>>(),
            )
        })
        .await;
        drop(settings_guard);
        let routes = match routes {
            Ok(Ok(routes)) => routes,
            _ => {
                let _ = app.emit(
                    "background-notice",
                    "Discord preferences could not be read. Check Integrations in Settings",
                );
                continue;
            }
        };
        if routes.is_empty() {
            continue;
        }
        let message = render(&notice, &gather(&state, &notice).await);
        let mut delivered = std::collections::HashSet::new();
        for id in routes {
            if state
                .is_shutting_down
                .load(std::sync::atomic::Ordering::Acquire)
            {
                return;
            }
            let settings_guard = SETTINGS_IO.lock().await;
            let settings_state = state.clone();
            let destination = tauri::async_runtime::spawn_blocking(move || {
                let settings = load_connected(&preference_path(&settings_state)?)?;
                if !settings
                    .routes(event)
                    .iter()
                    .any(|destination| destination.id == id)
                {
                    return Ok(None);
                }
                crypto::discord_destination(&id)
                    .map_err(|_| "Saved Discord webhook could not be read".to_string())?
                    .map(Some)
                    .ok_or_else(|| {
                        "Saved Discord webhook is missing. Replace it in Integrations".to_string()
                    })
            })
            .await;
            drop(settings_guard);
            let result = match destination {
                Ok(Ok(Some(url))) if delivered.insert(url.clone()) => send(&url, &message).await,
                Ok(Ok(_)) => continue,
                Ok(Err(error)) => Err(error),
                Err(_) => Err("Discord destination lookup failed. Try again".into()),
            };
            if let Err(error) = result {
                let _ = app.emit("background-notice", error);
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }
}

fn job_line(job_id: Option<&str>) -> Option<String> {
    ram_core::instances::normalize_job_id(job_id).map(|job| format!("**Job ID:** `{job}`"))
}

fn game(place_id: u64) -> Option<u64> {
    (place_id > 0).then_some(place_id)
}

fn relative_time(at: chrono::DateTime<chrono::Utc>) -> String {
    format!("<t:{0}:f> (<t:{0}:R>)", at.timestamp())
}

fn run_time(
    launched_at: chrono::DateTime<chrono::Utc>,
    now: chrono::DateTime<chrono::Utc>,
) -> String {
    let minutes = (now - launched_at).num_minutes().max(0);
    match (minutes / 60, minutes % 60) {
        (0, 0) => "under a minute".into(),
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

fn friendship_notice(
    event: Event,
    account_id: u64,
    target_id: u64,
    observed: bool,
) -> Option<Notice> {
    let (title, accent) = match event {
        Event::FriendRequestReceived => ("Friend request received", BLUE),
        Event::FriendRequestSent => ("Friend request sent", BLUE),
        Event::FriendAdded => ("Friend added", GREEN),
        Event::FriendRemoved => ("Friend removed", AMBER),
        Event::FriendRequestDeclined => ("Friend request declined", GREY),
        Event::UserBlocked => ("User blocked", RED),
        _ => return None,
    };
    Some(Notice {
        title,
        accent,
        account: Some(account_id),
        other_user: Some(target_id),
        note: if observed {
            "Observed in a complete background check. This does not identify who initiated a friendship change."
        } else {
            "Roblox accepted this action requested from RM."
        },
        ..Default::default()
    })
}

pub fn friendship(
    app: &tauri::AppHandle,
    event: Event,
    account_id: u64,
    target_id: u64,
    observed: bool,
) {
    let known = app
        .state::<AppState>()
        .runtime
        .lock()
        .is_ok_and(|runtime| runtime.accounts.find_by_id(account_id).is_some());
    if !known {
        return;
    }
    if let Some(notice) = friendship_notice(event, account_id, target_id, observed) {
        dispatch(app, event, notice);
    }
}

/// An account notice with the server it is in, when exactly one client is confirmed.
fn account_notice(
    app: &tauri::AppHandle,
    user_id: u64,
    title: &'static str,
    accent: u32,
) -> Notice {
    let server = crate::instances::account_server(&app.state::<AppState>(), user_id);
    Notice {
        title,
        accent,
        account: Some(user_id),
        place: server.as_ref().and_then(|(place, _)| game(*place)),
        lines: server
            .and_then(|(_, job)| job_line(Some(&job)))
            .into_iter()
            .collect(),
        ..Default::default()
    }
}

pub fn session_expired(
    app: &tauri::AppHandle,
    user_id: u64,
    last_used: Option<chrono::DateTime<chrono::Utc>>,
) {
    let mut notice = account_notice(app, user_id, "Login expired", AMBER);
    if let Some(at) = last_used {
        notice
            .lines
            .push(format!("**Last launched:** {}", relative_time(at)));
    }
    notice.note =
        "Roblox rejected this account's saved login during verification. Log in again from Accounts.";
    dispatch(app, Event::SessionExpired, notice);
}

pub fn launch_failed(
    app: &tauri::AppHandle,
    user_id: u64,
    place_id: u64,
    job_id: Option<&str>,
    reason_code: &str,
) {
    let mut lines: Vec<String> = job_line(job_id).into_iter().collect();
    lines.push(format!("**Reason:** {}", reason_code.replace('_', " ")));
    dispatch(
        app,
        Event::LaunchFailed,
        Notice {
            title: "Launch failed",
            accent: RED,
            account: Some(user_id),
            place: game(place_id),
            lines,
            note: "Check Accounts and Instances before retrying.",
            ..Default::default()
        },
    );
}

pub fn client_exited(
    app: &tauri::AppHandle,
    user_id: u64,
    place_id: u64,
    job_id: Option<&str>,
    launched_at: chrono::DateTime<chrono::Utc>,
) {
    let mut lines: Vec<String> = job_line(job_id).into_iter().collect();
    lines.push(format!(
        "**Ran for:** {}",
        run_time(launched_at, chrono::Utc::now())
    ));
    dispatch(
        app,
        Event::ClientExited,
        Notice {
            title: "Roblox client closed",
            accent: GREY,
            account: Some(user_id),
            place: game(place_id),
            lines,
            note: "This includes clients closed by hand; it does not confirm a crash.",
            ..Default::default()
        },
    );
}

#[derive(Clone, Copy)]
pub enum ResourceLimit {
    Cpu,
    Ram,
}

pub fn resource_limit_exceeded(
    app: &tauri::AppHandle,
    pid: u32,
    resource: ResourceLimit,
    usage: u64,
    threshold: u64,
) {
    let (label, units) = match resource {
        ResourceLimit::Cpu => ("CPU", "%"),
        ResourceLimit::Ram => ("RAM", " MB"),
    };
    dispatch(
        app,
        Event::ResourceLimitExceeded,
        Notice {
            title: "Resource limit reached",
            accent: AMBER,
            pid: Some(pid),
            lines: vec![
                format!("**{label}:** {usage}{units} (limit {threshold}{units})"),
                format!("**Client PID:** {pid}"),
            ],
            ..Default::default()
        },
    );
}

pub fn moderation_changed(
    previous: Option<&ModerationInfo>,
    current: Option<&ModerationInfo>,
) -> bool {
    current.is_some_and(|current| {
        current.is_active()
            && previous.is_none_or(|previous| {
                !previous.is_active()
                    || previous.is_banned != current.is_banned
                    || previous.is_locked != current.is_locked
                    || previous.expires_at != current.expires_at
            })
    })
}

fn moderation_lines(info: &ModerationInfo) -> Vec<String> {
    let kind = if info.is_banned {
        "Terminated"
    } else if info.is_locked {
        "Locked"
    } else {
        "Restricted"
    };
    let mut lines = vec![format!("**Restriction:** {kind}")];
    if let Some(reason) = &info.reason {
        lines.push(format!("> {}", safe_text(reason, 300)));
    }
    if let Some(at) = info.expires_at {
        lines.push(format!("**Ends:** {}", relative_time(at)));
    }
    lines
}

pub fn moderation(app: &tauri::AppHandle, user_id: u64, info: &ModerationInfo) {
    let mut notice = account_notice(app, user_id, "Moderated by Roblox", RED);
    notice.lines.extend(moderation_lines(info));
    notice.note = "Open the account on Roblox to review the notice.";
    dispatch(app, Event::ModerationDetected, notice);
}

pub fn batch_finished(
    app: &tauri::AppHandle,
    launched: Vec<u64>,
    failed: Vec<u64>,
    place_id: u64,
    job_id: Option<&str>,
) {
    if launched.len() + failed.len() < 2 {
        return;
    }
    dispatch(
        app,
        Event::BatchLaunchFinished,
        batch_notice(launched, failed, place_id, job_id),
    );
}

fn batch_notice(
    launched: Vec<u64>,
    failed: Vec<u64>,
    place_id: u64,
    job_id: Option<&str>,
) -> Notice {
    let total = launched.len() + failed.len();
    let mut lines: Vec<String> = job_line(job_id).into_iter().collect();
    lines.push(format!(
        "**Launches requested:** {} / {total}",
        launched.len()
    ));
    let ok = failed.is_empty();
    Notice {
        title: if ok {
            "Batch launch finished"
        } else {
            "Batch launch finished with failures"
        },
        accent: if ok { GREEN } else { AMBER },
        place: game(place_id),
        lines,
        note: if ok {
            "Clients may still be starting or connecting."
        } else {
            "Every selected account was attempted. The RM log has a reason code for each failure."
        },
        launched,
        failed,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn webhook_origins_keep_ids_and_drop_the_token() {
        let found = origin(
            "default".into(),
            br#"{"name":"Synthetic alerts","guild_id":"100000000000000001","channel_id":"100000000000000002","token":"SYNTHETIC-TOKEN"}"#,
        );
        assert_eq!(found.server_id.as_deref(), Some("100000000000000001"));
        assert_eq!(found.channel_id.as_deref(), Some("100000000000000002"));
        assert!(!serde_json::to_string(&found)
            .unwrap()
            .contains("SYNTHETIC-TOKEN"));
        for body in [
            &b"<html>"[..],
            br#"{"guild_id":"1&calc","channel_id":null}"#,
        ] {
            let missing = origin("default".into(), body);
            assert_eq!((missing.server_id, missing.channel_id), (None, None));
        }
    }

    #[test]
    fn batch_notice_reports_partial_launches_with_each_account() {
        let notice = super::batch_notice(vec![1], vec![2, 3], 123, None);
        assert_eq!(notice.title, "Batch launch finished with failures");
        let details = super::Details {
            launched: vec!["Alpha".into()],
            failed: vec!["Beta".into(), "Gamma".into()],
            ..Default::default()
        };
        let text = super::render(&notice, &details).to_string();
        assert!(text.contains("Launches requested:** 1 / 3"));
        assert!(text.contains("Launched:** Alpha"));
        assert!(text.contains("Failed or blocked:** Beta, Gamma"));
        assert!(text.contains("Every selected account was attempted"));
        let many = vec!["x".to_string(); 14];
        assert!(super::name_list("Launched", &many)
            .unwrap()
            .ends_with("and 4 more"));
    }

    #[test]
    fn retired_home_routes_remain_readable_without_delivery() {
        let mut settings: super::NotificationSettings =
            serde_json::from_str(r#"{"batchLaunchFinished":true}"#).unwrap();
        settings
            .destinations
            .push(super::Destination::new("default".into(), "Test".into()));
        assert!(settings
            .routes(super::Event::HomeLaunchRequested)
            .is_empty());
        settings.destinations[0].events.clear();
        assert!(settings
            .routes(super::Event::HomeLaunchRequested)
            .is_empty());
        settings.destinations[0].events = super::Event::ALL.to_vec();
        settings.destinations[0]
            .events
            .push(super::Event::HomeLaunchRequested);
        settings.validate().unwrap();
        assert!(settings
            .routes(super::Event::HomeLaunchRequested)
            .is_empty());
        let round_trip: super::NotificationSettings =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(round_trip, settings);
    }

    #[test]
    fn home_notifications_omit_a_missing_game_destination() {
        assert_eq!(super::game(0), None);
        assert_eq!(super::game(123), Some(123));
    }

    use super::*;

    #[test]
    fn invalid_preferences_recover_paused_with_original_and_existing_backup_preserved() {
        let directory =
            std::env::temp_dir().join(format!("rm-discord-recovery-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let backup = serde_json::to_vec(&NotificationSettings::default()).unwrap();
        for (index, original) in [
            b"{incomplete".as_slice(),
            br#"{"destinations":[{"id":"default","name":"Synthetic","enabled":true,"events":["futureEvent"]}]}"#.as_slice(),
            br#"{"destinations":[{"id":"default","name":"","enabled":true,"events":[]}]}"#.as_slice(),
        ].into_iter().enumerate() {
            let path = directory.join(format!("preferences-{index}.json"));
            storage::atomic_swap(&path, original).unwrap();
            storage::atomic_swap(&storage::backup_path(&path), &backup).unwrap();
            let settings = reset_preferences(&path, true).unwrap();
            assert!(!settings.enabled);
            assert_eq!(settings.destinations.len(), 1);
            assert_eq!(settings.destinations[0].id, "default");
            assert!(settings.validate().is_ok());
            assert_eq!(load(&path).unwrap(), settings);
            assert_eq!(std::fs::read(storage::backup_path(&path)).unwrap(), backup);
            assert!(std::fs::read_dir(&directory).unwrap().filter_map(Result::ok).filter(|entry| entry.file_name().to_string_lossy().starts_with("discord-notifications.recovery-")).any(|entry| std::fs::read(entry.path()).unwrap() == original));
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn recovery_refuses_valid_or_unreadable_preferences_without_writing() {
        let directory =
            std::env::temp_dir().join(format!("rm-discord-recovery-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("discord-notifications.json");
        assert!(reset_preferences(&path, false).is_err());
        assert!(!path.exists());
        let original = serde_json::to_vec(&NotificationSettings::default()).unwrap();
        storage::atomic_swap(&path, &original).unwrap();
        assert!(reset_preferences(&path, false).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn friendship_routes_are_opt_in_and_require_an_active_destination() {
        let mut settings: NotificationSettings = serde_json::from_str(r#"{"moderationDetected":false,"destinations":[{"id":"default","name":"Existing","enabled":true,"events":["moderationDetected","batchLaunchFinished"]}]}"#).unwrap();
        assert!(
            !settings.friend_request_received
                && !settings.friend_request_sent
                && !settings.friend_added
                && !settings.friend_removed
                && !settings.friend_request_declined
                && !settings.user_blocked
        );
        assert_eq!(settings.friendship_sources(), (false, false));
        settings.friend_added = true;
        settings.friend_request_received = true;
        assert_eq!(settings.friendship_sources(), (false, false));
        settings.destinations[0]
            .events
            .extend([Event::FriendAdded, Event::FriendRequestReceived]);
        assert_eq!(settings.friendship_sources(), (true, true));
        settings.destinations[0].enabled = false;
        assert_eq!(settings.friendship_sources(), (false, false));
        settings.destinations[0].enabled = true;
        settings.enabled = false;
        assert_eq!(settings.friendship_sources(), (false, false));
        settings.enabled = true;
        assert!(settings.validate().is_ok());
        let roundtrip: NotificationSettings =
            serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
        assert_eq!(settings, roundtrip);
        assert!(!settings.routes(Event::FriendAdded).is_empty());
        assert!(settings.routes(Event::FriendRemoved).is_empty());
    }

    #[test]
    fn all_friendship_events_can_be_routed_and_duplicate_routes_are_rejected() {
        let mut settings = NotificationSettings {
            friend_request_received: true,
            friend_request_sent: true,
            friend_added: true,
            friend_removed: true,
            friend_request_declined: true,
            user_blocked: true,
            destinations: vec![Destination::new("default".into(), "Synthetic".into())],
            ..Default::default()
        };
        assert!(settings.validate().is_ok());
        for event in [
            Event::FriendRequestReceived,
            Event::FriendRequestSent,
            Event::FriendAdded,
            Event::FriendRemoved,
            Event::FriendRequestDeclined,
            Event::UserBlocked,
        ] {
            assert_eq!(settings.routes(event).len(), 1);
        }
        settings.destinations[0].events = vec![Event::FriendAdded, Event::FriendAdded];
        assert!(settings.validate().is_err());
    }

    #[test]
    fn friendship_messages_use_public_identifiers_and_do_not_ping() {
        for event in [
            Event::FriendRequestReceived,
            Event::FriendRequestSent,
            Event::FriendAdded,
            Event::FriendRemoved,
            Event::FriendRequestDeclined,
            Event::UserBlocked,
        ] {
            let notice = friendship_notice(event, 10, 20, false).unwrap();
            let details = Details {
                account: Some(10),
                name: Some(safe_label("@everyone **Synthetic**")),
                ..Default::default()
            };
            let message = render(&notice, &details);
            assert_eq!(message["allowed_mentions"]["parse"], serde_json::json!([]));
            let text = message.to_string();
            assert!(!text.contains("@everyone"));
            assert!(text.contains("Account ID `10`") && text.contains("ID `20`"));
            assert!(text.contains("https://www.roblox.com/users/20/profile"));
            assert!(text.contains("Roblox accepted this action"));
        }
        let observed = friendship_notice(Event::FriendRemoved, 10, 20, true).unwrap();
        assert!(observed.note.contains("does not identify who initiated"));
        assert!(friendship_notice(Event::ModerationDetected, 10, 20, false).is_none());
    }

    #[test]
    fn account_messages_show_a_picture_only_when_one_is_known() {
        let notice = Notice {
            title: "Moderated by Roblox",
            accent: RED,
            account: Some(10),
            lines: moderation_lines(&ModerationInfo {
                is_locked: true,
                reason: Some("@everyone synthetic".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut details = Details {
            account: Some(10),
            name: Some("Synthetic".into()),
            username: Some("synthetic_user".into()),
            picture: roblox_picture("https://tr.rbxcdn.com/synthetic/150/150/Png"),
            ..Default::default()
        };
        let message = render(&notice, &details);
        let section = &message["components"][0]["components"][0];
        assert_eq!(section["type"], 9);
        assert_eq!(section["accessory"]["type"], 11);
        let text = section["components"][0]["content"].as_str().unwrap();
        assert!(text.starts_with("# Synthetic\n**Moderated by Roblox**"));
        assert!(text.contains(r"[@synthetic\_user](https://www.roblox.com/users/10/profile)"));
        assert!(text.contains("Restriction:** Locked") && !text.contains("@everyone"));

        details.picture = None;
        details.username = None;
        let message = render(&notice, &details);
        assert_eq!(message["components"][0]["components"][0]["type"], 10);
        assert!(!message.to_string().contains("/users/10/"));
    }

    #[test]
    fn only_roblox_image_hosts_are_passed_to_discord() {
        assert!(roblox_picture("https://tr.rbxcdn.com/a").is_some());
        for url in [
            "",
            "http://tr.rbxcdn.com/a",
            "https://rbxcdn.com.example.invalid/a",
            "https://example.invalid/a",
        ] {
            assert!(roblox_picture(url).is_none());
        }
    }

    #[test]
    fn run_times_read_in_hours_and_minutes() {
        let start = chrono::Utc::now();
        let after = |minutes| run_time(start, start + chrono::Duration::minutes(minutes));
        assert_eq!(after(0), "under a minute");
        assert_eq!(after(42), "42 min");
        assert_eq!(after(125), "2 h 5 min");
    }

    #[test]
    fn notification_job_details_include_only_normalized_public_server_ids() {
        let job = "12345678-ABCD-4234-8234-123456789ABC";
        let line = job_line(Some(job)).unwrap();
        assert_eq!(line, "**Job ID:** `12345678-abcd-4234-8234-123456789abc`");
        let notification = payload("Synthetic event", &line);
        assert!(notification
            .to_string()
            .contains("12345678-abcd-4234-8234-123456789abc"));
        for value in [
            None,
            Some(""),
            Some("synthetic-private-link"),
            Some("@everyone"),
            Some("00000000-0000-0000-0000-000000000000"),
        ] {
            assert!(job_line(value).is_none());
        }
    }

    #[test]
    fn legacy_preferences_preserve_events_and_disable_new_events() {
        let settings: NotificationSettings =
            serde_json::from_str(r#"{"moderationDetected":false,"batchLaunchFinished":true}"#)
                .unwrap();
        assert!(settings.enabled && settings.batch_launch_finished);
        assert!(
            !settings.moderation_detected
                && !settings.session_expired
                && !settings.launch_failed
                && !settings.client_exited
        );
        assert!(settings.destinations.is_empty());
    }

    #[test]
    fn routing_respects_global_event_and_destination_switches() {
        let mut settings = NotificationSettings {
            destinations: vec![
                Destination::new("default".into(), "Primary".into()),
                Destination::new(
                    "00000000-0000-4000-8000-000000000001".into(),
                    "Launches".into(),
                ),
            ],
            ..Default::default()
        };
        settings.destinations[1].events = vec![Event::BatchLaunchFinished];
        assert_eq!(settings.routes(Event::ModerationDetected).len(), 1);
        assert_eq!(settings.routes(Event::BatchLaunchFinished).len(), 2);
        assert!(settings.routes(Event::SessionExpired).is_empty());
        settings.destinations[0].enabled = false;
        assert!(settings.routes(Event::ModerationDetected).is_empty());
        assert_eq!(settings.routes(Event::BatchLaunchFinished).len(), 1);
        settings.batch_launch_finished = false;
        assert!(settings.routes(Event::BatchLaunchFinished).is_empty());
        settings.enabled = false;
        settings.batch_launch_finished = true;
        assert!(settings.routes(Event::BatchLaunchFinished).is_empty());
        assert_eq!(settings.destinations.len(), 2);
    }

    #[test]
    fn resource_limit_notifications_require_explicit_global_and_destination_routes() {
        let mut settings = NotificationSettings {
            destinations: vec![Destination::new("default".into(), "Primary".into())],
            ..Default::default()
        };
        assert!(settings.routes(Event::ResourceLimitExceeded).is_empty());
        settings.resource_limit_exceeded = true;
        assert_eq!(settings.routes(Event::ResourceLimitExceeded).len(), 1);
        settings.destinations[0].events.clear();
        assert!(settings.routes(Event::ResourceLimitExceeded).is_empty());

        let mut legacy = serde_json::to_value(NotificationSettings::default()).unwrap();
        legacy
            .as_object_mut()
            .unwrap()
            .remove("resourceLimitExceeded");
        let legacy: NotificationSettings = serde_json::from_value(legacy).unwrap();
        assert!(!legacy.resource_limit_exceeded);
    }

    #[test]
    fn credential_changes_roll_back_on_preference_save_failure() {
        let operations = std::cell::RefCell::new(Vec::new());
        assert!(commit_change(
            || {
                operations.borrow_mut().push("update");
                Ok(())
            },
            || {
                operations.borrow_mut().push("save");
                Err("synthetic save failure".into())
            },
            || {
                operations.borrow_mut().push("restore");
                Ok(())
            },
        )
        .is_err());
        assert_eq!(*operations.borrow(), vec!["update", "save", "restore"]);
        assert!(commit_change(
            || Err("synthetic credential failure".into()),
            || panic!("must not save"),
            || panic!("must not restore")
        )
        .is_err());
        assert!(commit_change(|| Ok(()), || Ok(()), || panic!("must not restore")).is_ok());
        assert!(commit_change(
            || Ok(()),
            || Err("synthetic failure".into()),
            || Err("synthetic recovery failure".into())
        )
        .unwrap_err()
        .contains("recovery"));
    }

    #[test]
    fn destinations_reject_duplicates_and_other_credential_names() {
        let mut settings = NotificationSettings {
            destinations: vec![Destination::new("device-key".into(), "Invalid".into())],
            ..Default::default()
        };
        assert!(settings.validate().is_err());
        settings.destinations[0].id = "default".into();
        assert!(settings.validate().is_ok());
        settings.destinations.push(settings.destinations[0].clone());
        assert!(settings.validate().is_err());
    }
    #[test]
    fn component_messages_suppress_mentions_and_do_not_mix_legacy_fields() {
        let message = payload("Test", "Synthetic notification");
        assert_eq!(message["flags"], 32768);
        assert_eq!(message["components"][0]["type"], 17);
        assert_eq!(message["allowed_mentions"]["parse"], serde_json::json!([]));
        assert!(message.get("content").is_none());
        assert!(message.get("embeds").is_none());
        assert!(!safe_label("@everyone **name**\n<@123>").contains('@'));
    }
    #[test]
    fn webhook_destinations_reject_redirects_and_untrusted_hosts() {
        assert!(crate::valid_discord_webhook_url(
            "https://discord.com/api/webhooks/123456789012345678/synthetic_token"
        ));
        for url in [
            "http://discord.com/api/webhooks/123456789012345678/synthetic",
            "https://example.com/api/webhooks/123456789012345678/synthetic",
            "https://discord.com/api/webhooks/123456789012345678/synthetic?redirect=example",
            "https://discord.com@evil.example/api/webhooks/123456789012345678/synthetic",
        ] {
            assert!(!crate::valid_discord_webhook_url(url));
        }
    }
    #[test]
    fn repeated_moderation_checks_do_not_repeat_notifications() {
        let active = ModerationInfo {
            is_banned: true,
            ..Default::default()
        };
        assert!(moderation_changed(None, Some(&active)));
        assert!(!moderation_changed(Some(&active), Some(&active)));
        assert!(!moderation_changed(Some(&active), None));
        let checked = ModerationInfo {
            last_checked: Some(chrono::Utc::now()),
            ..active.clone()
        };
        assert!(!moderation_changed(Some(&active), Some(&checked)));
    }
    #[test]
    fn notification_preferences_round_trip_without_secrets() {
        let directory =
            std::env::temp_dir().join(format!("rm-discord-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("discord-notifications.json");
        assert_eq!(load(&path).unwrap(), NotificationSettings::default());
        let settings = NotificationSettings {
            moderation_detected: false,
            batch_launch_finished: true,
            ..Default::default()
        };
        storage::atomic_write(&path, &serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(load(&path).unwrap(), settings);
        storage::atomic_write(&path, b"invalid").unwrap();
        assert!(load(&path).is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
