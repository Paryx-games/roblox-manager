use crate::{account_cookie, state::AppState};
use ram_core::{
    api,
    auth::RobloxClient,
    friends::FriendUser,
    instances::normalize_job_id,
    server_players::{self, Known, Roster, ServerPlayer},
};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ServerCheck {
    #[serde(flatten)]
    check: api::PrivateServerCheck,
    ownership: &'static str,
    message: String,
}

fn ownership_status(
    check: &api::PrivateServerCheck,
    managed_owner: bool,
    complete: bool,
    checked: usize,
    saved: usize,
) -> &'static str {
    match check.owner_id {
        Some(_) if managed_owner => "owned",
        Some(_) => "not-owned",
        None if check.status == "valid" && complete && checked > 0 && checked == saved => {
            "not-owned"
        }
        None => "unknown",
    }
}

fn lookup_failure(error: &ram_core::CoreError) -> &'static str {
    match error {
        ram_core::CoreError::RateLimited => {
            "Roblox rate-limited the ownership check. Wait and refresh status"
        }
        ram_core::CoreError::CookieRejected
        | ram_core::CoreError::CookieRejectedWithReason(_)
        | ram_core::CoreError::RobloxApi { status: 401, .. } => {
            "An account could not authenticate for the ownership check. Refresh accounts and retry"
        }
        _ => "The ownership check could not finish. Refresh status to retry",
    }
}

fn merge_check(current: &mut api::PrivateServerCheck, result: api::PrivateServerCheck) {
    if result.owner_id.is_some() || result.status == "valid" || current.status != "valid" {
        *current = result;
    }
}

/// Friend lists change slowly, so one per viewing login is kept this long.
const FRIENDS_TTL: std::time::Duration = std::time::Duration::from_secs(600);
/// Friends checked for presence in one server, in batches of 100.
const MAX_FRIEND_CHECKS: usize = 500;

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerList {
    available: bool,
    message: Option<String>,
    max_players: Option<u64>,
    players: Vec<ServerPlayer>,
}

impl PlayerList {
    fn unavailable(message: impl Into<String>) -> Self {
        Self {
            available: false,
            message: Some(message.into()),
            max_players: None,
            players: Vec::new(),
        }
    }
}

struct OwnAccount {
    user_id: u64,
    revision: u64,
    username: String,
    display_name: String,
    job_id: Option<String>,
    usable: bool,
}

struct PlayerContext {
    server: ram_core::models::PrivateServer,
    accounts: Vec<OwnAccount>,
    anonymize: bool,
}

fn player_context(state: &AppState, index: usize) -> Result<PlayerContext, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable")?;
    if !runtime.unlocked {
        return Err("Unlock accounts to see who is playing".into());
    }
    let server = runtime
        .config
        .private_servers
        .get(index)
        .cloned()
        .ok_or("Private server not found")?;
    let accounts = runtime
        .accounts
        .accounts
        .iter()
        .map(|account| OwnAccount {
            user_id: account.user_id,
            revision: *runtime
                .credential_revisions
                .get(&account.user_id)
                .unwrap_or(&0),
            username: account.username.clone(),
            display_name: account.display_name.clone(),
            job_id: normalize_job_id(account.last_presence.game_id.as_deref()),
            usable: !account.cookie_expired,
        })
        .collect();
    Ok(PlayerContext {
        server,
        accounts,
        anonymize: runtime.config.anonymize_names,
    })
}

async fn friends_of(
    state: &AppState,
    client: &RobloxClient,
    cookie: &str,
    key: (u64, u64),
) -> Vec<FriendUser> {
    let cached = state
        .private_server_checks
        .friends
        .lock()
        .ok()
        .and_then(|cache| cache.get(&key).cloned())
        .filter(|(at, _)| at.elapsed() < FRIENDS_TTL);
    if let Some((_, friends)) = cached {
        return friends;
    }
    // names are a bonus: without the list, players simply stay unnamed
    let friends = match ram_core::friends::fetch_users(client, cookie, key.0).await {
        Ok(friends) => friends,
        Err(error) => {
            if matches!(error, ram_core::CoreError::RateLimited) {
                state.private_server_checks.rate_limited();
            }
            return Vec::new();
        }
    };
    if let Ok(mut cache) = state.private_server_checks.friends.lock() {
        cache.insert(key, (std::time::Instant::now(), friends.clone()));
    }
    friends
}

/// Accounts and friends of the viewer that report being in this exact server.
async fn confirmed_players(
    state: &AppState,
    client: &RobloxClient,
    cookie: &str,
    viewer: (u64, u64),
    context: &PlayerContext,
    roster: &Roster,
) -> Vec<Known> {
    let Some(job) = &roster.job_id else {
        return Vec::new();
    };
    let mut candidates: Vec<Known> = context
        .accounts
        .iter()
        .map(|account| Known {
            user_id: account.user_id,
            username: account.username.clone(),
            display_name: account.display_name.clone(),
        })
        .collect();
    let own: HashSet<u64> = candidates.iter().map(|known| known.user_id).collect();
    candidates.extend(
        friends_of(state, client, cookie, viewer)
            .await
            .into_iter()
            .filter(|friend| friend.user_id > 0 && !own.contains(&friend.user_id))
            .take(MAX_FRIEND_CHECKS)
            .map(|friend| Known {
                user_id: friend.user_id,
                username: friend.username,
                display_name: friend.display_name,
            }),
    );
    let mut present: HashSet<u64> = context
        .accounts
        .iter()
        .filter(|account| account.job_id.as_ref() == Some(job))
        .map(|account| account.user_id)
        .collect();
    let ids: Vec<u64> = candidates.iter().map(|known| known.user_id).collect();
    for batch in ids.chunks(100) {
        if state.private_server_checks.paused() {
            break;
        }
        let presences = match api::fetch_presences(client, cookie, batch).await {
            Ok(presences) => presences,
            Err(error) => {
                if matches!(error, ram_core::CoreError::RateLimited) {
                    state.private_server_checks.rate_limited();
                }
                break;
            }
        };
        apply_presences(
            &mut present,
            presences.into_iter().map(|(user_id, presence)| {
                (user_id, normalize_job_id(presence.game_id.as_deref()))
            }),
            job,
        );
    }
    candidates.retain(|known| present.contains(&known.user_id));
    candidates
}

