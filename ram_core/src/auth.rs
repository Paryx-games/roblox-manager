//! Roblox authentication — CSRF token management & auth ticket generation.
//!
//! The [`RobloxClient`] wraps a `reqwest::Client` and transparently handles
//! CSRF token rotation: if a request returns `403` with a new token in the
//! `x-csrf-token` header, the client updates its state and retries.
//! Exponential backoff is applied for `429 Too Many Requests`.
//!
//! Roblox binds a CSRF token to the session that requested it, so tokens are
//! cached **per cookie**, not globally. One shared slot meant every account
//! switch sent the previous account's token and ate a guaranteed 403, and
//! concurrent tasks overwrote each other's token continuously.

use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE, COOKIE, REFERER, SET_COOKIE};
use reqwest::{Client, Method, Response, StatusCode};
use serde::de::DeserializeOwned;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tracing::{debug, warn};

use crate::error::CoreError;

const USER_AGENT: &str = "RM-Rust/0.1";
const MAX_RETRIES: u32 = 6;
const BASE_BACKOFF_MS: u64 = 1_000;
/// Ceiling on one 429 backoff. Without it the doubling reaches half a minute by
/// attempt 5 and over a minute by attempt 6, which stalls a bulk upload far
/// longer than Roblox's limiter actually holds.
const MAX_BACKOFF_MS: u64 = 20_000;
/// Longest `Retry-After` this client will sit out. Roblox occasionally answers
/// with a value in the hundreds of seconds; obeying that verbatim looks like a
/// hang, so past this the request gives up and the caller retries later.
const MAX_RETRY_AFTER_SECS: u64 = 60;

/// Timeout for an ordinary request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Timeout for a request that carries a pre-encoded body, which in this app
/// means an asset upload.
///
/// `reqwest`'s timeout spans the whole round trip, body transfer included, so
/// the 30s that is generous for a JSON GET is a hard ceiling on upload size
/// times uplink speed. A few concurrent multi-megabyte audio files on a normal
/// home connection cross it, and the resulting timeout is indistinguishable
/// from a rejection.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(300);
/// How many times a single request will re-send after a CSRF token rotation.
/// Tracked separately from the rate-limit attempt count: a prior 429 must not
/// consume the retry that a freshly-rotated token has earned.
const MAX_CSRF_RETRIES: u32 = 2;

/// Cache key for a cookie's CSRF token. Hashed so the secret itself isn't
/// duplicated into a long-lived map key.
fn cookie_key(cookie: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    cookie.hash(&mut hasher);
    hasher.finish()
}

fn browser_tracker(header: &str) -> Option<&str> {
    let (name, value) = header.split(';').next()?.split_once('=')?;
    if name.trim() != "RBXEventTrackerV2" {
        return None;
    }
    value.split('&').find_map(|part| {
        let (key, id) = part.split_once('=')?;
        (key.eq_ignore_ascii_case("browserid")
            && !id.is_empty()
            && id.len() <= 20
            && id.bytes().all(|byte| byte.is_ascii_digit())
            && id.parse::<u64>().is_ok_and(|id| id > 0))
        .then_some(id)
    })
}

/// Exponential backoff for a 429, capped, with jitter.
///
/// The jitter is not decoration. Concurrent uploads share one limiter, so
/// without it every task that gets rate limited in the same instant also wakes
/// in the same instant and collides again, burning the whole retry budget on a
/// thundering herd of its own making.
fn backoff_for_attempt(attempt: u32) -> Duration {
    let base = BASE_BACKOFF_MS
        .saturating_mul(2u64.saturating_pow(attempt))
        .min(MAX_BACKOFF_MS);
    let spread = base / 4;
    let jitter = if spread == 0 {
        0
    } else {
        rand::random_range(0..=spread)
    };
    Duration::from_millis(base.saturating_sub(spread / 2).saturating_add(jitter))
}

/// Roblox's own `Retry-After`, when it sends one. Seconds only: the HTTP-date
/// form is legal but Roblox does not use it, and guessing at clock skew to
/// parse it would be worse than falling back to the local backoff.
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let secs: u64 = headers
        .get("retry-after")?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Duration::from_secs(secs.min(MAX_RETRY_AFTER_SECS)))
}

