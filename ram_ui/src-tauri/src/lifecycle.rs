use crate::{state::AppState, StoreStatus};
use ram_core::{crypto, models::AccountStore, presets, storage};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};

static UPDATE_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

struct UpdateInProgressGuard;

impl Drop for UpdateInProgressGuard {
    fn drop(&mut self) {
        UPDATE_IN_PROGRESS.store(false, Ordering::Release);
    }
}

fn registered_install_matches(executable: &Path) -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    let uninstall_key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Roblox Manager");
    let Ok(uninstall_key) = uninstall_key else {
        return false;
    };
    let Ok(install_location) = uninstall_key.get_value::<String, _>("InstallLocation") else {
        return false;
    };
    let Some(executable_directory) = executable
        .parent()
        .and_then(|path| path.canonicalize().ok())
    else {
        return false;
    };
    PathBuf::from(install_location.trim_matches('"'))
        .canonicalize()
        .is_ok_and(|install_directory| install_directory == executable_directory)
}

pub fn data_directory() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("RM")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupStatus {
    needs_tutorial: bool,
    changelog: Option<String>,
    passwordless_offer: bool,
    legacy_migration_available: bool,
    migration_notice: Option<&'static str>,
}

fn release_notes(changelog: &str, version: &str) -> Option<String> {
    let sections: Vec<_> = changelog.split("\n## ").skip(1).collect();
    let matching = sections.iter().find(|section| {
        section
            .lines()
            .next()
            .is_some_and(|heading| heading.trim().trim_start_matches('v') == version)
    });
    let section = matching.or_else(|| {
        version
            .contains('-')
            .then(|| {
                sections.iter().find(|section| {
                    section
                        .lines()
                        .next()
                        .is_some_and(|heading| heading.trim() == "Unreleased")
                })
            })
            .flatten()
    })?;
    let content = section.split_once('\n')?.1;
    let content = if matching.is_none() {
        &content[content.find("### ")?..]
    } else {
        content.trim()
    };
    Some(format!("## v{version}\n\n{}", content.trim()))
}

fn migrate_favourites(
    runtime: &mut crate::state::RuntimeState,
    directory: &Path,
) -> Result<(), String> {
    presets::migrate_favourites(&mut runtime.config, directory, &runtime.config_path)
}

fn try_migrate_favourites(
    runtime: &mut crate::state::RuntimeState,
    directory: &Path,
) -> Option<&'static str> {
    migrate_favourites(runtime, directory).err().map(|_| {
        tracing::warn!("Legacy favourite migration needs attention");
        "Some older favourites could not be migrated. Your original entries were kept. Review your presets and try again after correcting them."
    })
}

#[tauri::command]
pub async fn startup_status(state: tauri::State<'_, AppState>) -> Result<StartupStatus, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable")?;
        let migration_notice = try_migrate_favourites(&mut runtime, &data_directory());
        if runtime.unlocked
            && !runtime.config.offered_passwordless
            && runtime
                .session
                .as_ref()
                .is_some_and(|session| !session.needs_password())
        {
            let mut candidate = runtime.config.clone();
            candidate.offered_passwordless = true;
            candidate
                .save(&runtime.config_path)
                .map_err(|_| "The device-encryption preference could not be recorded")?;
            runtime.config = candidate;
        }
        let version = env!("CARGO_PKG_VERSION");
        let changed_version = runtime
            .config
            .last_seen_version
            .as_deref()
            .is_some_and(|previous| previous != version);
        Ok(StartupStatus {
            needs_tutorial: runtime.is_first_install && runtime.config.last_seen_version.is_none(),
            changelog: changed_version
                .then(|| release_notes(include_str!("../../../CHANGELOG.md"), version))
                .flatten(),
            passwordless_offer: runtime.unlocked
                && !runtime.config.offered_passwordless
                && runtime
                    .session
                    .as_ref()
                    .is_some_and(|session| session.needs_password()),
            legacy_migration_available: runtime.config_path != data_directory().join("config.json")
                && !data_directory().join("config.json").exists()
                && !data_directory().join("accounts.dat").exists(),
            migration_notice,
        })
    })
    .await
    .map_err(|_| "Startup status task failed")?
}