/// A fresh presence replaces what was known: an account that reported this
/// server earlier but now reports another is no longer in it.
fn apply_presences(
    present: &mut HashSet<u64>,
    reports: impl IntoIterator<Item = (u64, Option<String>)>,
    job: &String,
) {
    for (user_id, current) in reports {
        if current.as_ref() == Some(job) {
            present.insert(user_id);
        } else {
            present.remove(&user_id);
        }
    }
}

/// Fill in names Roblox left out of a friend or player entry.
async fn name_players(
    state: &AppState,
    client: &RobloxClient,
    cookie: &str,
    players: &mut [ServerPlayer],
) {
    if state.private_server_checks.paused() {
        return;
    }
    let missing: Vec<u64> = players
        .iter()
        .filter(|player| player.username.is_empty())
        .filter_map(|player| player.user_id)
        .collect();
    if missing.is_empty() {
        return;
    }
    let body = serde_json::json!({ "userIds": missing, "excludeBannedUsers": false });
    let page = match client
        .post_json::<serde_json::Value>("https://users.roblox.com/v1/users", cookie, Some(&body))
        .await
    {
        Ok(page) => page,
        Err(error) => {
            if matches!(error, ram_core::CoreError::RateLimited) {
                state.private_server_checks.rate_limited();
            }
            return;
        }
    };
    for row in page["data"].as_array().into_iter().flatten() {
        let Some(player) = players
            .iter_mut()
            .find(|player| player.user_id.is_some() && player.user_id == row["id"].as_u64())
        else {
            continue;
        };
        player.username = row["name"].as_str().unwrap_or_default().to_string();
        player.display_name = row["displayName"].as_str().unwrap_or_default().to_string();
    }
}

/// With anonymized names, the user's own accounts are not identified here either.
fn hide_own_accounts(players: &mut [ServerPlayer], accounts: &[OwnAccount]) {
    for player in players {
        if accounts
            .iter()
            .any(|account| Some(account.user_id) == player.user_id)
        {
            *player = ServerPlayer {
                user_id: None,
                username: String::new(),
                display_name: "Your account".into(),
                avatar_url: String::new(),
            };
        }
    }
}

/// The accounts a lookup may use, with the login each was using.
fn usable_logins(context: &PlayerContext) -> Vec<(u64, u64)> {
    context
        .accounts
        .iter()
        .filter(|account| account.usable)
        .map(|account| (account.user_id, account.revision))
        .collect()
}

/// Who is playing in one server, and whether own accounts were hidden in it.
/// The flag travels with the list, so it is never published under a name
/// setting other than the one it was built for.
async fn load_players(state: &AppState, index: usize) -> Result<(PlayerList, bool), String> {
    let state = state.clone();
    let service = state.private_server_checks.clone();
    let _turn = service.gate.lock().await;
    // a cache clear while Roblox answers must not be undone by this lookup
    let generation = service.generation();
    let context = player_context(&state, index)?;
    let server = &context.server;
    let key = (server.place_id, server.link_code.clone());
    let mut entry = service.player_entry(&key);
    let logins = usable_logins(&context);
    if let Some(shown) = &entry.shown {
        if shown.at.elapsed() < shown.fresh_for()
            && shown.logins == logins
            && shown.anonymize == context.anonymize
        {
            return Ok((shown.list.clone(), shown.anonymize));
        }
    }
    if service.paused() {
        return Ok((PlayerList::unavailable(RATE_LIMITED), context.anonymize));
    }
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable")?;
    let mut unreadable = false;
    let owner = service.entries.lock().ok().and_then(|entries| {
        entries
            .get(&index)
            .and_then(|check| check.result.as_ref())
            .and_then(|result| result.check.owner_id)
    });
    let users: Vec<u64> = logins.iter().map(|(user_id, _)| *user_id).collect();
    let candidates: Vec<&OwnAccount> = viewer_order(&users, entry.viewer, owner, entry.misses)
        .into_iter()
        .filter_map(|user| {
            context
                .accounts
                .iter()
                .find(|account| account.user_id == user)
        })
        .collect();
    for account in &candidates {
        let reader = state.clone();
        let user_id = account.user_id;
        let cookie = tauri::async_runtime::spawn_blocking(move || {
            let runtime = reader.runtime.lock().ok()?;
            account_cookie(&runtime, user_id).ok()
        })
        .await
        .map_err(|_| "Player lookup task failed")?;
        let Some(cookie) = cookie else {
            continue;
        };
        if entry.access.is_none() {
            entry.access = match api::resolve_private_server_access(
                &client,
                &cookie,
                server.place_id,
                &server.link_code,
            )
            .await
            {
                Ok(access) => Some(access),
                Err(ram_core::CoreError::RateLimited) => {
                    service.rate_limited();
                    return Ok((PlayerList::unavailable(RATE_LIMITED), context.anonymize));
                }
                Err(_) => None,
            };
        }
        let Some(access_code) = &entry.access else {
            continue;
        };
        let roster = match server_players::fetch_roster(
            &client,
            &cookie,
            server.place_id,
            access_code,
        )
        .await
        {
            Ok(Some(roster)) => roster,
            Ok(None) => continue,
            Err(ram_core::CoreError::RateLimited) => {
                service.rate_limited();
                return Ok((PlayerList::unavailable(RATE_LIMITED), context.anonymize));
            }
            Err(_) => {
                unreadable = true;
                continue;
            }
        };
        let viewer = (account.user_id, account.revision);
        let confirmed = if roster.playing > 0 {
            confirmed_players(&state, &client, &cookie, viewer, &context, &roster).await
        } else {
            Vec::new()
        };
        let ids: Vec<u64> = roster
            .listed
            .iter()
            .filter_map(|player| player.user_id)
            .chain(confirmed.iter().map(|known| known.user_id))
            .collect();
        // pictures and names are optional: a rate limit starts the shared pause and
        // stops the rest, while any other failure just leaves a blank image
        let user_images = if service.paused() {
            Default::default()
        } else {
            match ram_core::cached_api::fetch_avatars(&client, &ids).await {
                Ok(images) => images.into_iter().collect(),
                Err(error) => {
                    if matches!(error, ram_core::CoreError::RateLimited) {
                        service.rate_limited();
                    }
                    Default::default()
                }
            }
        };
        let token_images = if service.paused() {
            Default::default()
        } else {
            match server_players::fetch_token_images(&client, &roster.tokens).await {
                Ok(images) => images,
                Err(error) => {
                    if matches!(error, ram_core::CoreError::RateLimited) {
                        service.rate_limited();
                    }
                    Default::default()
                }
            }
        };
        let mut players =
            server_players::assemble(&roster, &confirmed, &user_images, &token_images);
        name_players(&state, &client, &cookie, &mut players).await;
        drop(cookie);
        // Anonymising may have been switched on, or the logins changed, while
        // Roblox was answering, so decide from the settings as they are now.
        let current = player_context(&state, index)?;
        if current.server != context.server {
            return Err("This bookmark changed while loading".into());
        }
        if usable_logins(&current) != logins {
            return Err("The accounts changed while loading. Try again.".into());
        }
        let anonymize = context.anonymize || current.anonymize;
        if anonymize {
            hide_own_accounts(&mut players, &current.accounts);
        }
        let list = PlayerList {
            available: true,
            message: None,
            max_players: roster.max_players,
            players,
        };
        entry.viewer = Some(viewer.0);
        entry.shown = Some(Shown {
            at: std::time::Instant::now(),
            logins,
            anonymize,
            list: list.clone(),
        });
        service.remember_players(generation, key, entry);
        return Ok((list, anonymize));
    }
    // counts only: invitation and access codes never reach the log
    tracing::info!(
        event = "private_server_players",
        accounts_tried = candidates.len(),
        link_opened = entry.access.is_some(),
        listed = false
    );
    entry.misses = entry.misses.wrapping_add(1);
    let list = PlayerList::unavailable(if unreadable {
        "Players could not be loaded"
    } else if entry.access.is_none() {
        "RM could not open this server link with the accounts tried"
    } else {
        "Roblox did not include this server in the list it gave the accounts tried"
    });
    entry.shown = Some(Shown {
        at: std::time::Instant::now(),
        logins,
        anonymize: context.anonymize,
        list: list.clone(),
    });
    service.remember_players(generation, key, entry);
    Ok((list, context.anonymize))
}

