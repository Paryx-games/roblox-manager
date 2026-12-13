//! Isolated Roblox browser subprocesses.
//!
//! Browse-as windows run in a child process so their browser profile and
//! event loop have an independent lifetime from the main Tauri interface.
//! The CLI dispatcher handles the child flag before starting Tauri.
//! Interactive account login uses the isolated Tauri window in login.rs.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use tracing::{info, warn};
use webview2_com::{
    take_pwstr, LaunchingExternalUriSchemeEventHandler,
    Microsoft::Web::WebView2::Win32::ICoreWebView2_18,
};
use windows_core_webview::Interface;
use wry::{NewWindowResponse, WebContext, WebViewBuilder, WebViewExtWindows};

/// CLI flag for the "Open browser as <account>" child mode.
/// Invoked as: `rm_tauri.exe --browse-as <profile_dir> <label> [url]`, with the
/// cookie written to the child's standard input.
pub const BROWSE_AS_FLAG: &str = "--browse-as";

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
/// Upper bound on the cookie read from the parent.
const MAX_HANDOFF_BYTES: u64 = 16 * 1024;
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
// "Open browser as" — fire-and-forget child window pre-loaded with an
// account's cookie. Unlike the login flow there's no value to return: the
// parent spawns it detached and the user closes the window when done.
// ---------------------------------------------------------------------------

/// Parent-side: spawn a detached child window logged in as the given cookie,
/// optionally at a destination URL. The cookie is handed over through the
/// child's standard input so it never touches the disk or the command line.
/// `label` is the username (or anon tag) shown in the window title.
pub fn spawn_browse_as_to(
    profile_dir: PathBuf,
    cookie: String,
    label: String,
    destination_url: Option<String>,
) -> Result<(), String> {
    std::fs::create_dir_all(&profile_dir).map_err(|e| format!("create profile dir: {e}"))?;

    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    info!("browse_as parent: spawning child {}", exe.display());
    let mut child = std::process::Command::new(&exe)
        .arg(BROWSE_AS_FLAG)
        .arg(&profile_dir)
        .arg(&label)
        .args(destination_url)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .map_err(|e| format!("spawn child: {e}"))?;
    // dropping the pipe after writing tells the child the value is complete
    let sent = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(cookie.as_bytes()).is_ok());
    if !sent {
        let _ = child.kill();
        return Err("The browser window could not receive the account session".into());
    }
    Ok(())
}

/// Entry point for the browse-as child. Returns an exit code for `std::process::exit`.
pub fn run_browse_as_child(
    profile_dir: PathBuf,
    label: String,
    destination_url: Option<String>,
) -> i32 {
    let result = read_cookie_handoff(std::io::stdin().lock())
        .and_then(|cookie| run_browse_as_inner(profile_dir, cookie, label, destination_url));
    match result {
        Ok(()) => 0,
        Err(e) => {
            warn!("browse_as child: {e}");
            1
        }
    }
}

fn read_cookie_handoff(source: impl Read) -> Result<String, String> {
    let mut value = String::new();
    source
        .take(MAX_HANDOFF_BYTES + 1)
        .read_to_string(&mut value)
        .map_err(|_| "cookie hand-off could not be read")?;
    let value = value.trim();
    if value.len() as u64 > MAX_HANDOFF_BYTES || !valid_cookie_value(value) {
        return Err("invalid cookie hand-off".into());
    }
    Ok(value.to_owned())
}

/// Delete plaintext hand-off files that earlier versions could leave behind
/// when a child process stopped early.
pub fn remove_handoff_leftovers(data_dir: &Path) {
    let profiles = std::fs::read_dir(data_dir.join("webview_browse_as"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("cookie.in"));
    let logins = ["webview_profile", "tauri_login_profile"]
        .map(|name| data_dir.join(name).join("cookie.out"));
    for path in profiles.chain(logins) {
        if let Err(error) = std::fs::remove_file(path) {
            if error.kind() != std::io::ErrorKind::NotFound {
                warn!("a leftover sign-in hand-off file could not be removed");
            }
        }
    }
}

fn run_browse_as_inner(
    profile_dir: PathBuf,
    cookie_value: String,
    label: String,
    destination_url: Option<String>,
) -> Result<(), String> {
    info!("browse_as child: start, profile={}", profile_dir.display());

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
                let mut uri = windows_core_webview::PWSTR::null();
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
    fn cookie_handoff_rejects_empty_oversized_and_unsafe_values() {
        assert_eq!(
            read_cookie_handoff(&b"synthetic-cookie\n"[..]).unwrap(),
            "synthetic-cookie"
        );
        let oversized = vec![b'a'; MAX_HANDOFF_BYTES as usize + 1];
        for input in [&b""[..], &b"synthetic; path=/"[..], &oversized[..]] {
            assert!(read_cookie_handoff(input).is_err());
        }
    }

    #[test]
    fn leftover_handoff_files_are_removed() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let files = [
            directory
                .join("webview_browse_as")
                .join("1")
                .join("cookie.in"),
            directory.join("webview_profile").join("cookie.out"),
        ];
        for file in &files {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"synthetic").unwrap();
        }
        remove_handoff_leftovers(&directory);
        assert!(files.iter().all(|file| !file.exists()));
        std::fs::remove_dir_all(directory).unwrap();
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