#[tauri::command]
pub async fn acknowledge_startup(
    state: tauri::State<'_, AppState>,
    section: String,
) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable")?;
        let mut candidate = runtime.config.clone();
        match section.as_str() {
            "version" => {
                if candidate.last_seen_version.as_deref() == Some(env!("CARGO_PKG_VERSION")) {
                    return Ok(());
                }
                candidate.last_seen_version = Some(env!("CARGO_PKG_VERSION").into());
            }
            "passwordless" => candidate.offered_passwordless = true,
            _ => return Err("Unknown startup section".into()),
        }
        candidate
            .save(&runtime.config_path)
            .map_err(|_| "The startup choice could not be saved")?;
        runtime.config = candidate;
        Ok(())
    })
    .await
    .map_err(|_| "Startup choice task failed")?
}

#[tauri::command]
pub async fn migrate_legacy_data(app: tauri::AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable")?;
        let directory = data_directory();
        let target_config = directory.join("config.json");
        let target_accounts = directory.join("accounts.dat");
        if target_config.exists() || target_accounts.exists() {
            return Err("Modern data already exists. Nothing was overwritten.".into());
        }
        std::fs::create_dir_all(&directory)
            .map_err(|_| "The data directory could not be created")?;
        let mut candidate = runtime.config.clone();
        if runtime.config.accounts_path.is_file() {
            let encrypted = std::fs::read(&runtime.config.accounts_path)
                .map_err(|_| "The old encrypted store could not be read")?;
            storage::atomic_write(&target_accounts, &encrypted)
                .map_err(|_| "The encrypted store could not be copied")?;
            candidate.accounts_path = target_accounts;
        } else {
            candidate.accounts_path = target_accounts;
        }
        if candidate.save(&target_config).is_err() {
            if candidate.accounts_path.is_file() && runtime.config.accounts_path.is_file() {
                let _ = std::fs::remove_file(&candidate.accounts_path);
            }
            return Err(
                "Migration could not save the new configuration. Original files remain in place."
                    .into(),
            );
        }
        runtime.config = candidate;
        runtime.config_path = target_config;
        Ok::<_, String>(())
    })
    .await
    .map_err(|_| "Migration task failed")??;
    crate::accounts::publish(&app);
    let _ = app.emit(
        "settings-updated",
        crate::SettingsConfig::from_config(
            &app.state::<AppState>()
                .runtime
                .lock()
                .map_err(|_| "Application state unavailable")?
                .config,
        ),
    );
    Ok(())
}

/// Keep recovery copies of the existing store and its backup, then replace both
/// with an empty store under the new key.
fn replace_store(path: &Path, session: &crypto::StoreSession) -> Result<AccountStore, String> {
    let recovery = path.with_extension(format!("recovery-{}.dat", uuid::Uuid::new_v4()));
    for (source, destination) in [
        (path.to_path_buf(), recovery.clone()),
        (
            storage::backup_path(path),
            recovery.with_extension("previous.dat"),
        ),
    ] {
        if source.is_file() {
            let bytes = std::fs::read(source)
                .map_err(|_| "The existing encrypted store could not be backed up")?;
            storage::atomic_write(&destination, &bytes)
                .map_err(|_| "Recovery backup failed. The account store was not changed.")?;
        }
    }
    let accounts = AccountStore::default();
    crypto::save_rekeyed(path, &accounts, session)
        .map_err(|_| "The new encrypted store could not be saved")?;
    Ok(accounts)
}

#[tauri::command]
pub async fn reset_account_store(
    app: tauri::AppHandle,
    confirmation: String,
) -> Result<StoreStatus, String> {
    if confirmation != "START OVER" {
        return Err("Type START OVER to confirm creating a new store".into());
    }
    let state = app.state::<AppState>().inner().clone();
    let status = tauri::async_runtime::spawn_blocking(move || -> Result<StoreStatus, String> {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        if runtime.unlocked {
            return Err(
                "The account store is unlocked. Use account removal instead of recovery.".into(),
            );
        }
        let path = runtime.config.accounts_path.clone();
        let session = crypto::create_device_session()
            .map_err(|_| "Device encryption could not be created")?;
        let accounts = replace_store(&path, &session)?;
        runtime.accounts = accounts;
        runtime.session = Some(session);
        runtime.unlocked = true;
        runtime.legacy_store = false;
        runtime
            .credential_revisions
            .values_mut()
            .for_each(|revision| *revision += 1);
        Ok(StoreStatus {
            exists: true,
            unlocked: true,
            needs_password: false,
            legacy: false,
            account_count: 0,
        })
    })
    .await
    .map_err(|_| "Recovery task failed")??;
    app.state::<AppState>()
        .pending_additions
        .lock()
        .map_err(|_| "Account state unavailable")?
        .clear();
    crate::accounts::publish(&app);
    Ok(status)
}