#[derive(Default)]
pub struct CheckCache {
    entries: std::sync::Mutex<std::collections::HashMap<usize, CachedCheck>>,
    requested: std::sync::Mutex<std::collections::HashSet<usize>>,
    notify: tokio::sync::Notify,
    friends: std::sync::Mutex<FriendLists>,
    players: std::sync::Mutex<std::collections::HashMap<(u64, String), PlayerEntry>>,
    /// Player lists by bookmark address, as last published to the interface.
    player_lists: std::sync::Mutex<std::collections::HashMap<String, StoredList>>,
    /// Whether the Private Servers workspace is on screen. Lookups only run then.
    players_active: std::sync::atomic::AtomicBool,
    players_wake: tokio::sync::Notify,
    generation: std::sync::atomic::AtomicU64,
    /// The newest visibility call applied, by the order the interface sent them.
    players_sequence: std::sync::Mutex<u64>,
    /// Ownership checks and player lookups use the same Roblox service, so only
    /// one of them runs at a time.
    gate: tokio::sync::Mutex<()>,
    cooldown: std::sync::Mutex<Cooldown>,
    owned: api::OwnedServerCache,
}

/// How long server lookups stay quiet after Roblox rate limits one.
const RATE_LIMIT_PAUSE: std::time::Duration = std::time::Duration::from_secs(300);
/// A player list this recent is shown again instead of being fetched.
const PLAYERS_TTL: std::time::Duration = std::time::Duration::from_secs(90);
/// A server Roblox would not show is asked about far less often.
const UNLISTED_TTL: std::time::Duration = std::time::Duration::from_secs(600);
/// Bookmarks are rechecked this often on their own. "Refresh status" is immediate.
const CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1800);
/// The gap left between accounts, so a check never arrives as one burst.
const ACCOUNT_PAUSE: std::time::Duration = std::time::Duration::from_millis(1500);
/// How many accounts may read the server list while looking for an owner.
const OWNER_LOOKUPS: usize = 3;
/// How many accounts one player lookup tries.
const PLAYER_VIEWERS: usize = 3;

/// The account that saw the server last, then its owner, then the others in
/// turn so that every account is eventually tried.
fn viewer_order(users: &[u64], viewer: Option<u64>, owner: Option<u64>, turn: usize) -> Vec<u64> {
    let mut order: Vec<u64> = Vec::new();
    for preferred in [viewer, owner].into_iter().flatten() {
        if users.contains(&preferred) && !order.contains(&preferred) {
            order.push(preferred);
        }
    }
    let rest: Vec<u64> = users
        .iter()
        .copied()
        .filter(|user| !order.contains(user))
        .collect();
    let spare = PLAYER_VIEWERS.saturating_sub(order.len());
    let start = turn.saturating_mul(spare);
    order.extend((0..spare.min(rest.len())).map(|step| rest[(start + step) % rest.len()]));
    order
}
const RATE_LIMITED: &str = "Roblox is rate limiting server lookups. RM will retry in a few minutes";

#[derive(Default)]
struct Cooldown(Option<std::time::Instant>);

impl Cooldown {
    fn start(&mut self, now: std::time::Instant) {
        self.0 = Some(now + RATE_LIMIT_PAUSE);
    }

    fn active(&self, now: std::time::Instant) -> bool {
        self.0.is_some_and(|until| now < until)
    }
}

/// What the last lookup of one bookmark learned, so the next one asks less.
#[derive(Clone, Default)]
struct PlayerEntry {
    access: Option<String>,
    viewer: Option<u64>,
    shown: Option<Shown>,
    /// How many lookups have found nothing, to move on to other accounts.
    misses: usize,
}

/// A player list kept for the interface, and the name setting it was built under.
struct StoredList {
    list: PlayerList,
    anonymize: bool,
    at: std::time::Instant,
}

/// How often a shown player list is looked up again while the workspace is open.
const PLAYERS_REFRESH: std::time::Duration = std::time::Duration::from_secs(120);

