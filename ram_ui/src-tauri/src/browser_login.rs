//! Isolated Roblox browser subprocesses.
//!
//! Browse-as windows run in a child process so their browser profile and
//! event loop have an independent lifetime from the main Tauri interface.
//! The CLI dispatcher handles child flags before starting Tauri. The browser
//! login child mode is retained for compatibility; interactive account login
//! uses the isolated Tauri window in login.rs.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use tracing::{info, warn};
use webview2_com::{
    take_pwstr, LaunchingExternalUriSchemeEventHandler,
    Microsoft::Web::WebView2::Win32::ICoreWebView2_18,
};
use windows_core::Interface;
use wry::{NewWindowResponse, WebContext, WebViewBuilder, WebViewExtWindows};

/// CLI flag that switches `main()` into child webview mode.
/// Invoked as: `rm_tauri.exe --browser-login <profile_dir> <outfile>`.
pub const FLAG: &str = "--browser-login";

/// CLI flag for the "Open browser as <account>" child mode.
/// Invoked as: `rm_tauri.exe --browse-as <profile_dir> <cookie_file>`.
pub const BROWSE_AS_FLAG: &str = "--browse-as";

const LOGIN_URL: &str = "https://www.roblox.com/login";
/// First page the browse-as child navigates to. Picked so it's small and
/// always loads — its only purpose is to give us a roblox.com origin from
/// which to install the auth cookie via `document.cookie`. The init script
/// then immediately redirects away before the login form renders.
const BROWSE_AS_BOOT_URL: &str = "https://www.roblox.com/login";
/// Path component of [`BROWSE_AS_BOOT_URL`] — used by the init script to
/// detect the bootstrap navigation and skip the redirect on subsequent ones.
const BROWSE_AS_BOOT_PATH: &str = "/login";
const BROWSE_AS_HOME_URL: &str = "https://www.roblox.com/home";
const BROWSE_AS_REQUEST_FILE: &str = "launch_request";
const POLL_INTERVAL: Duration = Duration::from_millis(400);

pub enum LoginOutcome {
    Success(String),
    Cancelled,
    Failed(String),
}

/// Read and consume a place ID handed back by a browse-as child after RM
/// blocked Roblox's external player launch.
pub fn take_browse_as_launch_request(data_dir: &Path) -> Option<u64> {
    let browse_dir = data_dir.join("webview_browse_as");
    let entries = std::fs::read_dir(browse_dir).ok()?;

    for entry in entries.flatten() {
        let request_path = entry.path().join(BROWSE_AS_REQUEST_FILE);
        let Ok(contents) = std::fs::read_to_string(&request_path) else {
            continue;
        };
        let _ = std::fs::remove_file(request_path);
        if let Ok(place_id) = contents.trim().parse::<u64>() {
            return Some(place_id);
        }
    }
    None
}

/// Delete one account's browse-as profile, which holds its signed-in session.
pub fn remove_browse_as_profile(data_dir: &Path, user_id: u64) -> std::io::Result<()> {
    let profile = data_dir.join("webview_browse_as").join(user_id.to_string());
    match std::fs::remove_dir_all(profile) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Remove per-account browse-as profiles whose numeric IDs are no longer in
/// the account store. Returns the number of profiles removed.
pub fn clean_orphaned_browse_as_data(
    data_dir: &Path,
    known_user_ids: &std::collections::HashSet<u64>,
) -> Result<usize, String> {
    let browse_dir = data_dir.join("webview_browse_as");
    let entries =
        std::fs::read_dir(&browse_dir).map_err(|e| format!("read browse-as data: {e}"))?;
    let mut removed = 0;

    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Ok(user_id) = name.parse::<u64>() else {
            continue;
        };
        if !known_user_ids.contains(&user_id) {
            tracing::info!(user_id, "Removing orphaned browse-as profile directory");
            std::fs::remove_dir_all(&path)
                .map_err(|e| format!("remove orphaned profile {user_id}: {e}"))?;
            removed += 1;
        }
    }
    tracing::debug!(removed, "Orphaned browse-as profiles cleanup complete");
    Ok(removed)
}

