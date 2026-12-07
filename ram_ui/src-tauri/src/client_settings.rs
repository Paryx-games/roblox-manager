use crate::state::AppState;
use ram_core::storage;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::Manager;

const SETTINGS_FILE: &str = "client-launch-settings.json";
/// The player's own values, held while RM-only overrides sit in its settings file.
const ORIGINALS_FILE: &str = "roblox-settings-restore.json";
const RESTORE_CHECK: Duration = Duration::from_secs(1);
/// Checks in a row without a client before the saved copy is dropped. Roblox
/// writes its settings as it closes, so they may need putting back once more.
const QUIET_CHECKS: u32 = 15;
/// A launch with no client after this long is not going to join.
const LAUNCH_GRACE: Duration = Duration::from_secs(30);
/// Longest a launch is waited on before restoring without a confirmed join.
const JOIN_TIMEOUT: Duration = Duration::from_secs(120);
/// Launches whose client has not yet been seen in a game.
static PENDING_JOINS: Mutex<Vec<PendingJoin>> = Mutex::new(Vec::new());

struct PendingJoin {
    launchtime: i64,
    since: Instant,
}
/// Every Roblox property the overrides touch, with its XML element name.
const FIELDS: [(&str, &str); 7] = [
    ("int", "FramerateCap"),
    ("int", "GraphicsQualityLevel"),
    ("token", "SavedQualityLevel"),
    ("int", "QualityResetLevel"),
    ("bool", "MaxQualityEnabled"),
    ("bool", "Fullscreen"),
    ("float", "MasterVolume"),
];
const MAX_XML_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClientLaunchSettings {
    pub enabled: bool,
    #[serde(default = "default_rm_only")]
    pub rm_only: bool,
    pub fps: u32,
    pub graphics: u8,
    pub fullscreen: bool,
    pub muted: bool,
}

fn default_rm_only() -> bool {
    true
}

impl Default for ClientLaunchSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            rm_only: true,
            fps: 60,
            graphics: 5,
            fullscreen: false,
            muted: false,
        }
    }
}

impl ClientLaunchSettings {
    fn validate(&self) -> Result<(), String> {
        if ![30, 60, 120, 144, 240].contains(&self.fps) || !(1..=10).contains(&self.graphics) {
            return Err("Choose a supported FPS limit and graphics quality from 1 to 10.".into());
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SavedSettings {
    settings: ClientLaunchSettings,
    unmuted_volume: f32,
}

impl Default for SavedSettings {
    fn default() -> Self {
        Self {
            settings: ClientLaunchSettings::default(),
            unmuted_volume: 0.5,
        }
    }
}

fn preference_path(state: &AppState) -> Result<PathBuf, String> {
    state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable")?
        .config_path
        .parent()
        .map(|directory| directory.join(SETTINGS_FILE))
        .ok_or_else(|| "Client launch settings location unavailable.".into())
}

fn roblox_settings_path() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|directory| directory.join("Roblox").join("GlobalBasicSettings_13.xml"))
        .ok_or_else(|| "Roblox settings location unavailable.".into())
}

fn load(path: &Path) -> Result<SavedSettings, String> {
    let data = match std::fs::read(path) {
        Ok(data) => data,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(SavedSettings::default())
        }
        Err(_) => return Err("Client launch settings could not be read.".into()),
    };
    let saved: SavedSettings = serde_json::from_slice(&data)
        .map_err(|_| "Client launch settings are invalid. Save them again to repair them.")?;
    saved.settings.validate()?;
    if !saved.unmuted_volume.is_finite()
        || !(0.0..=1.0).contains(&saved.unmuted_volume)
        || saved.unmuted_volume == 0.0
    {
        return Err("The saved client volume is invalid.".into());
    }
    Ok(saved)
}

fn read_xml(path: &Path) -> Result<String, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|_| "Start Roblox once to create its settings, then try again.")?;
    if !metadata.is_file() || metadata.len() > MAX_XML_BYTES {
        return Err("Roblox settings have an unsupported size or format.".into());
    }
    std::fs::read_to_string(path)
        .map_err(|_| "Roblox settings could not be read.")
        .map_err(Into::into)
}