/// The player lists worth showing now: for bookmarks that still exist, and built
/// under the name setting that is in force, so a stale identity is never sent.
fn visible_lists(
    stored: &std::collections::HashMap<String, StoredList>,
    urls: &[String],
    anonymize: bool,
) -> std::collections::HashMap<String, PlayerList> {
    stored
        .iter()
        .filter(|(url, kept)| kept.anonymize == anonymize && urls.contains(url))
        .map(|(url, kept)| (url.clone(), kept.list.clone()))
        .collect()
}

fn players_due(stored: Option<&StoredList>, anonymize: bool) -> bool {
    stored.is_none_or(|kept| kept.anonymize != anonymize || kept.at.elapsed() >= PLAYERS_REFRESH)
}

/// A list that was shown, and the logins and name setting it was built with.
#[derive(Clone)]
struct Shown {
    at: std::time::Instant,
    logins: Vec<(u64, u64)>,
    anonymize: bool,
    list: PlayerList,
}

impl Shown {
    fn fresh_for(&self) -> std::time::Duration {
        if self.list.available {
            PLAYERS_TTL
        } else {
            UNLISTED_TTL
        }
    }
}

impl CheckCache {
    /// Look again now, for instance after the name setting changed.
    pub fn wake_players(&self) {
        self.players_wake.notify_one();
    }

    fn rate_limited(&self) {
        if let Ok(mut cooldown) = self.cooldown.lock() {
            cooldown.start(std::time::Instant::now());
        }
    }

    fn paused(&self) -> bool {
        self.cooldown
            .lock()
            .is_ok_and(|cooldown| cooldown.active(std::time::Instant::now()))
    }

    fn player_entry(&self, key: &(u64, String)) -> PlayerEntry {
        self.players
            .lock()
            .ok()
            .and_then(|players| players.get(key).cloned())
            .unwrap_or_default()
    }

    /// The interface sends these as separate asynchronous calls that can land
    /// out of order, so only the one sent last may decide.
    fn set_players_active(&self, active: bool, sequence: u64) {
        let mut latest = self
            .players_sequence
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if sequence <= *latest {
            return;
        }
        *latest = sequence;
        self.players_active
            .store(active, std::sync::atomic::Ordering::Release);
        drop(latest);
        self.wake_players();
    }

    /// Bumped whenever the caches are cleared.
    fn generation(&self) -> u64 {
        self.generation.load(std::sync::atomic::Ordering::Acquire)
    }

    fn remember_players(&self, generation: u64, key: (u64, String), entry: PlayerEntry) {
        if let Ok(mut players) = self.players.lock() {
            // a lookup that began before a clear must not bring an old entry back
            if self.generation() == generation {
                players.insert(key, entry);
            }
        }
    }
}

type FriendLists = std::collections::HashMap<(u64, u64), (std::time::Instant, Vec<FriendUser>)>;

impl CheckCache {
    pub fn clear(&self) -> usize {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let count = entries.len();
        entries.clear();
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        if let Ok(mut friends) = self.friends.lock() {
            friends.clear();
        }
        if let Ok(mut players) = self.players.lock() {
            players.clear();
        }
        // what was already published goes too, and the worker looks again
        if let Ok(mut lists) = self.player_lists.lock() {
            lists.clear();
        }
        self.wake_players();
        self.owned.clear();
        self.requested
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clear();
        self.notify.notify_one();
        count
    }
}

struct CachedCheck {
    identity: CheckIdentity,
    result: Option<ServerCheck>,
    checked_at: Option<std::time::Instant>,
    checking: bool,
    failed: bool,
}

#[derive(Clone, PartialEq)]
struct CheckIdentity {
    server: ram_core::models::PrivateServer,
    accounts: Vec<(u64, u64, bool)>,
}

fn identities(state: &AppState) -> Vec<CheckIdentity> {
    let Ok(runtime) = state.runtime.lock() else {
        return Vec::new();
    };
    if !runtime.unlocked {
        return Vec::new();
    }
    let accounts: Vec<_> = runtime
        .accounts
        .accounts
        .iter()
        .map(|account| {
            (
                account.user_id,
                *runtime
                    .credential_revisions
                    .get(&account.user_id)
                    .unwrap_or(&0),
                account.cookie_expired,
            )
        })
        .collect();
    runtime
        .config
        .private_servers
        .iter()
        .map(|server| CheckIdentity {
            server: server.clone(),
            accounts: accounts.clone(),
        })
        .collect()
}

#[derive(Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CheckSnapshot {
    failed: bool,
    checks: std::collections::HashMap<usize, ServerCheck>,
    checking: bool,
}

fn cache_snapshot(service: &CheckCache, current: &[CheckIdentity]) -> CheckSnapshot {
    let mut cache = service
        .entries
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    cache.retain(|index, entry| current.get(*index) == Some(&entry.identity));
    let queued = service
        .requested
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .iter()
        .any(|index| *index < current.len());
    CheckSnapshot {
        failed: cache.values().any(|entry| entry.failed),
        checks: cache
            .iter()
            .filter_map(|(index, entry)| entry.result.clone().map(|result| (*index, result)))
            .collect(),
        checking: queued
            || cache.values().any(|entry| entry.checking)
            || current
                .iter()
                .enumerate()
                .any(|(index, _)| !cache.contains_key(&index)),
    }
}

fn snapshot(state: &AppState) -> CheckSnapshot {
    cache_snapshot(&state.private_server_checks, &identities(state))
}