fn extract_place_id(uri: &str) -> Option<u64> {
    let lower = uri.to_ascii_lowercase();
    for marker in ["placeid%3d", "placeid="] {
        let Some(marker_start) = lower.find(marker) else {
            continue;
        };
        let start = marker_start + marker.len();
        let end = uri[start..]
            .bytes()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if end > 0 {
            if let Ok(place_id) = uri[start..start + end].parse::<u64>() {
                return Some(place_id);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Parent side — spawn the helper subprocess and deliver its result.
// ---------------------------------------------------------------------------

pub fn spawn(profile_dir: PathBuf, tx: Sender<LoginOutcome>) {
    std::thread::spawn(move || {
        let outcome = match spawn_and_wait(profile_dir) {
            Ok(o) => o,
            Err(e) => {
                warn!("browser_login parent: {e}");
                LoginOutcome::Failed(e)
            }
        };
        let _ = tx.send(outcome);
    });
}

/// Run the login helper synchronously for callers that can await it off the
/// Tauri command thread. The cookie is returned only to the command layer so
/// it can be encrypted immediately; it never crosses into the frontend.
pub fn login_blocking(profile_dir: PathBuf) -> Result<Option<String>, String> {
    match spawn_and_wait(profile_dir)? {
        LoginOutcome::Success(cookie) => Ok(Some(cookie)),
        LoginOutcome::Cancelled => Ok(None),
        LoginOutcome::Failed(error) => Err(error),
    }
}

fn spawn_and_wait(profile_dir: PathBuf) -> Result<LoginOutcome, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let outfile = profile_dir.join("cookie.out");
    // Clear any leftover from a prior attempt so `exists()` means "this run"
    let _ = std::fs::remove_file(&outfile);

    info!("browser_login parent: spawning child {}", exe.display());
    let status = std::process::Command::new(&exe)
        .arg(FLAG)
        .arg(&profile_dir)
        .arg(&outfile)
        .status()
        .map_err(|e| format!("spawn child: {e}"))?;

    if !status.success() {
        return Err(format!("child exited unsuccessfully: {status}"));
    }

    match std::fs::read_to_string(&outfile) {
        Ok(cookie) if !cookie.trim().is_empty() => {
            let cookie = cookie.trim().to_string();
            let _ = std::fs::remove_file(&outfile);
            Ok(LoginOutcome::Success(cookie))
        }
        _ => Ok(LoginOutcome::Cancelled),
    }
}

// ---------------------------------------------------------------------------
// Child side — runs on this process's main thread, hosts the webview, exits.
// ---------------------------------------------------------------------------

/// Entry point for the child process. Blocks until the user logs in or closes
/// the window, then returns an exit code for `std::process::exit`.
pub fn run_child(profile_dir: PathBuf, outfile: PathBuf) -> i32 {
    match run_child_inner(profile_dir, outfile) {
        Ok(()) => 0,
        Err(e) => {
            warn!("browser_login child: {e}");
            1
        }
    }
}

fn run_child_inner(profile_dir: PathBuf, outfile: PathBuf) -> Result<(), String> {
    info!(
        "browser_login child: start, profile={}, out={}",
        profile_dir.display(),
        outfile.display()
    );
    std::fs::create_dir_all(&profile_dir).map_err(|e| format!("create profile dir: {e}"))?;

    let event_loop = EventLoopBuilder::<()>::new().build();

    let window = WindowBuilder::new()
        .with_title("Log in to Roblox")
        .with_inner_size(tao::dpi::LogicalSize::new(500.0, 720.0))
        .build(&event_loop)
        .map_err(|e| format!("window build: {e}"))?;

    let mut web_context = WebContext::new(Some(profile_dir));

    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_general_autofill_enabled(false)
        .with_url(LOGIN_URL)
        .build(&window)
        .map_err(|e| format!("webview build: {e}"))?;

    info!("browser_login child: entering event loop");
    let mut next_poll = Instant::now() + POLL_INTERVAL;
    let mut done = false;

    // `run` diverges (`-> !`) — the process exits when we request
    // ControlFlow::Exit, so there's no code after this point.
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::WaitUntil(next_poll);

        match event {
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                if !done {
                    if let Some(cookie) = try_extract_cookie(&webview) {
                        info!("browser_login child: cookie captured, writing outfile");
                        if let Err(e) = std::fs::write(&outfile, &cookie) {
                            warn!("failed to write cookie outfile: {e}");
                        }
                        done = true;
                        *control_flow = ControlFlow::Exit;
                        return;
                    }
                }
                next_poll = Instant::now() + POLL_INTERVAL;
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    })
}

fn try_extract_cookie(webview: &wry::WebView) -> Option<String> {
    let cookies = webview.cookies().ok()?;
    cookies.into_iter().find_map(|c| {
        if c.name() == ".ROBLOSECURITY" && !c.value().is_empty() {
            Some(c.value().to_string())
        } else {
            None
        }
    })
}

// ---------------------------------------------------------------------------
// "Open browser as" — fire-and-forget child window pre-loaded with an
// account's cookie. Unlike the login flow there's no value to return: the
// parent spawns it detached and the user closes the window when done.
// ---------------------------------------------------------------------------

/// Parent-side: spawn a detached child window logged in as the given cookie.
/// The cookie is handed over via a one-shot file inside `profile_dir`; the
/// child deletes that file as its first action so the secret never lives on
/// disk longer than the spawn race. `label` is the username (or anon tag)
/// shown in the window title.
pub fn spawn_browse_as(profile_dir: PathBuf, cookie: String, label: String) -> Result<(), String> {
    spawn_browse_as_to(profile_dir, cookie, label, None)
}

/// Parent-side variant that opens the authenticated webview at a destination URL.
pub fn spawn_browse_as_to(
    profile_dir: PathBuf,
    cookie: String,
    label: String,
    destination_url: Option<String>,
) -> Result<(), String> {
    std::fs::create_dir_all(&profile_dir).map_err(|e| format!("create profile dir: {e}"))?;
    let cookie_in = profile_dir.join("cookie.in");
    // Clear any leftover from a previous failed spawn before writing fresh.
    let _ = std::fs::remove_file(&cookie_in);
    std::fs::write(&cookie_in, cookie.as_bytes()).map_err(|e| format!("write cookie file: {e}"))?;

    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    info!("browse_as parent: spawning child {}", exe.display());
    std::process::Command::new(&exe)
        .arg(BROWSE_AS_FLAG)
        .arg(&profile_dir)
        .arg(&cookie_in)
        .arg(&label)
        .args(destination_url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .map_err(|e| {
            // Best-effort cleanup if the spawn itself failed
            let _ = std::fs::remove_file(&cookie_in);
            format!("spawn child: {e}")
        })?;
    Ok(())
}

/// Entry point for the browse-as child. Returns an exit code for `std::process::exit`.
pub fn run_browse_as_child(profile_dir: PathBuf, cookie_in: PathBuf, label: String) -> i32 {
    match run_browse_as_inner(profile_dir, cookie_in, label, None) {
        Ok(()) => 0,
        Err(e) => {
            warn!("browse_as child: {e}");
            1
        }
    }
}

pub fn run_browse_as_child_to(
    profile_dir: PathBuf,
    cookie_in: PathBuf,
    label: String,
    destination_url: String,
) -> i32 {
    match run_browse_as_inner(profile_dir, cookie_in, label, Some(destination_url)) {
        Ok(()) => 0,
        Err(e) => {
            warn!("browse_as child: {e}");
            1
        }
    }
}

fn run_browse_as_inner(
    profile_dir: PathBuf,
    cookie_in: PathBuf,
    label: String,
    destination_url: Option<String>,
) -> Result<(), String> {
    info!("browse_as child: start, profile={}", profile_dir.display());

    // Read and immediately delete the cookie hand-off file.
    let cookie_value =
        std::fs::read_to_string(&cookie_in).map_err(|e| format!("read cookie file: {e}"))?;
    let _ = std::fs::remove_file(&cookie_in);
    let cookie_value = cookie_value.trim().to_string();
    if !valid_cookie_value(&cookie_value) {
        return Err("invalid cookie hand-off".into());
    }

    std::fs::create_dir_all(&profile_dir).map_err(|e| format!("create profile dir: {e}"))?;
    let launch_request_path = profile_dir.join(BROWSE_AS_REQUEST_FILE);

    let event_loop = EventLoopBuilder::<()>::new().build();

    let title = if label.is_empty() {
        "Browsing as account".to_string()
    } else {
        format!("Browsing as {label}")
    };
    let window = WindowBuilder::new()
        .with_title(&title)
        .with_inner_size(tao::dpi::LogicalSize::new(1100.0, 800.0))
        .build(&event_loop)
        .map_err(|e| format!("window build: {e}"))?;

    let mut web_context = WebContext::new(Some(profile_dir));

    // WebView2's CookieManager.CreateCookie quietly stores any cookie whose
    // Domain attribute matches the host as host-only — Domain=roblox.com never
    // gets sent to www.roblox.com, and Domain=.roblox.com fares no better. So
    // we install the cookie from inside roblox.com's own origin via
    // document.cookie, which the underlying Chromium parser handles per
    // RFC 6265 (treating any Domain as covering subdomains).
    // bootstrap runs only once per session so a rejected cookie does not
    // repeatedly replace the login form or overwrite a manual sign-in.
    let destination_url = destination_url
        .filter(|url| url.starts_with("https://www.roblox.com/"))
        .unwrap_or_else(|| BROWSE_AS_HOME_URL.to_string());
    let cookie_bootstrap = browse_as_cookie_bootstrap(&cookie_value, &destination_url)?;
    let init_script = format!(
        r#"{cookie_bootstrap}
        (function(){{
            function report(url) {{
                try {{ window.ipc.postMessage("LAUNCH_INTERCEPT:" + url); }} catch (e) {{}}
            }}
            // catch location.href = "roblox-player:..."
            try {{
                var d = Object.getOwnPropertyDescriptor(Location.prototype, "href");
                Object.defineProperty(window.location, "href", {{
                    set: function(url) {{
                        if (typeof url === "string" && url.indexOf("roblox-player:") === 0) {{
                            report(url);
                            return;
                        }}
                        d.set.call(this, url);
                    }},
                    get: d.get,
                    configurable: true
                }});
            }} catch (e) {{}}
            // catch location.assign(...) / location.replace(...)
            try {{
                ["assign", "replace"].forEach(function(fn) {{
                    var orig = window.location[fn].bind(window.location);
                    window.location[fn] = function(url) {{
                        if (typeof url === "string" && url.indexOf("roblox-player:") === 0) {{
                            report(url);
                            return;
                        }}
                        return orig(url);
                    }};
                }});
            }} catch (e) {{}}
            // catch window.open("roblox-player:...")
            try {{
                var origOpen = window.open.bind(window);
                window.open = function(url, ...rest) {{
                    if (typeof url === "string" && url.indexOf("roblox-player:") === 0) {{
                        report(url);
                        return null;
                    }}
                    return origOpen(url, ...rest);
                }};
            }} catch (e) {{}}
            // catch <a href="roblox-player:...">.click()
            document.addEventListener("click", function(e) {{
                var a = e.target.closest && e.target.closest("a[href^='roblox-player:']");
                if (a) {{
                    e.preventDefault();
                    e.stopPropagation();
                    report(a.href);
                }}
            }}, true);
        }})();"#,
    );

    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_general_autofill_enabled(false)
        .with_url(BROWSE_AS_BOOT_URL)
        .with_initialization_script(&init_script)
        .with_navigation_handler(|url: String| {
            // browsed addresses can carry private server codes, so never log them
            if url.starts_with("roblox-player:") {
                tracing::warn!("browse_as child: intercepted launch attempt");
                false
            } else {
                true
            }
        })
        .with_new_window_req_handler(|url, _features| {
            if url.starts_with("roblox-player:") {
                tracing::warn!("browse_as child: blocked launch attempt");
                NewWindowResponse::Deny
            } else {
                NewWindowResponse::Allow
            }
        })
        .with_ipc_handler(move |request: wry::http::Request<String>| {
            let message = request.body();

            if message.starts_with("LAUNCH_INTERCEPT:") {
                tracing::warn!("browse_as child: intercepted launch attempt");
                // TODO: parse placeId out of the message, write handoff file, close window
            }
        })
        .build(&window)
        .map_err(|e| format!("webview build: {e}"))?;

    // External protocol launches bypass wry's navigation and new-window
    // callbacks. Cancel them at the WebView2 boundary instead.
    if let Ok(webview18) = webview.webview().cast::<ICoreWebView2_18>() {
        let handler = LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut uri = windows_core::PWSTR::null();
                unsafe { args.Uri(&mut uri)? };
                let uri = take_pwstr(uri);
                if uri
                    .get(.."roblox-player:".len())
                    .is_some_and(|scheme| scheme.eq_ignore_ascii_case("roblox-player:"))
                {
                    tracing::warn!("browse_as child: blocked roblox-player launch");
                    if let Some(place_id) = extract_place_id(&uri) {
                        if let Err(error) =
                            std::fs::write(&launch_request_path, place_id.to_string())
                        {
                            tracing::warn!("browse_as child: failed to notify parent: {error}");
                        }
                    } else {
                        tracing::warn!("browse_as child: blocked launch had no place ID");
                    }
                    unsafe { args.SetCancel(true)? };
                }
            }
            Ok(())
        }));
        unsafe {
            webview18
                .add_LaunchingExternalUriScheme(&handler, &mut 0)
                .map_err(|e| format!("external URI handler: {e:?}"))?;
        }
    } else {
        warn!("browse_as child: WebView2 external URI cancellation is unavailable");
    }

    info!("browse_as child: entering event loop");
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        // `webview` is moved into this closure so it isn't dropped early —
        // dropping it would tear down the window.
        let _ = &webview;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    })
}