fn properties<'a>(
    document: &'a roxmltree::Document<'a>,
) -> Result<roxmltree::Node<'a, 'a>, String> {
    let mut items = document.descendants().filter(|node| {
        node.has_tag_name("Item") && node.attribute("class") == Some("UserGameSettings")
    });
    let item = items
        .next()
        .ok_or("Roblox settings format is not supported.")?;
    if items.next().is_some() {
        return Err("Roblox settings contain duplicate user settings.".into());
    }
    let mut properties = item
        .children()
        .filter(|node| node.has_tag_name("Properties"));
    let node = properties
        .next()
        .ok_or("Roblox settings properties are missing.")?;
    if properties.next().is_some() {
        return Err("Roblox settings properties are ambiguous.".into());
    }
    Ok(node)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Original {
    name: String,
    /// `None` when Roblox had not written the property at all.
    value: Option<String>,
}

fn valid_value(tag: &str, value: &str) -> bool {
    match tag {
        "bool" => value == "true" || value == "false",
        "float" => value.parse::<f32>().is_ok_and(f32::is_finite),
        _ => value.parse::<i64>().is_ok(),
    }
}

fn capture(xml: &str) -> Result<Vec<Original>, String> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|_| "Roblox settings XML is invalid; it was not changed.")?;
    let properties = properties(&document)?;
    FIELDS
        .iter()
        .map(|&(tag, name)| {
            let value = properties
                .children()
                .find(|node| node.is_element() && node.attribute("name") == Some(name))
                .map(|node| node.text().unwrap_or_default().to_string());
            if value
                .as_deref()
                .is_some_and(|value| !valid_value(tag, value))
            {
                return Err(
                    "Roblox control settings have an unsupported format; nothing was changed."
                        .to_string(),
                );
            }
            Ok(Original {
                name: name.into(),
                value,
            })
        })
        .collect()
}

fn xml_volume(xml: &str) -> Option<f32> {
    let document = roxmltree::Document::parse(xml).ok()?;
    let properties = properties(&document).ok()?;
    properties
        .children()
        .find(|node| node.has_tag_name("float") && node.attribute("name") == Some("MasterVolume"))?
        .text()
        .and_then(audible_volume)
}

fn audible_volume(value: &str) -> Option<f32> {
    value
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0 && *value <= 1.0)
}

/// Roblox's menu shows levels 1 to 10, but renders on a 1 to 21 scale.
fn render_quality(graphics: u8) -> u8 {
    match graphics {
        1 => 1,
        10 => 21,
        _ => graphics * 2,
    }
}

fn patch_xml(
    xml: &str,
    settings: &ClientLaunchSettings,
    unmuted_volume: f32,
) -> Result<String, String> {
    settings.validate()?;
    let volume = if settings.muted {
        "0".into()
    } else {
        unmuted_volume.to_string()
    };
    // in the same order as FIELDS
    let values = [
        settings.fps.to_string(),
        render_quality(settings.graphics).to_string(),
        settings.graphics.to_string(),
        settings.graphics.to_string(),
        "false".into(),
        settings.fullscreen.to_string(),
        volume,
    ];
    let changes: Vec<_> = FIELDS
        .iter()
        .zip(values)
        .map(|(&(tag, name), value)| (tag, name, Some(value)))
        .collect();
    set_properties(xml, &changes)
}

/// Write or, for `None`, remove user setting properties, leaving all else as it was.
fn set_properties(xml: &str, changes: &[(&str, &str, Option<String>)]) -> Result<String, String> {
    const INDENT: &str = "\n\t\t";
    let document = roxmltree::Document::parse(xml)
        .map_err(|_| "Roblox settings XML is invalid; it was not changed.")?;
    let properties = properties(&document)?;
    let mut edits = Vec::new();
    let mut additions = String::new();
    for (tag, name, value) in changes {
        let mut matches = properties
            .children()
            .filter(|node| node.is_element() && node.attribute("name") == Some(name));
        let node = matches.next();
        if matches.next().is_some() {
            return Err(
                "Roblox settings contain duplicate control properties; nothing was changed.".into(),
            );
        }
        let replacement = value
            .as_ref()
            .map(|value| format!("<{tag} name=\"{name}\">{value}</{tag}>"));
        if let Some(node) = node {
            if !node.has_tag_name(*tag) || node.children().any(|child| child.is_element()) {
                return Err(
                    "Roblox control settings have an unsupported format; nothing was changed."
                        .into(),
                );
            }
            let mut range = node.range();
            if replacement.is_none() && xml[..range.start].ends_with(INDENT) {
                range.start -= INDENT.len();
            }
            edits.push((range, replacement.unwrap_or_default()));
        } else if let Some(replacement) = replacement {
            additions.push_str(INDENT);
            additions.push_str(&replacement);
        }
    }
    if !additions.is_empty() {
        let range = properties.range();
        let closing = xml[range.clone()]
            .rfind("</Properties>")
            .ok_or("Roblox settings properties cannot be safely extended.")?;
        let offset = range.start + closing;
        edits.push((offset..offset, additions));
    }
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut patched = xml.to_string();
    for (range, replacement) in edits {
        patched.replace_range(range, &replacement);
    }
    roxmltree::Document::parse(&patched)
        .map_err(|_| "Roblox settings could not be safely updated.")?;
    Ok(patched)
}