/// The address a bookmark is opened at, which also identifies it to the interface.
pub fn bookmark_url(place_id: u64, link_code: &str) -> String {
    format!("https://www.roblox.com/games/{place_id}/game?privateServerLinkCode={link_code}")
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayersSnapshot {
    lists: std::collections::HashMap<String, PlayerList>,
}

/// Bookmark addresses in order, and the current name setting. Empty while locked.
fn bookmarks(state: &AppState) -> (Vec<String>, bool) {
    let Ok(runtime) = state.runtime.lock() else {
        return (Vec::new(), false);
    };
    if !runtime.unlocked {
        return (Vec::new(), runtime.config.anonymize_names);
    }
    let urls = runtime
        .config
        .private_servers
        .iter()
        .map(|server| bookmark_url(server.place_id, &server.link_code))
        .collect();
    (urls, runtime.config.anonymize_names)
}

fn players_snapshot(state: &AppState) -> PlayersSnapshot {
    let (urls, anonymize) = bookmarks(state);
    let stored = state
        .private_server_checks
        .player_lists
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    PlayersSnapshot {
        lists: visible_lists(&stored, &urls, anonymize),
    }
}

#[tauri::command(async)]
pub fn cached_private_server_players(state: tauri::State<'_, AppState>) -> PlayersSnapshot {
    players_snapshot(state.inner())
}

/// The workspace tells RM when it is on screen, so hidden pages stay quiet.
#[tauri::command(async)]
pub fn set_private_server_players_active(
    state: tauri::State<'_, AppState>,
    active: bool,
    sequence: u64,
) {
    state
        .private_server_checks
        .set_players_active(active, sequence);
}

fn publish_players(
    app: &tauri::AppHandle,
    state: &AppState,
    previous: &mut Option<PlayersSnapshot>,
) {
    use tauri::Emitter;
    let next = players_snapshot(state);
    if previous.as_ref() != Some(&next) {
        let _ = app.emit("private-server-players-updated", &next);
        *previous = Some(next);
    }
}

/// Looks up who is playing in each saved server while the workspace is open and
/// publishes the lists. Owned by `BackgroundTasks`, so it stops with the app.
pub async fn run_players(app: tauri::AppHandle) {
    use tauri::Manager;
    let state = app.state::<AppState>().inner().clone();
    let service = state.private_server_checks.clone();
    let mut previous = None;
    loop {
        if service
            .players_active
            .load(std::sync::atomic::Ordering::Acquire)
        {
            let (urls, anonymize) = bookmarks(&state);
            for (index, url) in urls.iter().enumerate() {
                if !service
                    .players_active
                    .load(std::sync::atomic::Ordering::Acquire)
                {
                    break;
                }
                let due = {
                    let stored = service
                        .player_lists
                        .lock()
                        .unwrap_or_else(|error| error.into_inner());
                    players_due(stored.get(url), anonymize)
                };
                if !due {
                    continue;
                }
                let generation = service.generation();
                let loaded = load_players(&state, index).await;
                // the bookmarks or the name setting may have changed while Roblox answered
                let (now, current) = bookmarks(&state);
                if now.get(index) != Some(url) {
                    continue;
                }
                let (list, built_anonymized) =
                    loaded.unwrap_or_else(|message| (PlayerList::unavailable(message), current));
                // built for another name setting, or before a cache clear: not
                // published, and not counted as refreshed, so it is looked up again
                if built_anonymized != current || service.generation() != generation {
                    continue;
                }
                if let Ok(mut stored) = service.player_lists.lock() {
                    stored.insert(
                        url.clone(),
                        StoredList {
                            list,
                            anonymize: built_anonymized,
                            at: std::time::Instant::now(),
                        },
                    );
                }
                publish_players(&app, &state, &mut previous);
            }
        }
        // also drops lists for removed bookmarks and an outdated name setting
        publish_players(&app, &state, &mut previous);
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_secs(5)) => {},
            _ = service.players_wake.notified() => {},
        }
    }
}

#[tauri::command(async)]
pub fn cached_private_server_checks(state: tauri::State<'_, AppState>) -> CheckSnapshot {
    snapshot(state.inner())
}

#[tauri::command(async)]
pub fn check_private_server(
    state: tauri::State<'_, AppState>,
    index: usize,
) -> Result<ServerCheck, String> {
    if identities(state.inner()).get(index).is_none() {
        return Err("Private server not found or accounts locked".into());
    }
    state
        .private_server_checks
        .requested
        .lock()
        .map_err(|_| "Server checks unavailable")?
        .insert(index);
    state.private_server_checks.notify.notify_one();
    Ok(snapshot(state.inner())
        .checks
        .remove(&index)
        .unwrap_or_else(|| ServerCheck {
            check: api::PrivateServerCheck::default(),
            ownership: "unknown",
            message: "Checking...".into(),
        }))
}

fn publish(app: &tauri::AppHandle, state: &AppState, previous: &mut Option<CheckSnapshot>) {
    use tauri::Emitter;
    let next = snapshot(state);
    if previous.as_ref() != Some(&next) {
        let _ = app.emit("private-server-checks-updated", &next);
        *previous = Some(next);
    }
}

pub async fn run_background(app: tauri::AppHandle) {
    use tauri::Manager;
    let state = app.state::<AppState>().inner().clone();
    let mut previous = None;
    loop {
        let current = identities(&state);
        for (index, identity) in current.iter().enumerate() {
            if identities(&state).get(index) != Some(identity) {
                break;
            }
            let requested = state
                .private_server_checks
                .requested
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .remove(&index);
            let paused = state.private_server_checks.paused();
            let due = {
                let mut cache = state
                    .private_server_checks
                    .entries
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                cache.retain(|key, entry| current.get(*key) == Some(&entry.identity));
                let entry = cache.entry(index).or_insert_with(|| CachedCheck {
                    identity: identity.clone(),
                    result: None,
                    checked_at: None,
                    checking: false,
                    failed: false,
                });
                let due = !paused
                    && (requested
                        || entry
                            .checked_at
                            .is_none_or(|time| time.elapsed() >= CHECK_INTERVAL));
                // a request made during a pause is kept for afterwards
                if paused && requested {
                    if let Ok(mut waiting) = state.private_server_checks.requested.lock() {
                        waiting.insert(index);
                    }
                }
                entry.checking = due;
                due
            };
            if !due {
                continue;
            }
            publish(&app, &state, &mut previous);
            // The wait for the gate counts against the same two minutes as the
            // check, so a slow player lookup cannot leave Refresh status waiting.
            let outcome = tokio::time::timeout(std::time::Duration::from_secs(120), async {
                let _turn = state.private_server_checks.gate.lock().await;
                // a player lookup holding the gate may have started a pause meanwhile
                if state.private_server_checks.paused() {
                    return None;
                }
                if requested {
                    // a manual refresh asks Roblox again, in case a link was
                    // regenerated. Cleared here, once nothing else is fetching
                    // details, so an earlier check cannot put the old ones back.
                    state.private_server_checks.owned.clear();
                }
                Some(check_private_server_inner(state.clone(), index).await)
            })
            .await;
            if matches!(outcome, Ok(None)) {
                if let Some(entry) = state
                    .private_server_checks
                    .entries
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .get_mut(&index)
                {
                    entry.checking = false;
                }
                if requested {
                    if let Ok(mut waiting) = state.private_server_checks.requested.lock() {
                        waiting.insert(index);
                    }
                }
                publish(&app, &state, &mut previous);
                continue;
            }
            let result = outcome.map(|done| done.unwrap_or(Err("paused".to_string())));
            if identities(&state).get(index) != Some(identity) {
                continue;
            }
            {
                let mut cache = state
                    .private_server_checks
                    .entries
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                if let Some(entry) = cache.get_mut(&index) {
                    entry.checking = false;
                    entry.checked_at = Some(std::time::Instant::now());
                    match result {
                        Ok(Ok(result)) => {
                            entry.result = Some(result);
                            entry.failed = false;
                        }
                        _ => {
                            entry.failed = true;
                            if entry.result.is_none() {
                                entry.result = Some(ServerCheck {
                                    check: api::PrivateServerCheck::default(),
                                    ownership: "unknown",
                                    message: "Check failed. Refresh to retry.".into(),
                                });
                            }
                        }
                    }
                }
            }
            publish(&app, &state, &mut previous);
        }
        // Prune removed bookmarks and locked stores even when there is no work.
        publish(&app, &state, &mut previous);
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_secs(5)) => {},
            _ = state.private_server_checks.notify.notified() => {},
        }
    }
}

