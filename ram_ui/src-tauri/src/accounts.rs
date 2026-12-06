use crate::{
    account_cookie, account_summary, configured_player_path, save_runtime, state::AppState,
    AccountSummary,
};
use ram_core::{
    accounts::{apply_refresh, merge_replacement},
    api,
    auth::{RobloxClient, SignOut},
    cookie_storage, crypto,
    models::{Account, ModerationInfo},
};
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagSnapshot {
    tags: Vec<ram_core::models::AccountTag>,
    assignments: Vec<TagAssignment>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TagAssignment {
    user_id: u64,
    tag_ids: Vec<String>,
}

fn tag_snapshot(store: &ram_core::models::AccountStore) -> TagSnapshot {
    TagSnapshot {
        tags: store.tags.clone(),
        assignments: store
            .accounts
            .iter()
            .map(|account| TagAssignment {
                user_id: account.user_id,
                tag_ids: account.tag_ids.clone(),
            })
            .collect(),
    }
}

#[tauri::command(async)]
pub fn list_account_tags(state: tauri::State<'_, AppState>) -> Result<TagSnapshot, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable")?;
    if !runtime.unlocked {
        return Err("Unlock accounts to view tags".into());
    }
    Ok(tag_snapshot(&runtime.accounts))
}

#[tauri::command]
pub async fn copy_account_cookie(
    state: tauri::State<'_, AppState>,
    user_id: u64,
) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let cookie = {
            let runtime = state
                .runtime
                .lock()
                .map_err(|_| "Account state unavailable".to_string())?;
            if !runtime.unlocked {
                return Err("Unlock the account store before copying a login cookie".into());
            }
            account_cookie(&runtime, user_id)
                .map_err(|_| "Account credential unavailable".to_string())?
        };
        ram_core::clipboard::copy_text(&cookie)
            .map_err(|_| "The login cookie could not be copied to the clipboard".to_string())?;
        Ok(())
    })
    .await
    .map_err(|_| "Cookie copy task failed".to_string())?
}

/// Save what a sign-out left behind, as long as the login it used is still the
/// account's current one.
fn commit_sign_out(
    state: &AppState,
    user_id: u64,
    revision: u64,
    outcome: SignOut,
    vault: &dyn cookie_storage::CookieVault,
) -> Result<&'static str, String> {
    let mut runtime = state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable")?;
    let current = *runtime.credential_revisions.get(&user_id).unwrap_or(&0);
    if !runtime.unlocked || current != revision {
        return Err("This account changed while signing out. Check the account again.".into());
    }
    let session = runtime
        .session
        .as_ref()
        .ok_or("Account store is locked")?
        .clone();
    let use_vault = runtime.config.use_credential_manager;
    let account = runtime
        .accounts
        .find_by_id_mut(user_id)
        .ok_or("Account not found")?;
    // whether Roblox confirmed the login that is kept, which is what clears an expired flag
    let (result, replacement, confirmed) = match outcome {
        SignOut::SignedIn { replacement } => ("signedIn", replacement, true),
        SignOut::CurrentKept { replacement } => {
            let confirmed = replacement.is_some();
            ("currentKept", replacement, confirmed)
        }
        // the newest login is kept as it is, so a later check can settle it
        SignOut::Unverified { replacement } => ("unverified", replacement, false),
        SignOut::SignedOut => {
            account.cookie_expired = true;
            ("signedOut", None, false)
        }
    };
    if let Some(cookie) = &replacement {
        cookie_storage::replace(account, cookie, &session, vault, use_vault).map_err(|_| {
            "Roblox issued a new login that RM could not store. Add this account again."
        })?;
    }
    if confirmed {
        account.cookie_expired = false;
    }
    *runtime.credential_revisions.entry(user_id).or_default() += 1;
    // the old login is already dead, so the new state stays in memory even if
    // this save fails and a later save can still write it
    save_runtime(&runtime).map_err(|_| {
        "Sessions were signed out, but RM could not save the result. Free up disk space and check the account before closing RM."
    })?;
    Ok(result)
}

fn sign_out_failure(error: &ram_core::CoreError) -> &'static str {
    use ram_core::CoreError;
    match error {
        CoreError::CookieRejected => "This account's login is no longer accepted. Add it again.",
        CoreError::CookieRejectedWithReason(reason)
            if reason.starts_with(ram_core::auth::CHALLENGE_MARKER) =>
        {
            "Roblox asked for verification. Sign out the sessions in the account's browser instead."
        }
        CoreError::RateLimited => "Roblox is rate limiting this account. Wait a minute and retry.",
        _ => "Roblox did not sign out the sessions. Nothing changed in RM. Try again.",
    }
}