#[tauri::command]
pub async fn check_release_update(
    state: tauri::State<'_, AppState>,
) -> Result<Option<(String, String, String)>, String> {
    let (enabled, skipped_version) = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable")?;
        (
            runtime.config.show_update_notifications,
            runtime.config.skipped_update_version.clone(),
        )
    };
    if !enabled {
        return Ok(None);
    }
    let update = ram_core::api::check_for_updates(env!("CARGO_PKG_VERSION"))
        .await
        .map_err(|_| "The update check could not be completed")?;
    Ok(update.filter(|(version, url, _)| {
        ram_core::api::is_newer_stable_release(version, env!("CARGO_PKG_VERSION"))
            && url.starts_with("https://github.com/Paryx-games/roblox-manager/releases/")
            && skipped_version.as_deref() != Some(version.as_str())
    }))
}

#[tauri::command]
pub async fn skip_release_update(
    state: tauri::State<'_, AppState>,
    version: String,
) -> Result<(), String> {
    let version = version.trim_start_matches('v');
    let components = version.split('.').collect::<Vec<_>>();
    if version.len() > 32
        || components.len() != 3
        || components
            .iter()
            .any(|part| part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()))
        || !ram_core::api::is_newer_stable_release(version, env!("CARGO_PKG_VERSION"))
    {
        return Err("The skipped update version is invalid".into());
    }
    let version = version.to_string();
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Application state unavailable")?;
        let mut candidate = runtime.config.clone();
        candidate.skipped_update_version = Some(version);
        candidate
            .save(&runtime.config_path)
            .map_err(|_| "The update choice could not be saved")?;
        runtime.config = candidate;
        Ok(())
    })
    .await
    .map_err(|_| "The update choice task failed")?
}