async fn check_private_server_inner(state: AppState, index: usize) -> Result<ServerCheck, String> {
    let snapshot = state.clone();
    let (server, accounts) = tauri::async_runtime::spawn_blocking(move || {
        let runtime = snapshot
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        if !runtime.unlocked {
            return Err("Unlock accounts before checking server access");
        }
        let server = runtime
            .config
            .private_servers
            .get(index)
            .cloned()
            .ok_or("Private server not found")?;
        let accounts: Vec<_> = runtime
            .accounts
            .accounts
            .iter()
            .filter(|account| !account.cookie_expired)
            .map(|account| {
                (
                    account.user_id,
                    *runtime
                        .credential_revisions
                        .get(&account.user_id)
                        .unwrap_or(&0),
                )
            })
            .collect();
        Ok((server, accounts))
    })
    .await
    .map_err(|_| "Private server check task failed")??;
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable")?;
    tracing::debug!(
        event = "private_server_check",
        phase = "start",
        accounts = accounts.len()
    );
    let mut check = api::PrivateServerCheck::default();
    let mut failed = accounts.is_empty();
    let mut complete = !accounts.is_empty();
    let mut checked = 0;
    let mut failure_message = "No working account is available. Refresh accounts and retry";
    let mut resolved_access = None;
    let mut owner_problem = None;
    let mut owner_lookups = 0;
    for (position, (user_id, revision)) in accounts.iter().enumerate() {
        if position > 0 {
            tokio::time::sleep(ACCOUNT_PAUSE).await;
        }
        let credential_state = state.clone();
        let user_id = *user_id;
        let revision = *revision;
        let credential = tauri::async_runtime::spawn_blocking(move || {
            let runtime = credential_state
                .runtime
                .lock()
                .map_err(|_| "Account state unavailable")?;
            if *runtime.credential_revisions.get(&user_id).unwrap_or(&0) != revision {
                return Err("Account changed during server check".into());
            }
            account_cookie(&runtime, user_id)
        })
        .await
        .map_err(|_| "Private server credential task failed")?;
        let cookie = match credential {
            Ok(cookie) => cookie,
            Err(_) => {
                complete = false;
                failed = true;
                failure_message =
                    "An account credential is unavailable. Unlock or refresh accounts and retry";
                continue;
            }
        };
        let owned = api::check_owned_private_server(
            &client,
            &cookie,
            user_id,
            server.place_id,
            server.universe_id,
            &server.link_code,
            &state.private_server_checks.owned,
        )
        .await;
        let owned_match = match owned {
            Ok(result) => {
                checked += 1;
                result
            }
            Err(error) => {
                complete = false;
                failed = true;
                failure_message = lookup_failure(&error);
                if matches!(error, ram_core::CoreError::RateLimited) {
                    state.private_server_checks.rate_limited();
                    break;
                }
                None
            }
        };
        let result: Result<_, ram_core::CoreError> = async {
            if let Some(result) = owned_match {
                return Ok(Some(result));
            }
            if owner_lookups >= OWNER_LOOKUPS {
                return Ok(None);
            }
            if resolved_access.is_none() {
                resolved_access = Some(
                    api::resolve_private_server_access(
                        &client,
                        &cookie,
                        server.place_id,
                        &server.link_code,
                    )
                    .await?,
                );
            }
            owner_lookups += 1;
            Ok(Some(
                api::fetch_private_server_owner(
                    &client,
                    &cookie,
                    server.place_id,
                    resolved_access.as_deref().unwrap_or_default(),
                )
                .await,
            ))
        }
        .await;
        drop(cookie);
        let runtime = state
            .runtime
            .lock()
            .map_err(|_| "Account state unavailable")?;
        if !runtime.unlocked
            || runtime.config.private_servers.get(index) != Some(&server)
            || runtime
                .accounts
                .find_by_id(user_id)
                .is_none_or(|account| account.cookie_expired)
            || *runtime.credential_revisions.get(&user_id).unwrap_or(&0) != revision
        {
            return Err(
                "Accounts or bookmarks changed. Refresh the list before checking again".into(),
            );
        }
        drop(runtime);
        match result {
            // only ownership was left to check for this account
            Ok(None) => {}
            Ok(Some(result)) => {
                tracing::debug!(event = "private_server_check", phase = "profile", owner_lookup = ?result.owner_lookup, owner_found = result.owner_id.is_some(), link_status = result.status);
                if matches!(
                    result.owner_lookup,
                    api::PrivateServerOwnerLookup::RateLimited
                        | api::PrivateServerOwnerLookup::Unavailable
                        | api::PrivateServerOwnerLookup::Incomplete
                ) && owner_problem != Some(api::PrivateServerOwnerLookup::RateLimited)
                {
                    owner_problem = Some(result.owner_lookup);
                }
                let limited = result.owner_lookup == api::PrivateServerOwnerLookup::RateLimited;
                merge_check(&mut check, result);
                if limited {
                    state.private_server_checks.rate_limited();
                }
                if limited || check.owner_id.is_some() {
                    break;
                }
            }
            Err(error) => {
                if matches!(
                    error,
                    ram_core::CoreError::RobloxApi {
                        status: 400 | 404,
                        ..
                    }
                ) && check.status != "valid"
                {
                    check.status = "invalid";
                }
                failed = true;
                failure_message = lookup_failure(&error);
                if matches!(error, ram_core::CoreError::RateLimited) {
                    state.private_server_checks.rate_limited();
                    break;
                }
            }
        }
    }
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "Account state unavailable")?;
    let current_accounts: Vec<_> = runtime
        .accounts
        .accounts
        .iter()
        .filter(|account| !account.cookie_expired)
        .map(|account| {
            (
                account.user_id,
                *runtime
                    .credential_revisions
                    .get(&account.user_id)
                    .unwrap_or(&0),
            )
        })
        .collect();
    if !runtime.unlocked
        || current_accounts != accounts
        || runtime.config.private_servers.get(index) != Some(&server)
    {
        return Err("Accounts or bookmarks changed. Refresh the list before checking again".into());
    }
    let managed_owner = check
        .owner_id
        .is_some_and(|owner| runtime.accounts.find_by_id(owner).is_some());
    let all_saved_accounts_checked = complete && checked == runtime.accounts.accounts.len();
    let ownership = ownership_status(
        &check,
        managed_owner,
        complete,
        checked,
        runtime.accounts.accounts.len(),
    );
    if !all_saved_accounts_checked && !failed {
        failure_message = "Some saved accounts have expired or unavailable logins. Refresh them to finish checking ownership";
    }
    tracing::debug!(
        event = "private_server_check",
        phase = "complete",
        ownership,
        checked_accounts = checked,
        owned_checks_complete = complete,
        all_saved_accounts_checked
    );
    if check.owner_id.is_none() {
        if let Some(problem) = owner_problem {
            check.owner_lookup = problem;
        }
    }
    let profile_message = match check.owner_lookup {
        api::PrivateServerOwnerLookup::RateLimited => "Owner profile lookup was rate-limited. Wait and refresh status",
        api::PrivateServerOwnerLookup::Unavailable => "Owner profile lookup failed. Refresh status to retry",
        api::PrivateServerOwnerLookup::Incomplete => "Owner profile lookup was incomplete. Refresh status to retry",
        api::PrivateServerOwnerLookup::NotListed => "This shared server's owner is not listed in the checked accounts' accessible-server metadata",
        _ => "Owner profile unavailable",
    };
    let message = match check.status {
        "valid" if check.owner_id.is_none() && ownership == "not-owned" => format!("Link resolved. Not owned by any of the {checked} checked accounts. {profile_message}"),
        "valid" if check.owner_id.is_none() => format!("Link resolved. {failure_message}. {profile_message}"),
        "valid" => "Link resolved. Access still depends on the account joining".into(),
        "invalid" => "Roblox rejected this private-server link or it is inactive. Ask the owner for a fresh link".into(),
        _ if failed => failure_message.into(),
        _ => "Roblox did not return enough information to verify this server".into(),
    };
    Ok(ServerCheck {
        check,
        ownership,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn synthetic_identity() -> CheckIdentity {
        CheckIdentity {
            server: ram_core::models::PrivateServer {
                name: "Synthetic".into(),
                place_id: 1,
                universe_id: None,
                link_code: "synthetic-link".into(),
                access_code: String::new(),
                place_name: String::new(),
            },
            accounts: vec![(10, 1, false)],
        }
    }

    fn stored(anonymize: bool, age_secs: u64) -> StoredList {
        StoredList {
            list: PlayerList::unavailable("synthetic"),
            anonymize,
            at: std::time::Instant::now() - std::time::Duration::from_secs(age_secs),
        }
    }

    #[test]
    fn player_lists_from_an_old_name_setting_or_a_removed_bookmark_are_never_shown() {
        let mut lists = std::collections::HashMap::new();
        lists.insert("kept".to_string(), stored(false, 0));
        lists.insert("old-privacy".to_string(), stored(true, 0));
        lists.insert("removed".to_string(), stored(false, 0));
        let urls = vec!["kept".to_string(), "old-privacy".to_string()];
        let shown = visible_lists(&lists, &urls, false);
        assert_eq!(shown.keys().collect::<Vec<_>>(), ["kept"]);
        // switching anonymising on drops everything built without it
        assert!(visible_lists(&lists, &urls, true)
            .keys()
            .all(|url| url == "old-privacy"));
    }

    #[test]
    fn a_player_list_is_looked_up_when_missing_stale_or_built_under_another_setting() {
        assert!(players_due(None, false));
        assert!(!players_due(Some(&stored(false, 5)), false));
        assert!(players_due(Some(&stored(false, 5)), true));
        assert!(players_due(
            Some(&stored(false, PLAYERS_REFRESH.as_secs() + 1)),
            false
        ));
    }

    #[test]
    fn clearing_the_cache_drops_published_lists_and_refuses_lookups_begun_before_it() {
        let cache = CheckCache::default();
        let key = (1, "synthetic-link".to_string());
        let before = cache.generation();
        cache
            .player_lists
            .lock()
            .unwrap()
            .insert("kept".into(), stored(false, 0));
        cache.remember_players(before, key.clone(), PlayerEntry::default());
        assert!(cache.players.lock().unwrap().contains_key(&key));
        cache.clear();
        assert!(cache.player_lists.lock().unwrap().is_empty());
        assert!(cache.players.lock().unwrap().is_empty());
        // a lookup that started before the clear finishes afterwards
        cache.remember_players(before, key.clone(), PlayerEntry::default());
        assert!(cache.players.lock().unwrap().is_empty());
        cache.remember_players(cache.generation(), key.clone(), PlayerEntry::default());
        assert!(cache.players.lock().unwrap().contains_key(&key));
    }

    #[test]
    fn a_late_visibility_call_cannot_undo_a_later_one() {
        use std::sync::atomic::Ordering::Acquire;
        let cache = CheckCache::default();
        cache.set_players_active(true, 10);
        // the page was left, and the call that says so lands before an older one
        cache.set_players_active(false, 12);
        cache.set_players_active(true, 11);
        assert!(!cache.players_active.load(Acquire));
        cache.set_players_active(true, 13);
        assert!(cache.players_active.load(Acquire));
    }

    #[test]
    fn a_newer_presence_replaces_stale_membership() {
        let job = "job-x".to_string();
        let mut present: HashSet<u64> = [1, 2].into();
        apply_presences(
            &mut present,
            [
                (1, Some("job-y".to_string())), // moved on
                (2, Some(job.clone())),         // still here
                (3, Some(job.clone())),         // newly here
                (4, None),                      // offline, never listed
            ],
            &job,
        );
        let mut found: Vec<_> = present.into_iter().collect();
        found.sort_unstable();
        assert_eq!(found, [2, 3]);
    }

    #[test]
    fn player_lookups_prefer_whoever_can_see_the_server_then_take_turns() {
        let users = [1, 2, 3, 4, 5];
        assert_eq!(super::viewer_order(&users, Some(4), Some(5), 0), [4, 5, 1]);
        assert_eq!(super::viewer_order(&users, Some(4), Some(5), 1), [4, 5, 2]);
        assert_eq!(super::viewer_order(&users, None, Some(9), 0), [1, 2, 3]);
        assert_eq!(super::viewer_order(&users, None, None, 1), [4, 5, 1]);
        assert_eq!(super::viewer_order(&[7], Some(7), Some(7), 3), [7]);
        assert!(super::viewer_order(&[], None, None, 2).is_empty());
    }

    #[test]
    fn a_rate_limit_quiets_server_lookups_for_a_while() {
        let now = std::time::Instant::now();
        let mut cooldown = super::Cooldown::default();
        assert!(!cooldown.active(now));
        cooldown.start(now);
        assert!(cooldown.active(now + super::RATE_LIMIT_PAUSE / 2));
        assert!(!cooldown.active(now + super::RATE_LIMIT_PAUSE));
    }

    #[test]
    fn cached_badges_survive_refresh_and_invalidate_on_identity_changes() {
        let service = CheckCache::default();
        let identity = synthetic_identity();
        service.entries.lock().unwrap().insert(
            0,
            CachedCheck {
                identity: identity.clone(),
                checked_at: Some(std::time::Instant::now()),
                checking: false,
                failed: false,
                result: Some(ServerCheck {
                    check: api::PrivateServerCheck {
                        status: "valid",
                        ..Default::default()
                    },
                    ownership: "not-owned",
                    message: "Synthetic".into(),
                }),
            },
        );
        let cached = cache_snapshot(&service, std::slice::from_ref(&identity));
        assert!(!cached.checking);
        assert_eq!(cached.checks[&0].check.status, "valid");
        assert_eq!(cached.checks[&0].ownership, "not-owned");
        service.requested.lock().unwrap().insert(0);
        let refreshing = cache_snapshot(&service, std::slice::from_ref(&identity));
        assert!(refreshing.checking);
        assert_eq!(refreshing.checks.len(), 1);
        let mut changed = identity.clone();
        changed.accounts[0].1 += 1;
        assert!(cache_snapshot(&service, &[changed]).checks.is_empty());
        service.entries.lock().unwrap().insert(
            0,
            CachedCheck {
                identity: identity.clone(),
                result: None,
                checked_at: None,
                checking: false,
                failed: false,
            },
        );
        let mut edited = identity;
        edited.server.link_code = "another-synthetic-link".into();
        assert!(cache_snapshot(&service, &[edited]).checks.is_empty());
        assert!(!cache_snapshot(&service, &[]).checking);
        assert!(service.entries.lock().unwrap().is_empty());
    }

    #[test]
    fn clearing_checks_drops_results_and_queued_refreshes() {
        let service = CheckCache::default();
        service.entries.lock().unwrap().insert(
            0,
            CachedCheck {
                identity: synthetic_identity(),
                result: None,
                checked_at: None,
                checking: true,
                failed: false,
            },
        );
        service.requested.lock().unwrap().insert(0);
        assert_eq!(service.clear(), 1);
        assert!(service.entries.lock().unwrap().is_empty());
        assert!(service.requested.lock().unwrap().is_empty());
    }

    #[test]
    fn later_owner_metadata_is_retained_even_for_an_inactive_owned_server() {
        let mut current = api::PrivateServerCheck {
            status: "valid",
            ..Default::default()
        };
        merge_check(
            &mut current,
            api::PrivateServerCheck {
                status: "invalid",
                owner_id: Some(10),
                owner_username: Some("SyntheticOwner".into()),
                owner_lookup: api::PrivateServerOwnerLookup::Found,
            },
        );
        assert_eq!(current.owner_id, Some(10));
        assert_eq!(current.owner_username.as_deref(), Some("SyntheticOwner"));
        assert_eq!(current.status, "invalid");
    }
    #[test]
    fn non_ownership_needs_a_resolved_link_and_complete_account_checks() {
        let valid = api::PrivateServerCheck {
            status: "valid",
            ..Default::default()
        };
        assert_eq!(ownership_status(&valid, false, true, 2, 2), "not-owned");
        assert_eq!(ownership_status(&valid, false, true, 2, 3), "unknown");
        assert_eq!(ownership_status(&valid, false, false, 2, 2), "unknown");
        assert_eq!(ownership_status(&valid, false, true, 0, 0), "unknown");
        assert_eq!(
            ownership_status(&api::PrivateServerCheck::default(), false, true, 2, 2),
            "unknown"
        );
        let known = api::PrivateServerCheck {
            owner_id: Some(1),
            ..valid
        };
        assert_eq!(ownership_status(&known, true, false, 0, 3), "owned");
        assert_eq!(ownership_status(&known, false, false, 0, 3), "not-owned");
    }
    #[test]
    fn failed_lookups_do_not_claim_roblox_omitted_owner_data() {
        assert!(lookup_failure(&ram_core::CoreError::RateLimited).contains("rate-limited"));
        assert!(lookup_failure(&ram_core::CoreError::CookieRejected).contains("authenticate"));
        let error = ram_core::CoreError::RobloxApi {
            status: 500,
            message: "synthetic-secret-response".into(),
        };
        assert!(!lookup_failure(&error).contains("synthetic-secret"));
    }
}