#[tauri::command]
pub async fn sign_out_account_sessions(
    app: tauri::AppHandle,
    user_id: u64,
    everywhere: bool,
) -> Result<&'static str, String> {
    let state = app.state::<AppState>().inner().clone();
    let result = sign_out_sessions(&app, &state, user_id, everywhere).await;
    // an exit asked for during the sign-out waited for its commit
    if state.sign_outs.take_deferred_exit() {
        app.exit(0);
    }
    result
}

async fn sign_out_sessions(
    app: &tauri::AppHandle,
    state: &AppState,
    user_id: u64,
    everywhere: bool,
) -> Result<&'static str, String> {
    let _active = state.sign_outs.begin();
    // a refresh or addition of this account must not use the outgoing login
    // while it is being replaced, and other accounts carry on meanwhile
    let _account = state.account_gates.lock(user_id).await;
    let reader = state.clone();
    let (cookie, revision) = tauri::async_runtime::spawn_blocking(move || {
        let runtime = reader
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        if !runtime.unlocked {
            return Err("Unlock accounts before signing out sessions".to_string());
        }
        let revision = *runtime.credential_revisions.get(&user_id).unwrap_or(&0);
        let cookie = account_cookie(&runtime, user_id)
            .map_err(|_| "Account credential unavailable".to_string())?;
        Ok((cookie, revision))
    })
    .await
    .map_err(|_| "Sign out task failed")??;
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable")?;
    let outcome = client
        .sign_out_sessions(&cookie, everywhere)
        .await
        .map_err(|error| sign_out_failure(&error))?;
    drop(cookie);
    let writer = state.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        commit_sign_out(
            &writer,
            user_id,
            revision,
            outcome,
            &cookie_storage::SystemVault,
        )
    })
    .await
    .map_err(|_| "Sign out task failed")?;
    publish(app);
    result
}

async fn change_tags(
    app: tauri::AppHandle,
    update: impl FnOnce(&mut ram_core::models::AccountStore) -> Result<(), ram_core::CoreError>
        + Send
        + 'static,
) -> Result<TagSnapshot, String> {
    let state = app.state::<AppState>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let mut runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        if !runtime.unlocked {
            return Err("Unlock accounts to edit tags".into());
        }
        let session = runtime
            .session
            .as_ref()
            .ok_or("Account store is locked")?
            .clone();
        let path = runtime.config.accounts_path.clone();
        ram_core::account_tags::commit_candidate(&mut runtime.accounts, update, |candidate| {
            crypto::save_store(&path, candidate, &session)
        })
        .map_err(|error| match error {
            ram_core::CoreError::AccountTags(message) => message,
            _ => "Tags could not be saved. Your previous tags were kept".to_string(),
        })?;
        Ok(())
    })
    .await
    .map_err(|_| "Tag update task failed")??;
    publish(&app);
    let state = app.state::<AppState>();
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable")?;
    let snapshot = tag_snapshot(&runtime.accounts);
    let _ = app.emit("account-tags-updated", &snapshot.tags);
    Ok(snapshot)
}

#[tauri::command]
pub async fn save_account_tag(
    app: tauri::AppHandle,
    id: Option<String>,
    name: String,
    color: Option<[u8; 3]>,
) -> Result<TagSnapshot, String> {
    change_tags(app, move |store| {
        ram_core::account_tags::save_tag_with_color(store, id.as_deref(), &name, color)
    })
    .await
}

#[tauri::command]
pub async fn delete_account_tag(app: tauri::AppHandle, id: String) -> Result<TagSnapshot, String> {
    change_tags(app, move |store| {
        ram_core::account_tags::delete_tag(store, &id)
    })
    .await
}

#[tauri::command]
pub async fn assign_account_tags(
    app: tauri::AppHandle,
    user_ids: Vec<u64>,
    tag_ids: Vec<String>,
    remove: bool,
) -> Result<TagSnapshot, String> {
    change_tags(app, move |store| {
        ram_core::account_tags::assign(store, &user_ids, &tag_ids, remove)
    })
    .await
}