/// Body variants the shared retry loop understands.
///
/// `Copy`, holding only borrows, because the loop re-reads it on every attempt.
/// This is the whole reason asset uploads hand-roll their multipart body into a
/// `Vec<u8>` (see [`crate::multipart`]): `reqwest::multipart::Form` is `!Clone`
/// and is consumed by `send()`, so it could not survive a CSRF rotation or a
/// 429 backoff.
#[derive(Clone, Copy)]
enum ReqBody<'a> {
    None,
    Json(&'a serde_json::Value),
    /// Pre-encoded bytes plus the exact `Content-Type` to send with them.
    Raw {
        content_type: &'a str,
        bytes: &'a [u8],
    },
}

/// The replacement `.ROBLOSECURITY` value in one `Set-Cookie` header, if it is
/// one that can safely be stored and sent back.
fn session_cookie(header: &str) -> Option<&str> {
    let (name, value) = header.split(';').next()?.split_once('=')?;
    (name.trim() == ".ROBLOSECURITY"
        && !value.is_empty()
        && value.len() <= 8192
        && value.bytes().all(|byte| byte.is_ascii_graphic()))
    .then_some(value)
}

/// How long a whole sign-out may take. Roblox can ask for a long wait between
/// retries, and the caller holds the account for the duration, so an answer
/// that does not arrive in time is reported as unknown instead.
const SIGN_OUT_BUDGET: Duration = Duration::from_secs(45);

struct SessionUrls {
    sign_out_others: String,
    logout: String,
    authenticated: String,
    budget: Duration,
}

impl SessionUrls {
    fn roblox() -> Self {
        Self {
            sign_out_others: "https://auth.roblox.com/v2/logoutfromallsessionsandreauthenticate"
                .into(),
            logout: "https://auth.roblox.com/v2/logout".into(),
            authenticated: "https://users.roblox.com/v1/users/authenticated".into(),
            budget: SIGN_OUT_BUDGET,
        }
    }

    #[cfg(test)]
    fn under(base: &str) -> Self {
        Self {
            sign_out_others: format!("{base}/v2/logoutfromallsessionsandreauthenticate"),
            logout: format!("{base}/v2/logout"),
            authenticated: format!("{base}/v1/users/authenticated"),
            budget: Duration::from_secs(20),
        }
    }
}

/// What is left of the caller's login after signing out sessions.
#[derive(PartialEq, Eq)]
pub enum SignOut {
    /// Still signed in. A `replacement` must be saved in place of the old cookie.
    SignedIn { replacement: Option<String> },
    /// Roblox may or may not have ended the sessions, or the caller's own login
    /// could not be checked afterwards. The login is kept for recovery and not
    /// reported as working. A `replacement` is the newest login RM holds and
    /// must be saved in place of the old cookie.
    Unverified { replacement: Option<String> },
    /// The caller's login no longer works.
    SignedOut,
    /// Everywhere was asked for, but the caller's own session could not be ended.
    CurrentKept { replacement: Option<String> },
}

// the cookie must never reach debug output
impl std::fmt::Debug for SignOut {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (name, replaced) = match self {
            Self::SignedIn { replacement } => ("SignedIn", replacement.is_some()),
            Self::Unverified { replacement } => ("Unverified", replacement.is_some()),
            Self::SignedOut => ("SignedOut", false),
            Self::CurrentKept { replacement } => ("CurrentKept", replacement.is_some()),
        };
        write!(formatter, "{name} {{ replaced: {replaced} }}")
    }
}

/// A transport failure after the request left RM: Roblox may have acted on it.
/// A request that never connected cannot have been.
fn answer_may_be_lost(error: &CoreError) -> bool {
    matches!(error, CoreError::Http(error) if !error.is_connect())
}

fn session_refusal(status: StatusCode) -> CoreError {
    if status == StatusCode::UNAUTHORIZED {
        CoreError::CookieRejected
    } else {
        CoreError::RobloxApi {
            status: status.as_u16(),
            message: "Roblox did not sign out the sessions".into(),
        }
    }
}

/// Starts the reason of a rejection that Roblox answered with a challenge.
pub const CHALLENGE_MARKER: &str = "[challenge] ";

/// A stateful HTTP client that manages `.ROBLOSECURITY` cookies and CSRF tokens.
#[derive(Clone)]
pub struct RobloxClient {
    inner: Client,
    /// Current CSRF token per cookie (shared across clones via Arc<RwLock>).
    csrf_tokens: Arc<RwLock<HashMap<u64, String>>>,
}