fn browse_as_cookie_bootstrap(cookie_value: &str, destination_url: &str) -> Result<String, String> {
    let cookie_js_literal =
        serde_json::to_string(cookie_value).map_err(|e| format!("serialize cookie for JS: {e}"))?;
    let boot_path_js = serde_json::to_string(BROWSE_AS_BOOT_PATH)
        .map_err(|e| format!("serialize boot path for JS: {e}"))?;
    let destination_js = serde_json::to_string(destination_url)
        .map_err(|e| format!("serialize destination for JS: {e}"))?;
    Ok(format!(
        r#"(function(){{
            try {{
                if (window.top !== window) return;
            }} catch (e) {{
                return;
            }}
            var firstRun = false;
            try {{
                var key = "rm-browse-as-cookie-bootstrap-v1";
                if (!sessionStorage.getItem(key)) {{
                    sessionStorage.setItem(key, "1");
                    firstRun = true;
                }}
            }} catch (e) {{}}
            if (!firstRun) return;
            try {{
                document.cookie = ".ROBLOSECURITY=" + {cookie_js_literal} +
                    "; path=/; domain=.roblox.com; secure; samesite=lax";
            }} catch (e) {{}}
            try {{
                if (location.pathname.toLowerCase() === {boot_path_js}) {{
                    location.replace({destination_js});
                }}
            }} catch (e) {{}}
        }})();"#
    ))
}