pub struct PendingAddition {
    account: Account,
    created_at: Instant,
    /// The credential revision seen before the login was checked. A change
    /// since then means a sign-out replaced or revoked the login being added.
    revision: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdditionOutcome {
    account: AccountSummary,
    confirmation_id: Option<String>,
    is_replacement: bool,
}

pub fn summaries(state: &AppState) -> Result<Vec<AccountSummary>, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable")?;
    Ok(runtime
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
        .collect())
}

pub fn publish(app: &tauri::AppHandle) {
    crate::history::observe_moderation(app);
    publish_summaries(app);
}

pub fn publish_summaries(app: &tauri::AppHandle) {
    if let Ok(accounts) = summaries(&app.state::<AppState>()) {
        let _ = app.emit("accounts-updated", &accounts);
    }
}

/// Each account's credential revision, read before a login is checked so a
/// sign-out that finishes during the check is noticed when it is saved.
pub fn revision_snapshot(app: &tauri::AppHandle) -> std::collections::HashMap<u64, u64> {
    app.state::<AppState>()
        .runtime
        .lock()
        .map(|runtime| runtime.credential_revisions.clone())
        .unwrap_or_default()
}

pub async fn stage_addition(
    app: &tauri::AppHandle,
    cookie: &str,
    mut account: Account,
    observed: &std::collections::HashMap<u64, u64>,
) -> Result<AdditionOutcome, String> {
    let observed = observed.get(&account.user_id).copied().unwrap_or(0);
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable")?;
    let user_ids = [account.user_id];
    let (created, moderation, avatars) = tokio::join!(
        ram_core::cached_api::fetch_public_created_at(&client, account.user_id),
        api::fetch_moderation_status(&client, account.user_id, cookie),
        ram_core::cached_api::fetch_avatars(&client, &user_ids),
    );
    account.created_at = created.ok().flatten();
    account.moderation = moderation.ok().flatten();
    account.avatar_url = avatars
        .ok()
        .and_then(|values| {
            values
                .into_iter()
                .find(|(user_id, _)| *user_id == account.user_id)
                .map(|(_, url)| url)
        })
        .unwrap_or_default();
    let state = app.state::<AppState>().inner().clone();
    let cookie = cookie.to_owned();
    // a sign-out of this account must not finish between its stale check and ours
    let _account = state.account_gates.lock(account.user_id).await;
    let outcome =
        tauri::async_runtime::spawn_blocking(move || -> Result<AdditionOutcome, String> {
            let runtime = state
                .runtime
                .lock()
                .map_err(|_| "Account state unavailable")?;
            if !runtime.unlocked {
                return Err("Unlock the account store before adding accounts".into());
            }
            if *runtime
                .credential_revisions
                .get(&account.user_id)
                .unwrap_or(&0)
                != observed
            {
                return Err("This account changed while it was being added. Add it again.".into());
            }
            let session = runtime.session.as_ref().ok_or("Account store is locked")?;
            account.encrypted_cookie = Some(
                crypto::encrypt_cookie(&cookie, session)
                    .map_err(|_| "Account credential could not be secured")?,
            );
            let existing = runtime.accounts.find_by_id(account.user_id);
            let is_replacement = existing.is_some();
            if let Some(existing) = existing {
                account = merge_replacement(existing, account);
            }
            let requires_confirmation = account
                .moderation
                .as_ref()
                .is_some_and(ModerationInfo::is_active);
            let summary = account_summary(
                &account,
                configured_player_path(&runtime, account.user_id),
                &runtime.config,
                *runtime
                    .credential_revisions
                    .get(&account.user_id)
                    .unwrap_or(&0),
            );
            drop(runtime);
            let confirmation_id = uuid::Uuid::new_v4().to_string();
            {
                let mut additions = state
                    .pending_additions
                    .lock()
                    .map_err(|_| "Account addition unavailable")?;
                additions
                    .retain(|_, addition| addition.created_at.elapsed() < Duration::from_secs(600));
                additions.insert(
                    confirmation_id.clone(),
                    PendingAddition {
                        account,
                        created_at: Instant::now(),
                        revision: observed,
                    },
                );
            }
            if requires_confirmation {
                Ok(AdditionOutcome {
                    account: summary,
                    confirmation_id: Some(confirmation_id),
                    is_replacement,
                })
            } else {
                let account = commit_addition(&state, &confirmation_id)?;
                Ok(AdditionOutcome {
                    account,
                    confirmation_id: None,
                    is_replacement,
                })
            }
        })
        .await
        .map_err(|_| "Account addition task failed")??;
    publish(app);
    Ok(outcome)
}