impl RobloxClient {
    /// Create a new client. Does NOT set a cookie yet — call [`set_cookie`] before
    /// making authenticated requests.
    pub fn new() -> Result<Self, CoreError> {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .timeout(REQUEST_TIMEOUT)
            .build()?;
        Ok(Self {
            inner: client,
            csrf_tokens: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// Append only Roblox's validated browser ID for one operation, without persisting it.
    pub async fn add_browser_context(&self, cookie: &mut String) -> Result<(), CoreError> {
        let response = self
            .request(Method::GET, "https://www.roblox.com/home", cookie, None)
            .await?;
        if !response.status().is_success() {
            return Err(CoreError::RobloxApi {
                status: response.status().as_u16(),
                message: "Roblox browser context could not be loaded".into(),
            });
        }
        let tracker = response
            .headers()
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .find_map(|header| header.to_str().ok().and_then(browser_tracker))
            .ok_or_else(|| CoreError::AuthFailed("Roblox did not issue browser context".into()))?;
        cookie.push_str("; RBXEventTrackerV2=browserid=");
        cookie.push_str(tracker);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Core request helpers
    // ------------------------------------------------------------------

    /// Low-level request with automatic CSRF retry + exponential backoff.
    pub async fn request(
        &self,
        method: Method,
        url: &str,
        cookie: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<Response, CoreError> {
        let body = match body {
            Some(value) => ReqBody::Json(value),
            None => ReqBody::None,
        };
        self.request_inner(method, url, cookie, body).await
    }

    /// Send a pre-encoded body (e.g. `multipart/form-data` from
    /// [`crate::multipart`]) through the same CSRF-rotation and rate-limit
    /// machinery as [`RobloxClient::request`]. For multipart, `content_type`
    /// must carry the boundary.
    pub async fn request_raw(
        &self,
        method: Method,
        url: &str,
        cookie: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<Response, CoreError> {
        self.request_inner(
            method,
            url,
            cookie,
            ReqBody::Raw {
                content_type,
                bytes,
            },
        )
        .await
    }

    async fn request_inner(
        &self,
        method: Method,
        url: &str,
        cookie: &str,
        body: ReqBody<'_>,
    ) -> Result<Response, CoreError> {
        self.request_inner_with_retry_callback(method, url, cookie, body, |_| {})
            .await
    }

    async fn request_inner_with_retry_callback(
        &self,
        method: Method,
        url: &str,
        cookie: &str,
        body: ReqBody<'_>,
        mut on_retry: impl FnMut(&'static str),
    ) -> Result<Response, CoreError> {
        // Two independent counters. Sharing one made any request that had been
        // rate-limited skip its CSRF retry, returning an auth error while
        // holding the very token that would have worked.
        let mut attempt = 0u32;
        let mut csrf_attempt = 0u32;
        let key = cookie_key(cookie);

        loop {
            let mut headers = HeaderMap::new();
            // Attach cookie. An empty cookie means the caller wants an
            // anonymous request (public endpoints: thumbnails, game icons),
            // so send no header at all rather than a bare `.ROBLOSECURITY=`.
            if !cookie.is_empty() {
                let cookie_val = format!(".ROBLOSECURITY={cookie}");
                headers.insert(
                    COOKIE,
                    HeaderValue::from_str(&cookie_val)
                        .map_err(|e| CoreError::AuthFailed(e.to_string()))?,
                );
            }

            // Attach this cookie's CSRF token if we have one
            {
                let tokens = self.csrf_tokens.read().await;
                if let Some(t) = tokens.get(&key) {
                    headers.insert(
                        "x-csrf-token",
                        HeaderValue::from_str(t)
                            .map_err(|e| CoreError::AuthFailed(e.to_string()))?,
                    );
                }
            }

            // Always send Referer + an empty x-bound-auth-token so requests
            // line up with what the browser sends. The moderation endpoint
            // (and a few others) intermittently rejects requests missing
            // these even when the cookie itself is fine, which made
            // periodic revalidation overwrite specific ban reasons with the
            // generic fallback.
            headers.insert(REFERER, HeaderValue::from_static("https://www.roblox.com/"));
            headers.insert("x-bound-auth-token", HeaderValue::from_static(""));

            let mut req = self.inner.request(method.clone(), url).headers(headers);
            req = match body {
                ReqBody::Json(b) => req.json(b),
                // A fresh owned copy per attempt: `send()` consumes the body, so
                // a rotated CSRF token or a 429 backoff has to be able to hand
                // the same bytes over again.
                ReqBody::Raw {
                    content_type,
                    bytes,
                } => req
                    .header(CONTENT_TYPE, content_type)
                    .timeout(UPLOAD_TIMEOUT)
                    .body(bytes.to_vec()),
                // Roblox POST endpoints require application/json even with no body
                ReqBody::None if method == Method::POST => {
                    req.header(CONTENT_TYPE, "application/json")
                }
                ReqBody::None => req,
            };

            let resp = req.send().await?;

            match resp.status() {
                // Token rotation: update this cookie's token and retry
                StatusCode::FORBIDDEN => {
                    let rotated = resp
                        .headers()
                        .get("x-csrf-token")
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s.to_string());

                    let Some(new_token) = rotated else {
                        // No challenge header, so this was never about CSRF.
                        // The cookie is revoked or Roblox wants a challenge
                        // solved. Reporting it as a CSRF failure sent users
                        // chasing the wrong bug.
                        // only the presence of a challenge is kept, never its values
                        let challenged = resp.headers().contains_key("rblx-challenge-type");
                        let mut reason = resp.text().await.unwrap_or_default();
                        if challenged {
                            reason.insert_str(0, CHALLENGE_MARKER);
                        }
                        if reason.trim().is_empty() {
                            return Err(CoreError::CookieRejected);
                        }
                        return Err(CoreError::CookieRejectedWithReason(reason));
                    };

                    {
                        let mut tokens = self.csrf_tokens.write().await;
                        tokens.insert(key, new_token);
                    }

                    if csrf_attempt < MAX_CSRF_RETRIES {
                        csrf_attempt += 1;
                        debug!("CSRF token rotated, retrying (attempt {csrf_attempt})");
                        on_retry("csrf");
                        continue;
                    }
                    return Err(CoreError::AuthFailed(format!(
                        "403 Forbidden after {csrf_attempt} CSRF retries"
                    )));
                }
                // Rate-limit: exponential backoff, or whatever Roblox asked for.
                StatusCode::TOO_MANY_REQUESTS => {
                    if attempt >= MAX_RETRIES {
                        return Err(CoreError::RateLimited);
                    }
                    let wait =
                        retry_after(resp.headers()).unwrap_or_else(|| backoff_for_attempt(attempt));
                    // the host only: paths and queries can carry invitation codes
                    let host = resp.url().host_str().unwrap_or("unknown");
                    warn!("Rate limited by {host}, backing off {wait:?} (attempt {attempt})");
                    on_retry("rate_limit");
                    tokio::time::sleep(wait).await;
                    attempt += 1;
                    continue;
                }
                _ => return Ok(resp),
            }
        }
    }

    /// Perform a GET and return raw response bytes.
    pub async fn get_bytes(&self, url: &str, cookie: &str) -> Result<Vec<u8>, CoreError> {
        let resp = self.request(Method::GET, url, cookie, None).await?;
        let status = resp.status();
        if !status.is_success() {
            let msg = resp.text().await.unwrap_or_default();
            return Err(CoreError::RobloxApi {
                status: status.as_u16(),
                message: msg,
            });
        }
        let bytes = resp.bytes().await?;
        Ok(bytes.to_vec())
    }

    /// Convenience: perform a GET and return the response body as a string.
    pub async fn get_text(&self, url: &str, cookie: &str) -> Result<String, CoreError> {
        let resp = self.request(Method::GET, url, cookie, None).await?;
        let status = resp.status();
        if !status.is_success() {
            let msg = resp.text().await.unwrap_or_default();
            return Err(CoreError::RobloxApi {
                status: status.as_u16(),
                message: msg,
            });
        }
        let text = resp.text().await?;
        Ok(text)
    }

    /// Convenience: perform a GET and deserialize JSON.
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        url: &str,
        cookie: &str,
    ) -> Result<T, CoreError> {
        let resp = self.request(Method::GET, url, cookie, None).await?;
        let status = resp.status();
        if !status.is_success() {
            let msg = resp.text().await.unwrap_or_default();
            return Err(CoreError::RobloxApi {
                status: status.as_u16(),
                message: msg,
            });
        }
        let data = resp.json::<T>().await?;
        Ok(data)
    }

    /// Convenience: perform a POST and deserialize JSON.
    pub async fn post_json<T: DeserializeOwned>(
        &self,
        url: &str,
        cookie: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<T, CoreError> {
        let resp = self.request(Method::POST, url, cookie, body).await?;
        let status = resp.status();
        if !status.is_success() {
            let msg = resp.text().await.unwrap_or_default();
            return Err(CoreError::RobloxApi {
                status: status.as_u16(),
                message: msg,
            });
        }
        let data = resp.json::<T>().await?;
        Ok(data)
    }

    // ------------------------------------------------------------------
    // Auth-ticket generation
    // ------------------------------------------------------------------

    /// Request an authentication ticket from Roblox for game launch.
    /// Returns the ticket string on success.
    pub async fn generate_auth_ticket(&self, cookie: &str) -> Result<String, CoreError> {
        self.generate_auth_ticket_with_retry_callback(cookie, |_| {})
            .await
    }

    pub async fn generate_auth_ticket_with_retry_callback(
        &self,
        cookie: &str,
        on_retry: impl FnMut(&'static str),
    ) -> Result<String, CoreError> {
        let resp = self
            .request_inner_with_retry_callback(
                Method::POST,
                "https://auth.roblox.com/v1/authentication-ticket",
                cookie,
                ReqBody::None,
                on_retry,
            )
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let msg = resp.text().await.unwrap_or_default();
            return Err(CoreError::AuthFailed(format!(
                "ticket request failed ({status}): {msg}"
            )));
        }

        resp.headers()
            .get("rbx-authentication-ticket")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .ok_or(CoreError::AuthFailed(
                "no rbx-authentication-ticket header in response".into(),
            ))
    }

    // ------------------------------------------------------------------
    // Sessions
    // ------------------------------------------------------------------

    /// Sign out every other session of this account, and with `everywhere`
    /// this one too.
    pub async fn sign_out_sessions(
        &self,
        cookie: &str,
        everywhere: bool,
    ) -> Result<SignOut, CoreError> {
        self.sign_out_sessions_at(&SessionUrls::roblox(), cookie, everywhere)
            .await
    }

    async fn sign_out_sessions_at(
        &self,
        urls: &SessionUrls,
        cookie: &str,
        everywhere: bool,
    ) -> Result<SignOut, CoreError> {
        let deadline = tokio::time::Instant::now() + urls.budget;
        let response = match tokio::time::timeout_at(
            deadline,
            self.request(
                Method::POST,
                &urls.sign_out_others,
                cookie,
                Some(&serde_json::json!({})),
            ),
        )
        .await
        {
            Ok(Ok(response)) => response,
            // the request may have been processed even though no answer came back
            Err(_) => return Ok(SignOut::Unverified { replacement: None }),
            Ok(Err(error)) if answer_may_be_lost(&error) => {
                return Ok(SignOut::Unverified { replacement: None })
            }
            Ok(Err(error)) => return Err(error),
        };
        if !response.status().is_success() {
            return Err(session_refusal(response.status()));
        }
        let replacement = response
            .headers()
            .get_all(SET_COOKIE)
            .iter()
            .find_map(|header| header.to_str().ok().and_then(session_cookie))
            .map(str::to_string);
        // past this point other sessions are gone, so nothing may lose a new cookie
        let current = replacement.as_deref().unwrap_or(cookie);
        if everywhere {
            return Ok(
                match tokio::time::timeout_at(
                    deadline,
                    self.request(Method::POST, &urls.logout, current, None),
                )
                .await
                {
                    Ok(Ok(response))
                        if response.status().is_success()
                            || response.status() == StatusCode::UNAUTHORIZED =>
                    {
                        SignOut::SignedOut
                    }
                    // Roblox answered and did not end the current session
                    Ok(Ok(_)) => SignOut::CurrentKept { replacement },
                    // no answer: the login may be gone, so it is not reported as working
                    Err(_) => SignOut::Unverified { replacement },
                    Ok(Err(error)) if answer_may_be_lost(&error) => {
                        SignOut::Unverified { replacement }
                    }
                    Ok(Err(_)) => SignOut::CurrentKept { replacement },
                },
            );
        }
        if replacement.is_none() {
            // only a successful check proves the old login still works
            return Ok(
                match tokio::time::timeout_at(
                    deadline,
                    self.request(Method::GET, &urls.authenticated, cookie, None),
                )
                .await
                {
                    Ok(Ok(response)) if response.status().is_success() => {
                        SignOut::SignedIn { replacement }
                    }
                    Ok(Ok(response)) if response.status() == StatusCode::UNAUTHORIZED => {
                        SignOut::SignedOut
                    }
                    _ => SignOut::Unverified { replacement: None },
                },
            );
        }
        Ok(SignOut::SignedIn { replacement })
    }

    // ------------------------------------------------------------------
    // Validation
    // ------------------------------------------------------------------

    /// Validate a cookie by fetching the authenticated user info.
    /// Returns `(user_id, username, display_name)` on success.
    pub async fn validate_cookie(&self, cookie: &str) -> Result<(u64, String, String), CoreError> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct AuthUser {
            id: u64,
            name: String,
            display_name: String,
        }
        let user: AuthUser = self
            .get_json("https://users.roblox.com/v1/users/authenticated", cookie)
            .await?;
        Ok((user.id, user.name, user.display_name))
    }
}

impl Default for RobloxClient {
    fn default() -> Self {
        Self::new().expect("failed to build reqwest client")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn read_test_request(stream: &mut tokio::net::TcpStream) {
        let mut bytes = Vec::new();
        let mut chunk = [0; 1024];
        while !bytes.windows(4).any(|window| window == b"\r\n\r\n") {
            let count = stream.read(&mut chunk).await.unwrap();
            assert_ne!(count, 0);
            bytes.extend_from_slice(&chunk[..count]);
        }
    }

    #[tokio::test]
    async fn retry_callback_reports_csrf_rotation_without_changing_retry_behavior() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut first, _) = listener.accept().await.unwrap();
            read_test_request(&mut first).await;
            first
                .write_all(
                    b"HTTP/1.1 403 Forbidden\r\nx-csrf-token: synthetic-token\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                )
                .await
                .unwrap();
            let (mut second, _) = listener.accept().await.unwrap();
            read_test_request(&mut second).await;
            second
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                .await
                .unwrap();
        });
        let client = RobloxClient::new().unwrap();
        let mut retries = Vec::new();
        let response = client
            .request_inner_with_retry_callback(
                Method::POST,
                &format!("http://{address}/"),
                "synthetic-cookie",
                ReqBody::None,
                |reason| retries.push(reason),
            )
            .await
            .unwrap();
        assert!(response.status().is_success());
        assert_eq!(retries, ["csrf"]);
        server.await.unwrap();
    }

    #[tokio::test]
    async fn retry_callback_reports_rate_limiting_before_the_existing_backoff() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut first, _) = listener.accept().await.unwrap();
            read_test_request(&mut first).await;
            first
                .write_all(
                    b"HTTP/1.1 429 Too Many Requests\r\nretry-after: 0\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                )
                .await
                .unwrap();
            let (mut second, _) = listener.accept().await.unwrap();
            read_test_request(&mut second).await;
            second
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                .await
                .unwrap();
        });
        let client = RobloxClient::new().unwrap();
        let mut retries = Vec::new();
        let response = client
            .request_inner_with_retry_callback(
                Method::POST,
                &format!("http://{address}/"),
                "synthetic-cookie",
                ReqBody::None,
                |reason| retries.push(reason),
            )
            .await
            .unwrap();
        assert!(response.status().is_success());
        assert_eq!(retries, ["rate_limit"]);
        server.await.unwrap();
    }