fn apply_to_file(path: &Path, saved: &SavedSettings) -> Result<(), String> {
    if !saved.settings.enabled {
        return Ok(());
    }
    let xml = read_xml(path)?;
    let patched = patch_xml(&xml, &saved.settings, saved.unmuted_volume)?;
    replace_xml(path, &xml, &patched)
}

fn replace_xml(path: &Path, read: &str, updated: &str) -> Result<(), String> {
    if updated == read {
        return Ok(());
    }
    if read_xml(path)? != read {
        return Err("Roblox settings changed during launch. Try again.".into());
    }
    write_preserving_readonly(path, updated.as_bytes())
}

fn write_preserving_readonly(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let permissions = std::fs::metadata(path)
        .map_err(|_| "Roblox settings could not be inspected. Nothing was launched.")?
        .permissions();
    let readonly = permissions.readonly();
    if readonly {
        let mut writable = permissions.clone();
        // RM is Windows-only; temporarily clear the attribute on this Roblox XML only.
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "Windows-only attribute change; the original permissions are restored after the atomic write"
        )]
        writable.set_readonly(false);
        std::fs::set_permissions(path, writable).map_err(|_| {
            "Roblox settings are read-only and could not be unlocked. Nothing was launched."
        })?;
    }
    let result = storage::atomic_write(path, bytes);
    if readonly {
        std::fs::set_permissions(path, permissions)
            .map_err(|_| "Roblox settings could not have their read-only attribute restored. Nothing was launched; check the file permissions before retrying.")?;
    }
    result.map_err(|_| "Roblox settings could not be saved. Another Roblox client or tool may be locking the file. Nothing was launched.".into())
}

fn load_originals(path: &Path) -> Result<Option<Vec<Original>>, String> {
    const INVALID: &str = "RM's copy of your original Roblox settings is unreadable. Delete roblox-settings-restore.json from RM's data folder to continue.";
    let data = match std::fs::read(path) {
        Ok(data) => data,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(INVALID.into()),
    };
    let originals: Vec<Original> = serde_json::from_slice(&data).map_err(|_| INVALID)?;
    let valid = originals.iter().all(|original| {
        FIELDS.iter().any(|&(tag, name)| {
            name == original.name
                && original
                    .value
                    .as_deref()
                    .is_none_or(|value| valid_value(tag, value))
        })
    });
    if !valid {
        return Err(INVALID.into());
    }
    Ok(Some(originals))
}

fn discard_originals(path: &Path) -> Result<(), String> {
    for file in [path.to_path_buf(), storage::backup_path(path)] {
        match std::fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(
                    "RM's copy of your original Roblox settings could not be removed.".into(),
                )
            }
            _ => {}
        }
    }
    Ok(())
}

/// Write the player's own values back, keeping the copy. Returns whether the
/// settings file needed changing; `write` false only asks.
fn put_back(source: &Path, record: &Path, write: bool) -> Result<bool, String> {
    let Some(originals) = load_originals(record)? else {
        return Ok(false);
    };
    let changes: Vec<_> = FIELDS
        .iter()
        .filter_map(|&(tag, name)| {
            originals
                .iter()
                .find(|original| original.name == name)
                .map(|original| (tag, name, original.value.clone()))
        })
        .collect();
    let xml = read_xml(source)?;
    let restored = set_properties(&xml, &changes)?;
    if write {
        replace_xml(source, &xml, &restored)?;
    }
    Ok(restored != xml)
}

/// Put the player's own values back and drop the copy, once nothing can
/// overwrite them. The copy is kept until the write has succeeded.
fn restore_originals(source: &Path, record: &Path) -> Result<(), String> {
    if !record.exists() {
        return Ok(());
    }
    if put_back(source, record, true)? {
        tracing::info!("Original Roblox settings restored");
    }
    discard_originals(record)?;
    tracing::info!("Saved copy of the original Roblox settings removed");
    Ok(())
}