fn valid_cookie_value(cookie: &str) -> bool {
    !cookie.is_empty()
        && cookie.bytes().all(|byte| {
            (0x21..=0x7e).contains(&byte) && !matches!(byte, b'"' | b',' | b';' | b'\\')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browse_as_cookie_bootstrap_is_one_shot_and_uses_escaped_values() {
        let script =
            browse_as_cookie_bootstrap("synthetic-cookie\"value", "https://www.roblox.com/home")
                .unwrap();
        assert!(script.contains("sessionStorage.getItem(key)"));
        assert!(script.contains("sessionStorage.setItem(key, \"1\")"));
        assert!(script.contains("if (window.top !== window) return;"));
        assert!(script.contains("if (!firstRun) return;"));
        assert!(script.contains(r#"synthetic-cookie\"value"#));
    }

    #[test]
    fn removing_a_profile_leaves_other_accounts_alone() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        for id in ["1", "2"] {
            std::fs::create_dir_all(directory.join("webview_browse_as").join(id)).unwrap();
        }
        remove_browse_as_profile(&directory, 1).unwrap();
        remove_browse_as_profile(&directory, 1).unwrap();
        assert!(!directory.join("webview_browse_as").join("1").exists());
        assert!(directory.join("webview_browse_as").join("2").exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn browse_as_rejects_cookie_values_that_can_change_cookie_attributes() {
        assert!(valid_cookie_value("synthetic|cookie-value_123"));
        assert!(!valid_cookie_value("synthetic; path=/"));
        assert!(!valid_cookie_value("synthetic\ncookie"));
        assert!(!valid_cookie_value(""));
    }
}