    #[test]
    fn browser_context_accepts_only_roblox_tracker_with_numeric_browser_id() {
        assert_eq!(browser_tracker("RBXEventTrackerV2=CreateDate=synthetic&rbxid=42&browserid=123456; Domain=roblox.com; Secure"), Some("123456"));
        assert_eq!(
            browser_tracker("RBXEventTrackerV2=BrowserID=42"),
            Some("42")
        );
        for header in [
            "OtherCookie=browserid=42",
            "RBXEventTrackerV2=rbxid=42",
            "RBXEventTrackerV2=browserid=",
            "RBXEventTrackerV2=browserid=0",
            "RBXEventTrackerV2=browserid=-1",
            "RBXEventTrackerV2=browserid=42\r\nInjected: value",
            "RBXEventTrackerV2=browserid=42%3bsecret=value",
            "RBXEventTrackerV2=browserid=18446744073709551616",
        ] {
            assert!(browser_tracker(header).is_none());
        }
    }

    /// Answer one request per canned response, returning each request line.
    async fn canned(
        responses: Vec<&'static str>,
    ) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let mut seen = Vec::new();
            for response in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut bytes = Vec::new();
                let mut chunk = [0; 1024];
                while !bytes.windows(4).any(|window| window == b"\r\n\r\n") {
                    let count = stream.read(&mut chunk).await.unwrap();
                    assert_ne!(count, 0);
                    bytes.extend_from_slice(&chunk[..count]);
                }
                let text = String::from_utf8_lossy(&bytes);
                // the whole head, so a test can check the cookie that was sent
                seen.push(text.to_string());
                match response {
                    // read the request and answer nothing, as a lost reply does
                    "" => {}
                    // an answer that does not come in time
                    "HANG" => tokio::time::sleep(Duration::from_secs(2)).await,
                    _ => stream.write_all(response.as_bytes()).await.unwrap(),
                }
            }
            seen
        });
        (base, server)
    }

    const OK: &str = "HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
    const REISSUED: &str = "HTTP/1.1 200 OK\r\nset-cookie: .ROBLOSECURITY=synthetic-new; domain=.roblox.com; HttpOnly\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
    const DENIED: &str =
        "HTTP/1.1 401 Unauthorized\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
    const BROKEN: &str = "HTTP/1.1 500 Server Error\r\ncontent-length: 14\r\nconnection: close\r\n\r\nsynthetic-body";
    const USER: &str = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 40\r\nconnection: close\r\n\r\n{\"id\":5,\"name\":\"a\",\"displayName\":\"abcd\"}";

    async fn sign_out(
        responses: Vec<&'static str>,
        everywhere: bool,
    ) -> (Result<SignOut, CoreError>, Vec<String>) {
        let (base, server) = canned(responses).await;
        let result = RobloxClient::new()
            .unwrap()
            .sign_out_sessions_at(&SessionUrls::under(&base), "synthetic-old", everywhere)
            .await;
        // a missing request must fail the test, not leave it waiting for one
        let mut server = server;
        let seen = match tokio::time::timeout(Duration::from_secs(10), &mut server).await {
            Ok(seen) => seen.unwrap(),
            Err(_) => {
                server.abort();
                panic!("the sign-out did not make every expected request");
            }
        };
        (result, seen)
    }

    #[test]
    fn only_a_usable_replacement_cookie_is_taken_from_the_response() {
        for header in [
            ".ROBLOSECURITY=",
            ".ROBLOSECURITY=; Max-Age=0",
            "Other=value",
            ".ROBLOSECURITY=has space",
            "x.ROBLOSECURITY=value",
        ] {
            assert_eq!(session_cookie(header), None, "{header}");
        }
        assert_eq!(
            session_cookie(".ROBLOSECURITY=_|WARNING:-synthetic|_AB12; Path=/"),
            Some("_|WARNING:-synthetic|_AB12")
        );
    }

    #[tokio::test]
    async fn signing_out_other_sessions_returns_the_reissued_cookie() {
        let (result, seen) = sign_out(vec![REISSUED], false).await;
        assert_eq!(
            result.unwrap(),
            SignOut::SignedIn {
                replacement: Some("synthetic-new".into())
            }
        );
        assert!(seen[0].starts_with("POST /v2/logoutfromallsessionsandreauthenticate "));
    }

    #[tokio::test]
    async fn without_a_reissued_cookie_the_old_one_is_checked_before_it_is_trusted() {
        let (result, _) = sign_out(vec![OK, USER], false).await;
        assert_eq!(result.unwrap(), SignOut::SignedIn { replacement: None });
        let (result, _) = sign_out(vec![OK, DENIED], false).await;
        assert_eq!(result.unwrap(), SignOut::SignedOut);
    }

    #[tokio::test]
    async fn an_inconclusive_login_check_is_not_reported_as_signed_in() {
        // a 5xx from the check says nothing about the login either way
        let (result, _) = sign_out(vec![OK, BROKEN], false).await;
        assert_eq!(result.unwrap(), SignOut::Unverified { replacement: None });
    }

    #[tokio::test]
    async fn a_lost_first_answer_is_unknown_and_not_a_refusal() {
        let (result, _) = sign_out(vec![""], false).await;
        assert_eq!(result.unwrap(), SignOut::Unverified { replacement: None });
    }

    #[tokio::test]
    async fn an_answer_that_misses_the_budget_is_unknown() {
        let (base, server) = canned(vec!["HANG"]).await;
        let mut urls = SessionUrls::under(&base);
        urls.budget = Duration::from_millis(300);
        let result = RobloxClient::new()
            .unwrap()
            .sign_out_sessions_at(&urls, "synthetic-old", false)
            .await;
        assert_eq!(result.unwrap(), SignOut::Unverified { replacement: None });
        server.abort();
    }

    #[tokio::test]
    async fn a_request_that_never_connects_is_still_an_error() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let result = RobloxClient::new()
            .unwrap()
            .sign_out_sessions_at(&SessionUrls::under(&base), "synthetic-old", false)
            .await;
        assert!(matches!(result, Err(CoreError::Http(_))));
    }

    #[tokio::test]
    async fn a_refused_sign_out_is_an_error_without_response_text() {
        let (result, _) = sign_out(vec![BROKEN], false).await;
        let error = result.unwrap_err().to_string();
        assert!(!error.contains("synthetic-body"), "{error}");
        let (result, _) = sign_out(vec![DENIED], true).await;
        assert!(matches!(result, Err(CoreError::CookieRejected)));
    }

    #[tokio::test]
    async fn signing_out_everywhere_also_ends_the_reissued_session() {
        let (result, seen) = sign_out(vec![REISSUED, OK], true).await;
        assert_eq!(result.unwrap(), SignOut::SignedOut);
        assert!(seen[1].starts_with("POST /v2/logout "));
        // the final logout must carry the new session, not the one just ended
        assert!(
            seen[1].contains(".ROBLOSECURITY=synthetic-new"),
            "{}",
            seen[1]
        );
        assert!(!seen[1].contains("synthetic-old"), "{}", seen[1]);
    }

    #[tokio::test]
    async fn a_failed_final_logout_keeps_the_new_cookie_instead_of_losing_it() {
        let (result, _) = sign_out(vec![REISSUED, BROKEN], true).await;
        assert_eq!(
            result.unwrap(),
            SignOut::CurrentKept {
                replacement: Some("synthetic-new".into())
            }
        );
    }

    #[tokio::test]
    async fn a_lost_final_logout_keeps_the_new_cookie_but_is_not_a_refusal() {
        let (result, _) = sign_out(vec![REISSUED, ""], true).await;
        assert_eq!(
            result.unwrap(),
            SignOut::Unverified {
                replacement: Some("synthetic-new".into())
            }
        );
    }

    #[test]
    fn backoff_grows_and_is_capped() {
        // Jitter is +/-12.5%, so assert on bands rather than exact values.
        let first = backoff_for_attempt(0);
        assert!(first >= Duration::from_millis(875) && first <= Duration::from_millis(1_125));

        let fourth = backoff_for_attempt(3);
        assert!(fourth >= Duration::from_millis(7_000) && fourth <= Duration::from_millis(9_000));

        // Past the cap, and at an attempt count that would overflow a naive
        // `2u64.pow(attempt)`.
        for attempt in [6u32, 40, u32::MAX] {
            let wait = backoff_for_attempt(attempt);
            assert!(
                wait <= Duration::from_millis(MAX_BACKOFF_MS + MAX_BACKOFF_MS / 8),
                "attempt {attempt} gave {wait:?}"
            );
        }
    }

    #[test]
    fn backoff_does_not_return_a_single_fixed_value() {
        // The whole point of the jitter: concurrent uploads that are rate
        // limited together must not all wake together.
        let waits: std::collections::HashSet<Duration> =
            (0..40).map(|_| backoff_for_attempt(3)).collect();
        assert!(waits.len() > 1, "backoff produced no spread");
    }

    fn headers_with(name: &str, value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            reqwest::header::HeaderName::from_bytes(name.as_bytes()).unwrap(),
            HeaderValue::from_str(value).unwrap(),
        );
        headers
    }

    #[test]
    fn retry_after_is_honoured_in_seconds() {
        assert_eq!(
            retry_after(&headers_with("retry-after", "7")),
            Some(Duration::from_secs(7))
        );
        assert_eq!(
            retry_after(&headers_with("retry-after", " 12 ")),
            Some(Duration::from_secs(12))
        );
    }

    #[test]
    fn an_absurd_retry_after_is_clamped_not_obeyed() {
        // Roblox sometimes answers with hundreds of seconds. Sitting that out
        // is indistinguishable from a hang.
        assert_eq!(
            retry_after(&headers_with("retry-after", "3600")),
            Some(Duration::from_secs(MAX_RETRY_AFTER_SECS))
        );
    }

    #[test]
    fn an_unparseable_retry_after_falls_back_to_local_backoff() {
        // The HTTP-date form is legal but Roblox does not send it, and guessing
        // at clock skew would be worse than the local backoff.
        assert_eq!(retry_after(&HeaderMap::new()), None);
        assert_eq!(
            retry_after(&headers_with(
                "retry-after",
                "Wed, 21 Oct 2026 07:28:00 GMT"
            )),
            None
        );
        assert_eq!(retry_after(&headers_with("retry-after", "")), None);
    }

    #[test]
    fn an_upload_gets_far_longer_than_an_ordinary_request() {
        // A multi-megabyte body on a normal home uplink crosses 30s, and the
        // resulting timeout is indistinguishable from a rejection.
        assert!(UPLOAD_TIMEOUT >= REQUEST_TIMEOUT * 4);
    }
}