/// Apply RM-only overrides to the file the player really reads, after saving
/// what was there. An existing copy always wins: it predates every override.
fn apply_temporarily(source: &Path, record: &Path, saved: &SavedSettings) -> Result<(), String> {
    let xml = read_xml(source)?;
    let (originals, is_new) = match load_originals(record)? {
        Some(originals) => (originals, false),
        None => (capture(&xml)?, true),
    };
    // unmuted launches keep the volume the player had chosen
    let volume = originals
        .iter()
        .find(|original| original.name == "MasterVolume")
        .and_then(|original| original.value.as_deref())
        .and_then(audible_volume)
        .unwrap_or(saved.unmuted_volume);
    let patched = patch_xml(&xml, &saved.settings, volume)?;
    if is_new {
        let bytes = serde_json::to_vec_pretty(&originals)
            .map_err(|_| "Your original Roblox settings could not be encoded.")?;
        storage::atomic_write(record, &bytes).map_err(|_| {
            "Your original Roblox settings could not be saved. Nothing was launched."
        })?;
        tracing::info!("Saved the original Roblox settings before applying overrides");
    }
    replace_xml(source, &xml, &patched)?;
    tracing::info!("Applied RM-only overrides to the Roblox settings for this launch");
    Ok(())
}

fn prepare_launch_settings(
    source: &Path,
    record: &Path,
    saved: &SavedSettings,
    client_running: impl FnOnce() -> bool,
) -> Result<(), String> {
    if !saved.settings.enabled {
        // overrides are off, so do not start another client with leftover ones.
        // a failure here is retried later and must not block the launch
        if record.exists() && !client_running() {
            if let Err(error) = restore_originals(source, record) {
                tracing::warn!(%error, "Original Roblox settings are still waiting to be restored");
            }
        }
        return Ok(());
    }
    if saved.settings.rm_only {
        return apply_temporarily(source, record, saved);
    }
    // shared mode is meant to persist, so nothing should be put back over it
    apply_to_file(source, saved)?;
    tracing::info!("Applied launch overrides to the Roblox settings");
    discard_originals(record)
}

pub fn apply_before_launch(state: &AppState) -> Result<(), String> {
    let preference = preference_path(state)?;
    let saved = load(&preference)?;
    let record = preference.with_file_name(ORIGINALS_FILE);
    if !saved.settings.enabled && !record.exists() {
        return Ok(());
    }
    prepare_launch_settings(
        &roblox_settings_path()?,
        &record,
        &saved,
        ram_core::process::has_roblox_game_client,
    )
}

fn pending_joins() -> MutexGuard<'static, Vec<PendingJoin>> {
    PENDING_JOINS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn record_path(state: &AppState) -> Option<PathBuf> {
    preference_path(state)
        .ok()
        .map(|path| path.with_file_name(ORIGINALS_FILE))
        .filter(|record| record.exists())
}

/// Hold the overrides in place until the client started with `launchtime` is in a
/// game. Call while the launch queue is still held.
pub fn expect_join(state: &AppState, launchtime: i64) {
    if record_path(state).is_none() {
        return;
    }
    pending_joins().push(PendingJoin {
        launchtime,
        since: Instant::now(),
    });
    tracing::info!("Waiting for the launched client to be in game before restoring settings");
}

/// Drop launches that no longer need the overrides.
fn settle_joins(
    pending: &mut Vec<PendingJoin>,
    client_running: bool,
    joined: impl Fn(i64) -> bool,
) {
    pending.retain(|launch| {
        let waited = launch.since.elapsed();
        if joined(launch.launchtime) {
            tracing::info!("Launched client confirmed in game");
        } else if !client_running && waited >= LAUNCH_GRACE {
            tracing::info!("Launched client is no longer running; not waiting for it to join");
        } else if waited >= JOIN_TIMEOUT {
            tracing::info!("Client was not confirmed in game in time; not waiting any longer");
        } else {
            return true;
        }
        false
    });
}

/// One step with no launch waiting to join. Returns the new count of checks
/// without a client.
fn restore_step(
    source: &Path,
    record: &Path,
    client_running: bool,
    quiet: u32,
) -> Result<u32, String> {
    // also catches a closing client saving the overrides back over the originals
    if put_back(source, record, true)? {
        if client_running {
            tracing::info!("Original Roblox settings restored while the client keeps running");
        } else {
            tracing::info!("Original Roblox settings restored with no client running");
        }
    }
    if client_running {
        return Ok(0);
    }
    if quiet + 1 < QUIET_CHECKS {
        return Ok(quiet + 1);
    }
    discard_originals(record)?;
    tracing::info!("All Roblox clients closed; removed the saved copy of the original settings");
    Ok(0)
}