fn commit_addition(state: &AppState, confirmation_id: &str) -> Result<AccountSummary, String> {
    let mut additions = state
        .pending_additions
        .lock()
        .map_err(|_| "Account addition unavailable")?;
    let pending = additions
        .get(confirmation_id)
        .ok_or("Account addition expired. Try adding it again.")?;
    if pending.created_at.elapsed() >= Duration::from_secs(600) {
        additions.remove(confirmation_id);
        return Err("Account addition expired. Try adding it again.".into());
    }
    let mut runtime = state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable")?;
    // confirming is no later check than staging was: a sign-out in between
    // may have revoked this login and saved a replacement
    if *runtime
        .credential_revisions
        .get(&pending.account.user_id)
        .unwrap_or(&0)
        != pending.revision
    {
        additions.remove(confirmation_id);
        return Err("This account changed while it was being added. Add it again.".into());
    }
    let session = runtime.session.as_ref().ok_or("Account store is locked")?;
    let cookie = crypto::decrypt_cookie(
        pending
            .account
            .encrypted_cookie
            .as_deref()
            .ok_or("Account credential unavailable")?,
        session,
    )
    .map_err(|_| "Account credential could not be opened")?;
    let mut account = pending.account.clone();
    if let Some(existing) = runtime.accounts.find_by_id(account.user_id) {
        account = merge_replacement(existing, account);
    }
    let user_id = account.user_id;
    let previous = runtime.accounts.clone();
    let previous_credential = if runtime.config.use_credential_manager {
        let value = if runtime.accounts.find_by_id(user_id).is_some() {
            crypto::credential_load(user_id).ok()
        } else {
            None
        };
        crypto::credential_store(user_id, &cookie)
            .map_err(|_| "Account credential could not be saved")?;
        account.encrypted_cookie = None;
        value
    } else {
        None
    };
    if let Some(existing) = runtime.accounts.find_by_id_mut(user_id) {
        *existing = account;
    } else {
        runtime.accounts.accounts.push(account);
    }
    if save_runtime(&runtime).is_err() {
        runtime.accounts = previous;
        if runtime.config.use_credential_manager {
            let restored = if let Some(cookie) = previous_credential {
                crypto::credential_store(user_id, &cookie)
            } else {
                crypto::credential_delete(user_id)
            };
            if restored.is_err() {
                return Err("Account save failed and credential recovery failed. Re-add this account before launching.".into());
            }
        }
        return Err("The account store could not be saved. Your previous account was kept.".into());
    }
    *runtime.credential_revisions.entry(user_id).or_default() += 1;
    additions.remove(confirmation_id);
    let account = runtime
        .accounts
        .find_by_id(user_id)
        .ok_or("Account unavailable")?;
    Ok(account_summary(
        account,
        configured_player_path(&runtime, user_id),
        &runtime.config,
        *runtime.credential_revisions.get(&user_id).unwrap_or(&0),
    ))
}

#[tauri::command]
pub async fn confirm_account_addition(
    app: tauri::AppHandle,
    confirmation_id: String,
) -> Result<AccountSummary, String> {
    let state = app.state::<AppState>().inner().clone();
    // shares the account's guard so a re-addition cannot slip into a sign-out
    let user_id = state
        .pending_additions
        .lock()
        .map_err(|_| "Account addition unavailable")?
        .get(&confirmation_id)
        .map(|pending| pending.account.user_id)
        .ok_or("Account addition expired. Try adding it again.")?;
    let _account = state.account_gates.lock(user_id).await;
    let result =
        tauri::async_runtime::spawn_blocking(move || commit_addition(&state, &confirmation_id))
            .await
            .map_err(|_| "Account addition task failed")??;
    publish(&app);
    Ok(result)
}

#[tauri::command(async)]
pub fn cancel_account_addition(
    state: tauri::State<'_, AppState>,
    confirmation_id: String,
) -> Result<(), String> {
    state
        .pending_additions
        .lock()
        .map_err(|_| "Account addition unavailable")?
        .remove(&confirmation_id);
    Ok(())
}

