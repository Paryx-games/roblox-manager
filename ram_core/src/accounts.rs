use crate::{
    auth::CHALLENGE_MARKER,
    error::CoreError,
    models::{Account, ModerationInfo},
};

fn credential_was_rejected(error: &CoreError) -> bool {
    // forbidden responses can request a challenge without invalidating the session
    matches!(error, CoreError::RobloxApi { status: 401, .. })
}

pub fn apply_validation(
    account: &mut Account,
    validation: Result<(u64, String, String), CoreError>,
) -> bool {
    match validation {
        Ok((user_id, username, display_name)) if user_id == account.user_id => {
            account.username = username;
            account.display_name = display_name;
            account.cookie_expired = false;
            account.last_validated = Some(chrono::Utc::now());
        }
        Ok(_) => account.cookie_expired = true,
        Err(ref error) if credential_was_rejected(error) => account.cookie_expired = true,
        Err(_) => return false,
    }
    true
}

const LOCKED_REASON: &str = "Roblox has locked this account until you confirm you're human. Open the browser as this account to unlock it.";
const MODERATED_REASON: &str =
    "Roblox has restricted this account. Open the browser as this account to review the notice.";

/// A refused login check can itself say the account is locked or moderated.
/// Only Roblox's own error messages count, so proxy and error pages never do.
fn validation_restriction(
    validation: &Result<(u64, String, String), CoreError>,
) -> Option<ModerationInfo> {
    let body = match validation {
        Err(CoreError::CookieRejectedWithReason(body)) => body,
        Err(CoreError::RobloxApi {
            status: 403,
            message,
        }) => message,
        _ => return None,
    };
    let (challenged, body) = match body.strip_prefix(CHALLENGE_MARKER) {
        Some(rest) => (true, rest),
        None => (false, body.as_str()),
    };
    let messages = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            Some(
                value
                    .get("errors")?
                    .as_array()?
                    .iter()
                    .filter_map(|error| error.get("message")?.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase(),
            )
        })
        .unwrap_or_default();
    let mentions = |words: &[&str]| words.iter().any(|word| messages.contains(word));
    let is_locked = challenged || mentions(&["challenge", "locked", "suspicious"]);
    if !is_locked && !mentions(&["moderated"]) {
        return None;
    }
    Some(ModerationInfo {
        is_locked,
        reason: Some(
            if is_locked {
                LOCKED_REASON
            } else {
                MODERATED_REASON
            }
            .into(),
        ),
        last_checked: Some(chrono::Utc::now()),
        ..Default::default()
    })
}

/// Applies one account check. Returns false when nothing conclusive was learned.
/// A restriction is only cleared by a check that also confirmed the login.
pub fn apply_refresh(
    account: &mut Account,
    validation: Result<(u64, String, String), CoreError>,
    moderation: Result<Option<ModerationInfo>, CoreError>,
) -> bool {
    let restriction = validation_restriction(&validation);
    let validated = apply_validation(account, validation);
    let found = match (moderation, restriction) {
        (Ok(Some(mut found)), restriction) => {
            found.is_locked |= restriction.is_some_and(|value| value.is_locked);
            Some(found)
        }
        (_, Some(restriction)) => Some(restriction),
        (Ok(None), None) if validated => {
            account.moderation = None;
            return true;
        }
        _ => None,
    };
    let Some(found) = found else {
        return validated;
    };
    account.moderation = merge_moderation(account.moderation.take(), Some(found));
    true
}

pub fn merge_moderation(
    previous: Option<ModerationInfo>,
    current: Option<ModerationInfo>,
) -> Option<ModerationInfo> {
    current.map(|mut current| {
        if let Some(previous) = previous {
            if current.reason.is_none() {
                current.reason = previous.reason;
            }
            if current.expires_at.is_none() {
                current.expires_at = previous.expires_at;
            }
        }
        current
    })
}

