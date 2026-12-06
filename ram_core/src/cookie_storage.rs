//! Where each account cookie lives, and moving cookies between the two places:
//! encrypted inside the account store, or in Windows Credential Manager.

use crate::{
    crypto::{self, StoreSession},
    models::{Account, AccountStore},
    CoreError,
};

/// The per-account credential entries, abstracted so moves can be tested
/// without touching the real credential store.
pub trait CookieVault {
    fn find(&self, user_id: u64) -> Result<Option<String>, CoreError>;
    fn store(&self, user_id: u64, cookie: &str) -> Result<(), CoreError>;
    fn delete(&self, user_id: u64) -> Result<(), CoreError>;
}

/// Windows Credential Manager.
pub struct SystemVault;

impl CookieVault for SystemVault {
    fn find(&self, user_id: u64) -> Result<Option<String>, CoreError> {
        crypto::credential_find(user_id)
    }

    fn store(&self, user_id: u64, cookie: &str) -> Result<(), CoreError> {
        crypto::credential_store(user_id, cookie)
    }

    fn delete(&self, user_id: u64) -> Result<(), CoreError> {
        crypto::credential_delete(user_id)
    }
}

/// Read an account's cookie from wherever it actually is.
///
/// An encrypted cookie in the store is always the newest copy, because every
/// write to the vault clears it. Reading in that order does not depend on the
/// storage setting, so accounts saved before the setting moved cookies (or
/// during an interrupted move) stay usable.
pub fn load(
    account: &Account,
    session: Option<&StoreSession>,
    vault: &dyn CookieVault,
) -> Result<String, CoreError> {
    match account.encrypted_cookie.as_deref() {
        Some(encrypted) => {
            let session =
                session.ok_or_else(|| CoreError::Crypto("account store is locked".into()))?;
            crypto::decrypt_cookie(encrypted, session)
        }
        None => vault
            .find(account.user_id)?
            .ok_or_else(|| CoreError::Keyring("this account has no stored credential".into())),
    }
}

/// Put a newly issued cookie on an account, in the vault when that is the
/// storage setting. If the vault refuses it the cookie stays encrypted on the
/// account, which [`load`] reads first, so a new login is never dropped.
pub fn replace(
    account: &mut Account,
    cookie: &str,
    session: &StoreSession,
    vault: &dyn CookieVault,
    use_vault: bool,
) -> Result<(), CoreError> {
    account.encrypted_cookie = Some(crypto::encrypt_cookie(cookie, session)?);
    if use_vault && vault.store(account.user_id, cookie).is_ok() {
        account.encrypted_cookie = None;
    }
    Ok(())
}

/// Copy every stored cookie into the vault and return a store without them.
/// Nothing is removed from `store`; the caller persists the returned copy.
pub fn move_to_vault(
    store: &AccountStore,
    session: &StoreSession,
    vault: &dyn CookieVault,
) -> Result<AccountStore, CoreError> {
    let mut candidate = store.clone();
    let mut written = Vec::new();
    for account in &mut candidate.accounts {
        let Some(encrypted) = account.encrypted_cookie.take() else {
            continue;
        };
        let result = crypto::decrypt_cookie(&encrypted, session)
            .and_then(|cookie| vault.store(account.user_id, &cookie));
        if let Err(error) = result {
            delete_all(&written, vault);
            return Err(error);
        }
        written.push(account.user_id);
    }
    Ok(candidate)
}

/// Return a store that holds every cookie the vault has for its accounts. The
/// vault is left untouched so the caller can delete entries only after the
/// returned copy is durable.
pub fn copy_from_vault(
    store: &AccountStore,
    session: &StoreSession,
    vault: &dyn CookieVault,
) -> Result<AccountStore, CoreError> {
    let mut candidate = store.clone();
    for account in &mut candidate.accounts {
        if account.encrypted_cookie.is_some() {
            continue;
        }
        // an account with no credential anywhere must not block the others
        if let Some(cookie) = vault.find(account.user_id)? {
            account.encrypted_cookie = Some(crypto::encrypt_cookie(&cookie, session)?);
        }
    }
    Ok(candidate)
}