#[tauri::command]
pub async fn install_release_update(app: tauri::AppHandle, version: String) -> Result<(), String> {
    if UPDATE_IN_PROGRESS
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("An update is already being prepared".into());
    }
    let _update_guard = UpdateInProgressGuard;

    let updates_enabled = app
        .state::<AppState>()
        .runtime
        .lock()
        .map_err(|_| "Application state unavailable".to_string())?
        .config
        .show_update_notifications;
    if !updates_enabled {
        return Err("Enable update notifications before installing an update".into());
    }

    let executable = tauri::async_runtime::spawn_blocking(|| {
        std::env::current_exe()
            .ok()
            .filter(|executable| registered_install_matches(executable))
    })
    .await
    .map_err(|_| "Install verification task failed".to_string())?
    .ok_or_else(|| {
        "Automatic updates are available only for the installed copy. Download the installer manually."
            .to_string()
    })?;

    let staged = match ram_core::update::stage_release_installer(
        &version,
        env!("CARGO_PKG_VERSION"),
    )
    .await
    {
        Ok(staged) => staged,
        Err(_) => {
            return Err(
                "The update could not be downloaded or verified. Use Download manually to retry."
                    .into(),
            )
        }
    };
    let cleanup_path = staged.path.clone();
    let staged_path = staged.path;
    let checksum = staged.sha256;
    let state = app.state::<AppState>().inner().clone();
    let worker_result = tauri::async_runtime::spawn_blocking(move || {
        let result = (|| {
            let updates_enabled = state
                .runtime
                .lock()
                .map_err(|_| "Application state unavailable".to_string())?
                .config
                .show_update_notifications;
            if !updates_enabled || !registered_install_matches(&executable) {
                return Err("The install or update settings changed while the download was in progress. Try again if you still want to update.".into());
            }
            crate::updates::spawn_update_worker(&executable, &staged_path, &checksum)
                .map_err(|_| "The update helper could not be started. Use Download manually.".to_string())
        })();
        if result.is_err() {
            let _ = ram_core::update::remove_staged_installer(&staged_path);
        }
        result
    })
    .await;
    match worker_result {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(error),
        Err(_) => {
            let _ = tauri::async_runtime::spawn_blocking(move || {
                ram_core::update::remove_staged_installer(&cleanup_path)
            })
            .await;
            return Err("Update setup task failed. Use Download manually to retry.".into());
        }
    }

    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn open_release_page(url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/Paryx-games/roblox-manager/releases/")
        || url.len() > 2048
        || url.chars().any(char::is_control)
    {
        return Err("Invalid release URL".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new("explorer.exe")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|_| "The release page could not be opened".into())
    })
    .await
    .map_err(|_| "Release page task failed")?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_over_keeps_recovery_copies_and_rekeys_the_backup() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&directory).unwrap();
        // a custom store name must still find its own backup
        let path = directory.join("custom.store");
        let old = crypto::create_password_session("synthetic-old").unwrap();
        for _ in 0..2 {
            crypto::save_store(&path, &AccountStore::default(), &old).unwrap();
        }
        let next = crypto::create_password_session("synthetic-new").unwrap();
        replace_store(&path, &next).unwrap();

        for file in [path.clone(), storage::backup_path(&path)] {
            assert!(crypto::unlock_with_password(&file, "synthetic-new").is_ok());
        }
        let recovered = std::fs::read_dir(&directory)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".recovery-"))
            .filter(|entry| !entry.file_name().to_string_lossy().ends_with(".bak"))
            .count();
        assert_eq!(recovered, 2);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn release_notes_select_only_the_installed_version() {
        let changelog = "# Changelog\n\n## Unreleased\n\nDevelopment links\n\n### Fixed\n\n- Upcoming\n\n## v2.0.0-beta.1\n\n### Added\n\n- Current\n\n## v1.0.0\n\n- Older\n";
        assert_eq!(
            release_notes(changelog, "2.0.0-beta.1").unwrap(),
            "## v2.0.0-beta.1\n\n### Added\n\n- Current"
        );
        assert!(release_notes(changelog, "2.0.0").is_none());
    }

    #[test]
    fn prerelease_notes_use_unreleased_without_the_development_intro() {
        let changelog = "# Changelog\r\n\r\n## Unreleased\r\n\r\nDevelopment links\r\n\r\n### Fixed\r\n\r\n- Current\r\n\r\n## v1.0.0\r\n\r\n- Older";
        assert_eq!(
            release_notes(changelog, "2.0.0-beta.1").unwrap(),
            "## v2.0.0-beta.1\n\n### Fixed\r\n\r\n- Current"
        );
    }

    #[test]
    fn favourites_migrate_without_duplicates_and_invalid_entries_are_retained() {
        let directory =
            std::env::temp_dir().join(format!("rm-migration-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let mut runtime = crate::state::RuntimeState {
            accounts: AccountStore::default(),
            config: ram_core::models::AppConfig::default(),
            config_path: directory.join("config.json"),
            session: None,
            unlocked: false,
            legacy_store: false,
            is_first_install: false,
            credential_revisions: Default::default(),
        };
        let favourite = ram_core::models::FavoritePlace {
            name: "Synthetic favourite".into(),
            place_id: 123,
        };
        runtime.config.favorite_places.push(favourite.clone());
        migrate_favourites(&mut runtime, &directory).unwrap();
        assert!(runtime.config.favorite_places.is_empty());
        runtime.config.favorite_places.push(favourite);
        migrate_favourites(&mut runtime, &directory).unwrap();
        assert_eq!(presets::load_all(&directory).unwrap().0.len(), 1);
        runtime
            .config
            .favorite_places
            .push(ram_core::models::FavoritePlace {
                name: "Invalid".into(),
                place_id: 0,
            });
        assert!(migrate_favourites(&mut runtime, &directory).is_err());
        assert_eq!(runtime.config.favorite_places.len(), 1);
        assert!(try_migrate_favourites(&mut runtime, &directory).is_some());
        assert_eq!(runtime.config.favorite_places.len(), 1);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