pub fn merge_replacement(existing: &Account, account: Account) -> Account {
    let mut updated = existing.clone();
    updated.username = account.username;
    updated.display_name = account.display_name;
    updated.encrypted_cookie = account.encrypted_cookie;
    updated.cookie_expired = account.cookie_expired;
    updated.last_validated = account.last_validated;
    updated.moderation = account.moderation;
    if account.created_at.is_some() {
        updated.created_at = account.created_at;
    }
    if !account.avatar_url.is_empty() {
        updated.avatar_url = account.avatar_url;
    }
    updated
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_refresh_preserves_all_cached_account_data() {
        let mut account = Account::new(1, "Cached".into(), "Cached name".into());
        account.last_validated = Some(chrono::Utc::now());
        account.cookie_expired = true;
        account.moderation = Some(ModerationInfo {
            reason: Some("Synthetic restriction".into()),
            ..Default::default()
        });
        let previous = serde_json::to_value(&account).unwrap();
        assert!(!apply_validation(&mut account, Err(CoreError::RateLimited)));
        assert_eq!(serde_json::to_value(&account).unwrap(), previous);
    }

    #[test]
    fn refused_login_checks_report_locks_and_moderation() {
        let rejected = |body: &str| Err(CoreError::CookieRejectedWithReason(body.into()));
        let refresh = |validation| {
            let mut account = Account::new(1, "Cached".into(), "Cached name".into());
            let changed = apply_refresh(&mut account, validation, Err(CoreError::RateLimited));
            (changed, account)
        };
        for body in [
            r#"{"errors":[{"code":0,"message":"Challenge is required to authorize the request"}]}"#,
            r#"[challenge] "#,
        ] {
            let (changed, account) = refresh(rejected(body));
            assert!(changed && !account.cookie_expired && !account.can_launch());
            assert!(account.moderation.unwrap().is_locked);
        }
        let (changed, account) =
            refresh(rejected(r#"{"errors":[{"message":"User is moderated"}]}"#));
        assert!(changed && !account.moderation.unwrap().is_locked);
        for body in [
            "<html>security challenge locked</html>",
            r#"{"errors":[{"message":"Forbidden"}]}"#,
            "",
        ] {
            let (changed, account) = refresh(rejected(body));
            assert!(!changed && account.moderation.is_none());
        }
    }

    #[test]
    fn only_a_confirmed_login_clears_a_restriction() {
        let mut account = Account::new(1, "Cached".into(), "Cached name".into());
        account.moderation = Some(ModerationInfo {
            is_locked: true,
            ..Default::default()
        });
        assert!(!apply_refresh(
            &mut account,
            Err(CoreError::CookieRejected),
            Ok(None)
        ));
        assert!(account.moderation.is_some());
        assert!(apply_refresh(
            &mut account,
            Ok((1, "Cached".into(), "Cached name".into())),
            Ok(None)
        ));
        assert!(account.moderation.is_none());
    }

    #[test]
    fn moderation_refresh_keeps_missing_details_but_can_clear_a_restriction() {
        let previous = ModerationInfo {
            reason: Some("Synthetic restriction".into()),
            expires_at: Some(chrono::Utc::now()),
            ..Default::default()
        };
        let refreshed =
            merge_moderation(Some(previous.clone()), Some(ModerationInfo::default())).unwrap();
        assert_eq!(refreshed.reason, previous.reason);
        assert_eq!(refreshed.expires_at, previous.expires_at);
        assert!(merge_moderation(Some(previous.clone()), None).is_none());
        let current = ModerationInfo {
            reason: Some("New restriction".into()),
            expires_at: Some(chrono::Utc::now() + chrono::Duration::days(1)),
            ..Default::default()
        };
        let refreshed = merge_moderation(Some(previous), Some(current.clone())).unwrap();
        assert_eq!(refreshed.reason, current.reason);
        assert_eq!(refreshed.expires_at, current.expires_at);
    }

    #[test]
    fn replacement_preserves_cached_metadata_until_new_values_are_available() {
        let mut existing = Account::new(1, "Old".into(), "Old".into());
        existing.avatar_url = "https://example.invalid/cached.png".into();
        existing.created_at = Some(chrono::Utc::now());
        existing.friends_cache.insert(2);
        let replacement = Account::new(1, "New".into(), "New".into());
        let updated = merge_replacement(&existing, replacement.clone());
        assert_eq!(updated.avatar_url, existing.avatar_url);
        assert_eq!(updated.created_at, existing.created_at);
        assert_eq!(updated.friends_cache, existing.friends_cache);
        let replacement = Account {
            avatar_url: "https://example.invalid/new.png".into(),
            created_at: Some(chrono::Utc::now() + chrono::Duration::days(1)),
            ..replacement
        };
        let updated = merge_replacement(&existing, replacement.clone());
        assert_eq!(updated.avatar_url, replacement.avatar_url);
        assert_eq!(updated.created_at, replacement.created_at);
    }

    #[test]
    fn replacing_credentials_keeps_account_organisation() {
        let mut existing = Account::new(1, "old".into(), "Old".into());
        existing.alias = "Main".into();
        existing.group = "Farm".into();
        existing.tag_ids = vec!["synthetic-tag".into()];
        existing.is_pinned = true;
        existing.sort_order = 3;
        existing.last_used = Some(chrono::Utc::now());
        let updated = merge_replacement(&existing, Account::new(1, "new".into(), "New".into()));
        assert_eq!(updated.username, "new");
        assert_eq!(updated.alias, existing.alias);
        assert_eq!(updated.group, existing.group);
        assert_eq!(updated.tag_ids, existing.tag_ids);
        assert!(updated.is_pinned);
        assert_eq!(updated.sort_order, 3);
        assert_eq!(updated.last_used, existing.last_used);
    }

    #[test]
    fn transient_errors_do_not_expire_credentials() {
        assert!(!credential_was_rejected(&CoreError::RateLimited));
        assert!(!credential_was_rejected(&CoreError::RobloxApi {
            status: 503,
            message: String::new()
        }));
        assert!(credential_was_rejected(&CoreError::RobloxApi {
            status: 401,
            message: String::new()
        }));
    }

    #[test]
    fn forbidden_and_csrf_failures_do_not_expire_credentials() {
        let failures = [
            CoreError::CookieRejected,
            CoreError::CookieRejectedWithReason("Synthetic challenge required".into()),
            CoreError::AuthFailed("403 Forbidden after CSRF retries".into()),
            CoreError::RobloxApi {
                status: 403,
                message: String::new(),
            },
        ];
        for failure in failures {
            assert!(!credential_was_rejected(&failure));
        }
    }

    #[test]
    fn validation_changes_credential_status_only_with_an_authentication_verdict() {
        let mut account = Account::new(1, "Original".into(), "Original".into());
        assert!(!apply_validation(
            &mut account,
            Err(CoreError::CookieRejected)
        ));
        assert!(!account.cookie_expired);
        assert!(account.last_validated.is_none());
        assert!(apply_validation(
            &mut account,
            Err(CoreError::RobloxApi {
                status: 401,
                message: String::new(),
            })
        ));
        assert!(account.cookie_expired);
        assert!(!apply_validation(
            &mut account,
            Err(CoreError::CookieRejected)
        ));
        assert!(account.cookie_expired);
        assert!(apply_validation(
            &mut account,
            Ok((1, "Updated".into(), "Updated name".into()))
        ));
        assert!(!account.cookie_expired);
        assert_eq!(account.username, "Updated");
        assert!(account.last_validated.is_some());
        assert!(apply_validation(
            &mut account,
            Ok((2, "Other user".into(), "Other".into()))
        ));
        assert!(account.cookie_expired);
        assert_eq!(account.user_id, 1);
        assert_eq!(account.username, "Updated");
    }
}