/// Look without the launch queue, and take it only when something has to be
/// written, because other tasks use it often.
fn needs_restore_step(state: &AppState, quiet: &mut u32) -> Result<bool, String> {
    let Some(record) = record_path(state) else {
        pending_joins().clear();
        *quiet = 0;
        return Ok(false);
    };
    let client_running = ram_core::process::has_roblox_game_client();
    let mut pending = pending_joins();
    settle_joins(
        &mut pending,
        client_running,
        ram_core::process::client_joined_game,
    );
    if !pending.is_empty() {
        *quiet = 0;
        return Ok(false);
    }
    drop(pending);
    if !client_running {
        return Ok(true);
    }
    *quiet = 0;
    put_back(&roblox_settings_path()?, &record, false)
}

fn run_restore_step(state: &AppState, quiet: u32) -> Result<u32, String> {
    let Some(record) = record_path(state) else {
        return Ok(0);
    };
    // a launch may have registered while the queue was being waited for
    if !pending_joins().is_empty() {
        return Ok(0);
    }
    restore_step(
        &roblox_settings_path()?,
        &record,
        ram_core::process::has_roblox_game_client(),
        quiet,
    )
}

/// Used while RM closes. Clients still loading keep the overrides, and the copy
/// stays for the next start while any client is open.
pub fn restore_on_exit(state: &AppState) {
    let Ok(_queue) = state.launch_queue.try_lock() else {
        return;
    };
    let Some(record) = record_path(state) else {
        return;
    };
    let result = roblox_settings_path().and_then(|source| {
        if !ram_core::process::has_roblox_game_client() {
            restore_originals(&source, &record)
        } else if pending_joins().is_empty() {
            put_back(&source, &record, true).map(|_| ())
        } else {
            Ok(())
        }
    });
    if let Err(error) = result {
        tracing::warn!(%error, "Original Roblox settings will be restored next time");
    }
}

/// Puts the player's settings back as soon as launched clients are in game, again
/// whenever Roblox saves over them, and after a crash left a copy behind.
pub async fn run_restore(app: tauri::AppHandle) {
    let mut quiet = 0;
    let mut reported = None;
    loop {
        tokio::time::sleep(RESTORE_CHECK).await;
        let state = app.state::<AppState>().inner().clone();
        let task_state = state.clone();
        let checked = tauri::async_runtime::spawn_blocking(move || {
            let mut quiet = quiet;
            needs_restore_step(&task_state, &mut quiet).map(|needed| (needed, quiet))
        })
        .await;
        let result = match checked {
            Ok(Ok((true, _))) => {
                // holding the queue keeps a launch from applying overrides mid-restore
                let _queue = state.launch_queue.lock().await;
                let task_state = state.clone();
                tauri::async_runtime::spawn_blocking(move || run_restore_step(&task_state, quiet))
                    .await
                    .unwrap_or(Ok(0))
            }
            Ok(Ok((false, quiet))) => Ok(quiet),
            Ok(Err(error)) => Err(error),
            Err(_) => Ok(0),
        };
        match result {
            Ok(next) => {
                quiet = next;
                reported = None;
            }
            // checked every second, so only report a failure when it changes
            Err(error) => {
                if reported.as_ref() != Some(&error) {
                    tracing::warn!(%error, "Original Roblox settings could not be restored yet");
                    reported = Some(error);
                }
            }
        }
    }
}

#[tauri::command]
pub async fn get_client_launch_settings(
    app: tauri::AppHandle,
) -> Result<ClientLaunchSettings, String> {
    let state = app.state::<AppState>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || Ok(load(&preference_path(&state)?)?.settings))
        .await
        .map_err(|_| "Client settings task failed")?
}