pub async fn refresh(
    app: &tauri::AppHandle,
    user_ids: Vec<u64>,
) -> Result<Vec<AccountSummary>, String> {
    let state = app.state::<AppState>().inner().clone();
    let _refresh = state.account_refresh.lock().await;
    let ids = {
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        if !runtime.unlocked {
            return Err("Account store is locked".into());
        }
        runtime
            .accounts
            .accounts
            .iter()
            .filter(|account| user_ids.is_empty() || user_ids.contains(&account.user_id))
            .map(|account| account.user_id)
            .collect::<Vec<_>>()
    };
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable")?;
    let mut completed = 0;
    for user_id in &ids {
        let user_id = *user_id;
        // held to the end of this account's check, so a sign-out cannot finish between
        let _account = state.account_gates.lock(user_id).await;
        let credential_state = state.clone();
        let credential = tauri::async_runtime::spawn_blocking(move || {
            let runtime = credential_state
                .runtime
                .lock()
                .map_err(|_| "Account state unavailable")?;
            let cookie = account_cookie(&runtime, user_id)?;
            Ok::<_, String>((
                cookie,
                *runtime.credential_revisions.get(&user_id).unwrap_or(&0),
            ))
        })
        .await
        .map_err(|_| "Account credential task failed")?;
        let Ok((cookie, revision)) = credential else {
            continue;
        };
        let validation = client.validate_cookie(&cookie).await;
        let user_ids = [user_id];
        let (created, moderation, avatars) = tokio::join!(
            ram_core::cached_api::fetch_public_created_at(&client, user_id),
            api::fetch_moderation_status(&client, user_id, &cookie),
            ram_core::cached_api::fetch_avatars(&client, &user_ids)
        );
        let state = state.clone();
        let (did_complete, moderation_notice) = tauri::async_runtime::spawn_blocking(move || {
            let mut runtime = state
                .runtime
                .lock()
                .map_err(|_| "Account state unavailable")?;
            if *runtime.credential_revisions.get(&user_id).unwrap_or(&0) != revision {
                return Ok((false, None));
            }
            let previous = runtime.accounts.clone();
            let Some(account) = runtime.accounts.find_by_id_mut(user_id) else {
                return Ok((false, None));
            };
            if !apply_refresh(account, validation, moderation) {
                return Ok((false, None));
            }
            if let Ok(Some(created)) = created {
                account.created_at = Some(created);
            }
            if let Ok(avatars) = avatars {
                if let Some((_, url)) = avatars.into_iter().find(|(id, _)| *id == user_id) {
                    account.avatar_url = url;
                }
            }
            let moderation_notice = crate::discord::moderation_changed(
                previous
                    .find_by_id(user_id)
                    .and_then(|account| account.moderation.as_ref()),
                account.moderation.as_ref(),
            )
            .then_some(account.user_id);
            let expired = account.cookie_expired
                && previous
                    .find_by_id(user_id)
                    .is_some_and(|previous| !previous.cookie_expired);
            let moderation_notice = moderation_notice
                .and_then(|id| runtime.accounts.find_by_id(id))
                .map(|account| {
                    account_summary(
                        account,
                        None,
                        &runtime.config,
                        *runtime
                            .credential_revisions
                            .get(&account.user_id)
                            .unwrap_or(&0),
                    )
                    .label
                });
            let expired_notice = runtime
                .accounts
                .find_by_id(user_id)
                .filter(|_| expired)
                .map(|account| {
                    account_summary(
                        account,
                        None,
                        &runtime.config,
                        *runtime
                            .credential_revisions
                            .get(&account.user_id)
                            .unwrap_or(&0),
                    )
                    .label
                });
            let notices = Some((moderation_notice, expired_notice));
            if save_runtime(&runtime).is_err() {
                runtime.accounts = previous;
                return Err("Account refresh could not be saved".to_string());
            }
            Ok((true, notices))
        })
        .await
        .map_err(|_| "Account refresh task failed")??;
        if did_complete {
            completed += 1;
            publish(app);
            if let Some((moderation, expired)) = moderation_notice {
                if let Some(label) = moderation {
                    crate::discord::moderation(app, user_id, &label);
                }
                if let Some(label) = expired {
                    crate::discord::session_expired(app, user_id, &label);
                }
            }
        }
    }
    if completed == 0 {
        return Err(
            "Accounts could not be verified. Your previous credential status was kept. Retry later, or open the account browser to check for a Roblox challenge.".into(),
        );
    }
    let _ = crate::background::refresh_presence(app, ids.clone()).await;
    if completed < ids.len() {
        return Err("Some accounts could not be refreshed. Completed updates were kept; check your connection and retry.".into());
    }
    let mut accounts = summaries(&state)?;
    accounts.retain(|account| ids.contains(&account.user_id));
    Ok(accounts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_state() -> AppState {
        use crate::state::RuntimeState;
        use ram_core::models::{AccountStore, AppConfig};
        use std::sync::{Arc, Mutex};

        AppState {
            runtime: Arc::new(Mutex::new(RuntimeState {
                accounts: AccountStore::default(),
                config: AppConfig::default(),
                config_path: Default::default(),
                session: None,
                unlocked: false,
                legacy_store: false,
                is_first_install: false,
                credential_revisions: Default::default(),
            })),
            account_refresh: Arc::new(tokio::sync::Mutex::new(())),
            account_gates: Arc::new(Default::default()),
            sign_outs: Arc::new(Default::default()),
            startup_change: Arc::new(tokio::sync::Mutex::new(())),
            pending_additions: Arc::new(Mutex::new(Default::default())),
            instances: Arc::new(Mutex::new(Default::default())),
            mac_rotated: Arc::new(Default::default()),
            launch_queue: Arc::new(tokio::sync::Mutex::new(None)),
            history: Arc::new(Mutex::new(Default::default())),
            history_io: Arc::new(tokio::sync::Mutex::new(())),
            joins: Arc::new(Default::default()),
            discord: Arc::new(Default::default()),
            private_server_checks: Arc::new(Default::default()),
            friends: Arc::new(Default::default()),
            is_shutting_down: Arc::new(Default::default()),
            export_in_progress: Arc::new(Default::default()),
            inventory_fetches: Arc::new(tokio::sync::Semaphore::new(4)),
            inventory_cache: Arc::new(ram_core::cache::ResponseCache::new(
                std::time::Duration::from_secs(60),
                32,
            )),
            presence_cache: Arc::new(ram_core::cache::ResponseCache::new(
                std::time::Duration::from_secs(2),
                2048,
            )),
        }
    }

    fn sign_out_state(directory: &std::path::Path) -> AppState {
        use crate::state::RuntimeState;
        use ram_core::models::{AccountStore, AppConfig};
        use std::sync::{Arc, Mutex};

        std::fs::create_dir_all(directory).unwrap();
        let session = crypto::create_password_session("synthetic-test-password").unwrap();
        let mut account = Account::new(1, "synthetic".into(), "Synthetic".into());
        account.encrypted_cookie = Some(crypto::encrypt_cookie("synthetic-old", &session).unwrap());
        AppState {
            runtime: Arc::new(Mutex::new(RuntimeState {
                accounts: AccountStore {
                    accounts: vec![account],
                    ..Default::default()
                },
                config: AppConfig {
                    accounts_path: directory.join("accounts.dat"),
                    use_credential_manager: false,
                    ..AppConfig::default()
                },
                config_path: directory.join("config.json"),
                session: Some(session),
                unlocked: true,
                legacy_store: false,
                is_first_install: false,
                credential_revisions: Default::default(),
            })),
            ..empty_state()
        }
    }

    #[test]
    fn a_sign_out_is_committed_only_to_the_login_it_used() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let state = sign_out_state(&directory);
        let vault = cookie_storage::SystemVault;
        let reissued = SignOut::SignedIn {
            replacement: Some("synthetic-new".into()),
        };
        assert_eq!(
            commit_sign_out(&state, 1, 0, reissued, &vault).unwrap(),
            "signedIn"
        );
        assert_eq!(
            account_cookie(&state.runtime.lock().unwrap(), 1).unwrap(),
            "synthetic-new"
        );
        assert!(commit_sign_out(&state, 1, 0, SignOut::SignedOut, &vault).is_err());
        assert!(!state.runtime.lock().unwrap().accounts.accounts[0].cookie_expired);
        assert_eq!(
            commit_sign_out(&state, 1, 1, SignOut::SignedOut, &vault).unwrap(),
            "signedOut"
        );
        assert!(state.runtime.lock().unwrap().accounts.accounts[0].cookie_expired);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_confirmed_login_clears_the_expired_flag_and_an_unverified_one_does_not() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let state = sign_out_state(&directory);
        let vault = cookie_storage::SystemVault;
        state.runtime.lock().unwrap().accounts.accounts[0].cookie_expired = true;
        // Roblox answered for the lost final logout, so the newest login is kept but unchecked
        let lost = SignOut::Unverified {
            replacement: Some("synthetic-new".into()),
        };
        assert_eq!(
            commit_sign_out(&state, 1, 0, lost, &vault).unwrap(),
            "unverified"
        );
        {
            let runtime = state.runtime.lock().unwrap();
            assert!(runtime.accounts.accounts[0].cookie_expired);
            assert_eq!(account_cookie(&runtime, 1).unwrap(), "synthetic-new");
        }
        // a check that passed without a replacement still proves the login works
        let checked = SignOut::SignedIn { replacement: None };
        assert_eq!(
            commit_sign_out(&state, 1, 1, checked, &vault).unwrap(),
            "signedIn"
        );
        assert!(!state.runtime.lock().unwrap().accounts.accounts[0].cookie_expired);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn an_addition_staged_before_a_sign_out_is_not_committed_over_it() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let state = sign_out_state(&directory);
        let vault = cookie_storage::SystemVault;
        let session = state.runtime.lock().unwrap().session.clone().unwrap();
        let mut staged = Account::new(1, "synthetic".into(), "Synthetic".into());
        staged.encrypted_cookie =
            Some(crypto::encrypt_cookie("synthetic-revoked", &session).unwrap());
        state.pending_additions.lock().unwrap().insert(
            "pending".into(),
            PendingAddition {
                account: staged,
                created_at: Instant::now(),
                revision: 0,
            },
        );
        // the sign-out revokes the staged login and saves its replacement
        let reissued = SignOut::SignedIn {
            replacement: Some("synthetic-new".into()),
        };
        commit_sign_out(&state, 1, 0, reissued, &vault).unwrap();
        assert!(commit_addition(&state, "pending").is_err());
        assert!(state.pending_additions.lock().unwrap().is_empty());
        assert_eq!(
            account_cookie(&state.runtime.lock().unwrap(), 1).unwrap(),
            "synthetic-new"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn committing_readdition_preserves_organisation_after_reopening_store() {
        use crate::state::RuntimeState;
        use ram_core::models::{AccountStore, AppConfig};
        use std::sync::{Arc, Mutex};

        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("accounts.dat");
        let session = crypto::create_password_session("synthetic-test-password").unwrap();
        let mut existing = Account::new(1, "old".into(), "Old".into());
        existing.alias = "Main".into();
        existing.group = "Farm".into();
        existing.is_pinned = true;
        existing.sort_order = 3;
        existing.friends_cache.insert(2);
        let mut replacement = Account::new(1, "new".into(), "New".into());
        replacement.encrypted_cookie =
            Some(crypto::encrypt_cookie("synthetic-replacement", &session).unwrap());
        let state = AppState {
            runtime: Arc::new(Mutex::new(RuntimeState {
                accounts: AccountStore {
                    accounts: vec![existing],
                    ..Default::default()
                },
                config: AppConfig {
                    accounts_path: path.clone(),
                    use_credential_manager: false,
                    ..AppConfig::default()
                },
                config_path: directory.join("config.json"),
                session: Some(session),
                unlocked: true,
                legacy_store: false,
                is_first_install: false,
                credential_revisions: Default::default(),
            })),
            ..empty_state()
        };
        for (index, identifier) in ["first", "retry"].into_iter().enumerate() {
            state.pending_additions.lock().unwrap().insert(
                identifier.into(),
                PendingAddition {
                    account: replacement.clone(),
                    created_at: Instant::now(),
                    revision: index as u64,
                },
            );
            let summary = commit_addition(&state, identifier).unwrap();
            assert_eq!(summary.credential_revision, index as u64 + 1);
            assert_eq!(
                summaries(&state).unwrap()[0].credential_revision,
                summary.credential_revision
            );
            assert_eq!(summary.alias, "Main");
            assert_eq!(summary.group, "Farm");
            assert!(summary.is_pinned);
            assert_eq!(summary.sort_order, 3);
        }
        let (store, session) =
            crypto::unlock_with_password(&path, "synthetic-test-password").unwrap();
        assert_eq!(store.accounts.len(), 1);
        let account = &store.accounts[0];
        assert_eq!(account.alias, "Main");
        assert_eq!(account.group, "Farm");
        assert!(account.is_pinned);
        assert_eq!(account.sort_order, 3);
        assert!(account.friends_cache.contains(&2));
        assert_eq!(account.username, "new");
        assert_eq!(
            crypto::decrypt_cookie(account.encrypted_cookie.as_deref().unwrap(), &session).unwrap(),
            "synthetic-replacement"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
}