/// Best-effort removal of vault entries that are no longer the live copy.
/// Returns how many could not be removed.
pub fn delete_all(user_ids: &[u64], vault: &dyn CookieVault) -> usize {
    user_ids
        .iter()
        .filter(|user_id| vault.delete(**user_id).is_err())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::HashMap};

    #[derive(Default)]
    struct FakeVault {
        entries: RefCell<HashMap<u64, String>>,
        rejected: Option<u64>,
    }

    impl CookieVault for FakeVault {
        fn find(&self, user_id: u64) -> Result<Option<String>, CoreError> {
            Ok(self.entries.borrow().get(&user_id).cloned())
        }

        fn store(&self, user_id: u64, cookie: &str) -> Result<(), CoreError> {
            if self.rejected == Some(user_id) {
                return Err(CoreError::Keyring("synthetic failure".into()));
            }
            self.entries.borrow_mut().insert(user_id, cookie.into());
            Ok(())
        }

        fn delete(&self, user_id: u64) -> Result<(), CoreError> {
            self.entries.borrow_mut().remove(&user_id);
            Ok(())
        }
    }

    fn synthetic_store(session: &StoreSession) -> AccountStore {
        let accounts = [1, 2].map(|user_id| {
            let mut account = Account::new(user_id, "synthetic".into(), "Synthetic".into());
            account.encrypted_cookie =
                Some(crypto::encrypt_cookie(&format!("SYNTHETIC-{user_id}"), session).unwrap());
            account
        });
        AccountStore {
            accounts: accounts.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn cookies_stay_readable_through_a_round_trip() {
        let session = crypto::create_password_session("synthetic-password").unwrap();
        let vault = FakeVault::default();
        let original = synthetic_store(&session);

        let moved = move_to_vault(&original, &session, &vault).unwrap();
        assert!(moved.accounts.iter().all(|a| a.encrypted_cookie.is_none()));
        let restored = copy_from_vault(&moved, &session, &vault).unwrap();
        assert_eq!(delete_all(&[1, 2], &vault), 0);

        for store in [&original, &restored] {
            assert_eq!(
                load(&store.accounts[1], Some(&session), &vault).unwrap(),
                "SYNTHETIC-2"
            );
        }
    }

    #[test]
    fn a_replaced_cookie_is_read_back_even_when_the_vault_refuses_it() {
        let session = crypto::create_password_session("synthetic-password").unwrap();
        for (use_vault, rejected) in [(false, None), (true, None), (true, Some(1))] {
            let vault = FakeVault {
                rejected,
                ..Default::default()
            };
            let mut store = synthetic_store(&session);
            replace(
                &mut store.accounts[0],
                "SYNTHETIC-NEW",
                &session,
                &vault,
                use_vault,
            )
            .unwrap();
            assert_eq!(
                store.accounts[0].encrypted_cookie.is_none(),
                use_vault && rejected.is_none()
            );
            assert_eq!(
                load(&store.accounts[0], Some(&session), &vault).unwrap(),
                "SYNTHETIC-NEW"
            );
        }
    }

    #[test]
    fn a_failed_move_leaves_no_partial_vault_entries() {
        let session = crypto::create_password_session("synthetic-password").unwrap();
        let vault = FakeVault {
            rejected: Some(2),
            ..Default::default()
        };
        assert!(move_to_vault(&synthetic_store(&session), &session, &vault).is_err());
        assert!(vault.entries.borrow().is_empty());
    }

    #[test]
    fn the_encrypted_copy_wins_over_a_stale_vault_entry() {
        let session = crypto::create_password_session("synthetic-password").unwrap();
        let vault = FakeVault::default();
        vault.store(1, "SYNTHETIC-STALE").unwrap();
        let store = synthetic_store(&session);
        assert_eq!(
            load(&store.accounts[0], Some(&session), &vault).unwrap(),
            "SYNTHETIC-1"
        );
        let copied = copy_from_vault(&store, &session, &vault).unwrap();
        assert_eq!(
            copied.accounts[0].encrypted_cookie,
            store.accounts[0].encrypted_cookie
        );
    }

    #[test]
    fn an_account_without_any_credential_does_not_block_a_move() {
        let session = crypto::create_password_session("synthetic-password").unwrap();
        let vault = FakeVault::default();
        let mut store = synthetic_store(&session);
        store.accounts[0].encrypted_cookie = None;
        let copied = copy_from_vault(&store, &session, &vault).unwrap();
        assert!(copied.accounts[0].encrypted_cookie.is_none());
        assert!(load(&copied.accounts[0], Some(&session), &vault).is_err());
    }
}