#[tauri::command]
pub async fn save_client_launch_settings(
    app: tauri::AppHandle,
    settings: ClientLaunchSettings,
) -> Result<ClientLaunchSettings, String> {
    settings.validate()?;
    let state = app.state::<AppState>().inner().clone();
    let _queue = state.launch_queue.lock().await;
    let save_state = state.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = preference_path(&save_state)?;
        let mut saved = load(&path).unwrap_or_default();
        if settings.enabled {
            let xml = read_xml(&roblox_settings_path()?)?;
            patch_xml(&xml, &settings, saved.unmuted_volume)?;
            if let Some(volume) = xml_volume(&xml) {
                saved.unmuted_volume = volume;
            }
        }
        saved.settings = settings;
        let bytes = serde_json::to_vec_pretty(&saved)
            .map_err(|_| "Client settings could not be encoded.")?;
        storage::atomic_write(&path, &bytes)
            .map_err(|_| "Client launch settings could not be saved.")?;
        Ok(saved.settings)
    })
    .await
    .map_err(|_| "Client settings save task failed")?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clear_test_readonly(path: &Path) {
        let mut permissions = std::fs::metadata(path).unwrap().permissions();
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "Windows-only cleanup of a synthetic test file"
        )]
        permissions.set_readonly(false);
        std::fs::set_permissions(path, permissions).unwrap();
    }

    #[test]
    fn readonly_roblox_xml_is_updated_atomically_and_relocked() {
        let directory =
            std::env::temp_dir().join(format!("rm-readonly-settings-{}", uuid::Uuid::new_v4()));
        let path = directory.join("settings.xml");
        storage::atomic_write(&path, XML.as_bytes()).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions).unwrap();
        let saved = SavedSettings {
            settings: ClientLaunchSettings {
                enabled: true,
                fps: 120,
                ..Default::default()
            },
            ..Default::default()
        };
        apply_to_file(&path, &saved).unwrap();
        assert!(std::fs::metadata(&path).unwrap().permissions().readonly());
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("<int name=\"FramerateCap\">120</int>"));
        assert_eq!(
            std::fs::read(storage::backup_path(&path)).unwrap(),
            XML.as_bytes()
        );
        clear_test_readonly(&path);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn locked_roblox_xml_keeps_original_content_and_readonly_after_failure() {
        use std::os::windows::fs::OpenOptionsExt;
        let directory =
            std::env::temp_dir().join(format!("rm-locked-settings-{}", uuid::Uuid::new_v4()));
        let path = directory.join("settings.xml");
        storage::atomic_write(&path, XML.as_bytes()).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions).unwrap();
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(3)
            .open(&path)
            .unwrap();
        let saved = SavedSettings {
            settings: ClientLaunchSettings {
                enabled: true,
                fps: 120,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(apply_to_file(&path, &saved).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), XML.as_bytes());
        assert!(std::fs::metadata(&path).unwrap().permissions().readonly());
        drop(lock);
        clear_test_readonly(&path);
        std::fs::remove_dir_all(directory).unwrap();
    }
    const XML: &str = "<roblox><Item class=\"Other\"><Properties><int name=\"FramerateCap\">1</int></Properties></Item><Item class=\"UserGameSettings\"><Properties><int name=\"FramerateCap\">60</int><float name=\"MasterVolume\">0.25</float><!--keep--><string name=\"Other\">unchanged</string></Properties></Item></roblox>";

    #[test]
    fn older_preferences_default_to_rm_only_and_explicit_choice_round_trips() {
        let old = r#"{"settings":{"enabled":true,"fps":120,"graphics":7,"fullscreen":true,"muted":true},"unmutedVolume":0.25}"#;
        let mut saved: SavedSettings = serde_json::from_str(old).unwrap();
        assert!(saved.settings.rm_only);
        assert_eq!(saved.settings.fps, 120);
        assert_eq!(saved.settings.graphics, 7);
        assert!(saved.settings.fullscreen && saved.settings.muted);
        assert_eq!(saved.unmuted_volume, 0.25);
        saved.settings.rm_only = false;
        let round_trip: SavedSettings =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert!(!round_trip.settings.rm_only);
        assert!(ClientLaunchSettings::default().rm_only);
    }

    fn enabled(rm_only: bool) -> SavedSettings {
        SavedSettings {
            settings: ClientLaunchSettings {
                enabled: true,
                rm_only,
                fps: 144,
                muted: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn scratch(label: &str) -> (PathBuf, PathBuf, PathBuf) {
        let directory = std::env::temp_dir().join(format!("rm-{label}-{}", uuid::Uuid::new_v4()));
        let source = directory.join("settings.xml");
        let record = directory.join(ORIGINALS_FILE);
        storage::atomic_write(&source, XML.as_bytes()).unwrap();
        (directory, source, record)
    }

    #[test]
    fn rm_only_overrides_are_put_back_exactly_even_after_repeat_launches() {
        let (directory, source, record) = scratch("temporary-settings");
        let saved = enabled(true);
        prepare_launch_settings(&source, &record, &saved, || false).unwrap();
        let applied = std::fs::read_to_string(&source).unwrap();
        assert!(applied.contains("<int name=\"FramerateCap\">144</int>"));
        assert!(applied.contains("<bool name=\"Fullscreen\">false</bool>"));
        let copy = std::fs::read(&record).unwrap();
        // a second launch must not mistake the overrides for the player's values
        prepare_launch_settings(&source, &record, &saved, || true).unwrap();
        assert_eq!(std::fs::read(&record).unwrap(), copy);
        // the client saves its own changes on exit; only overridden values go back
        let exited = std::fs::read_to_string(&source)
            .unwrap()
            .replace("unchanged", "changed in game");
        storage::atomic_write(&source, exited.as_bytes()).unwrap();
        restore_originals(&source, &record).unwrap();
        assert_eq!(
            std::fs::read_to_string(&source).unwrap(),
            XML.replace("unchanged", "changed in game")
        );
        assert!(!record.exists() && !storage::backup_path(&record).exists());
        restore_originals(&source, &record).unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn unmuted_rm_only_launches_keep_the_players_volume() {
        let (directory, source, record) = scratch("volume-settings");
        let mut saved = enabled(true);
        saved.settings.muted = false;
        saved.unmuted_volume = 1.0;
        prepare_launch_settings(&source, &record, &saved, || false).unwrap();
        assert_eq!(
            xml_volume(&std::fs::read_to_string(&source).unwrap()),
            Some(0.25)
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_failed_restore_keeps_the_copy_and_a_bad_copy_changes_nothing() {
        let (directory, source, record) = scratch("failed-restore");
        prepare_launch_settings(&source, &record, &enabled(true), || false).unwrap();
        let applied = std::fs::read(&source).unwrap();
        storage::atomic_write(&source, b"invalid XML").unwrap();
        assert!(restore_originals(&source, &record).is_err());
        assert!(record.exists());
        storage::atomic_write(&source, &applied).unwrap();
        for bad in [
            "not json",
            r#"[{"name":"Other","value":"1"}]"#,
            r#"[{"name":"FramerateCap","value":"<x/>"}]"#,
        ] {
            storage::atomic_write(&record, bad.as_bytes()).unwrap();
            assert!(restore_originals(&source, &record).is_err());
            assert!(prepare_launch_settings(&source, &record, &enabled(true), || false).is_err());
            assert_eq!(std::fs::read(&source).unwrap(), applied);
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn restores_during_play_again_after_roblox_saves_and_drops_the_copy_when_closed() {
        let (directory, source, record) = scratch("in-game-restore");
        prepare_launch_settings(&source, &record, &enabled(true), || false).unwrap();
        let applied = std::fs::read(&source).unwrap();
        assert!(put_back(&source, &record, false).unwrap());
        assert_eq!(std::fs::read(&source).unwrap(), applied);
        assert_eq!(restore_step(&source, &record, true, 3).unwrap(), 0);
        assert_eq!(std::fs::read(&source).unwrap(), XML.as_bytes());
        assert!(record.exists() && !put_back(&source, &record, false).unwrap());
        // the closing client writes its overridden values back
        storage::atomic_write(&source, &applied).unwrap();
        let mut quiet = 0;
        for _ in 1..QUIET_CHECKS {
            quiet = restore_step(&source, &record, false, quiet).unwrap();
            assert_eq!(std::fs::read(&source).unwrap(), XML.as_bytes());
            assert!(record.exists());
        }
        assert_eq!(restore_step(&source, &record, false, quiet).unwrap(), 0);
        assert!(!record.exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn launches_are_waited_on_until_in_game_gone_or_too_old() {
        let launch = |launchtime, age| PendingJoin {
            launchtime,
            since: Instant::now().checked_sub(age).unwrap_or_else(Instant::now),
        };
        let mut pending = vec![launch(1, Duration::ZERO), launch(2, Duration::ZERO)];
        settle_joins(&mut pending, true, |launchtime| launchtime == 1);
        assert_eq!(pending.len(), 1);
        // a client that is not visible yet is given time to appear
        settle_joins(&mut pending, false, |_| false);
        assert_eq!(pending.len(), 1);
        if Instant::now().checked_sub(JOIN_TIMEOUT).is_some() {
            let mut gone = vec![launch(3, LAUNCH_GRACE)];
            settle_joins(&mut gone, false, |_| false);
            assert!(gone.is_empty());
            let mut stuck = vec![launch(4, LAUNCH_GRACE)];
            settle_joins(&mut stuck, true, |_| false);
            assert_eq!(stuck.len(), 1);
            let mut stale = vec![launch(5, JOIN_TIMEOUT)];
            settle_joins(&mut stale, true, |_| false);
            assert!(stale.is_empty());
        }
    }

    #[test]
    fn disabling_waits_for_clients_and_shared_mode_keeps_its_overrides() {
        let (directory, source, record) = scratch("mode-change");
        prepare_launch_settings(&source, &record, &enabled(true), || false).unwrap();
        let applied = std::fs::read(&source).unwrap();
        let off = SavedSettings::default();
        prepare_launch_settings(&source, &record, &off, || true).unwrap();
        assert_eq!(std::fs::read(&source).unwrap(), applied);
        prepare_launch_settings(&source, &record, &off, || false).unwrap();
        assert_eq!(std::fs::read(&source).unwrap(), XML.as_bytes());
        prepare_launch_settings(&source, &record, &enabled(true), || false).unwrap();
        prepare_launch_settings(&source, &record, &enabled(false), || false).unwrap();
        assert!(!record.exists());
        assert!(std::fs::read_to_string(&source)
            .unwrap()
            .contains("<int name=\"FramerateCap\">144</int>"));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn shared_mode_updates_normal_settings_without_redirecting_the_player() {
        let directory =
            std::env::temp_dir().join(format!("rm-shared-settings-{}", uuid::Uuid::new_v4()));
        let source = directory.join("settings.xml");
        let record = directory.join(ORIGINALS_FILE);
        storage::atomic_write(&source, XML.as_bytes()).unwrap();
        let saved = SavedSettings {
            settings: ClientLaunchSettings {
                enabled: true,
                rm_only: false,
                fps: 120,
                ..Default::default()
            },
            ..Default::default()
        };
        prepare_launch_settings(&source, &record, &saved, || false).unwrap();
        assert_eq!(
            std::fs::read_to_string(&source).unwrap(),
            patch_xml(XML, &saved.settings, saved.unmuted_volume).unwrap()
        );
        assert!(!record.exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn overrides_change_only_user_settings_and_preserve_unknown_content() {
        let settings = ClientLaunchSettings {
            enabled: true,
            fps: 144,
            graphics: 7,
            fullscreen: true,
            muted: true,
            ..Default::default()
        };
        let result = patch_xml(XML, &settings, 0.25).unwrap();
        assert!(result.contains("<int name=\"FramerateCap\">1</int>"));
        for expected in [
            "<int name=\"FramerateCap\">144</int>",
            "<token name=\"SavedQualityLevel\">7</token>",
            "<bool name=\"Fullscreen\">true</bool>",
            "<float name=\"MasterVolume\">0</float>",
            "<!--keep--><string name=\"Other\">unchanged</string>",
        ] {
            assert!(result.contains(expected));
        }
        assert_eq!(patch_xml(&result, &settings, 0.25).unwrap(), result);
    }

    #[test]
    fn graphics_quality_covers_the_whole_render_range() {
        for (graphics, level) in [(1, 1), (2, 4), (3, 6), (5, 10), (8, 16), (9, 18), (10, 21)] {
            let settings = ClientLaunchSettings {
                enabled: true,
                graphics,
                ..Default::default()
            };
            let result = patch_xml(XML, &settings, 0.25).unwrap();
            assert!(result.contains(&format!("<int name=\"GraphicsQualityLevel\">{level}</int>")));
            assert!(result.contains(&format!(
                "<token name=\"SavedQualityLevel\">{graphics}</token>"
            )));
        }
    }

    #[test]
    fn unmuting_restores_the_original_volume() {
        let settings = ClientLaunchSettings::default();
        assert_eq!(xml_volume(XML), Some(0.25));
        let result = patch_xml(XML, &settings, 0.25).unwrap();
        assert!(result.contains("<float name=\"MasterVolume\">0.25</float>"));
    }

    #[test]
    fn invalid_or_ambiguous_settings_are_rejected() {
        assert!(patch_xml("not XML", &ClientLaunchSettings::default(), 0.5).is_err());
        let duplicate = XML.replace("<!--keep-->", "<int name=\"FramerateCap\">30</int>");
        assert!(patch_xml(&duplicate, &ClientLaunchSettings::default(), 0.5).is_err());
        for (fps, graphics) in [(0, 5), (9999, 5), (60, 0), (60, 11)] {
            assert!(ClientLaunchSettings {
                fps,
                graphics,
                ..Default::default()
            }
            .validate()
            .is_err());
        }
    }

    #[test]
    fn disabled_overrides_do_not_require_roblox_settings_and_failed_patches_leave_files_intact() {
        let directory =
            std::env::temp_dir().join(format!("rm-client-settings-{}", uuid::Uuid::new_v4()));
        let path = directory.join("settings.xml");
        assert!(apply_to_file(&path, &SavedSettings::default()).is_ok());
        storage::atomic_write(&path, b"invalid XML").unwrap();
        let saved = SavedSettings {
            settings: ClientLaunchSettings {
                enabled: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(apply_to_file(&path, &saved).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"invalid XML");
        storage::atomic_write(&path, XML.as_bytes()).unwrap();
        apply_to_file(&path, &saved).unwrap();
        assert_eq!(
            std::fs::read(storage::backup_path(&path)).unwrap(),
            XML.as_bytes()
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
}
