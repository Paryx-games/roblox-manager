//! version details shown on the Info settings page and copied into issue reports.
//! nothing here may carry a path, user name, account identifier or secret.

use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    pub windows_version: Option<String>,
    pub webview_version: Option<String>,
    pub roblox_version: Option<String>,
    pub launch_handler: Option<&'static str>,
    pub account_count: usize,
    pub debug_build: bool,
    pub uptime_seconds: u64,
    pub interface_failures: usize,
    pub last_crash: Option<crate::crash::CrashRecord>,
}

pub fn collect(account_count: usize) -> Diagnostics {
    let command = launch_command();
    let launcher = command.as_deref().and_then(command_executable);
    let roblox_version = launcher.and_then(version_folder).or_else(|| {
        ram_core::process::find_roblox_player()
            .as_deref()
            .and_then(Path::to_str)
            .and_then(version_folder)
    });
    Diagnostics {
        windows_version: windows_version(),
        webview_version: tauri::webview_version().ok(),
        roblox_version,
        launch_handler: command
            .as_deref()
            .map(|_| launcher.map_or("Other", handler_name)),
        account_count,
        debug_build: cfg!(debug_assertions),
        uptime_seconds: crate::crash::uptime_seconds(),
        interface_failures: crate::crash::interface_failures(),
        last_crash: crate::crash::last(),
    }
}

/// the executable in a registered `"C:\...\app.exe" %1` style command.
fn command_executable(command: &str) -> Option<&str> {
    let command = command.trim();
    match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next(),
        None => command.split_whitespace().next(),
    }
    .filter(|path| !path.is_empty())
}

/// only known names are reported, so a custom file name never leaves the machine.
fn handler_name(executable: &str) -> &'static str {
    let name = executable.rsplit(['\\', '/']).next().unwrap_or_default();
    [
        ("RobloxPlayerBeta.exe", "Roblox"),
        ("RobloxPlayerLauncher.exe", "Roblox"),
        ("Bloxstrap.exe", "Bloxstrap"),
        ("Fishstrap.exe", "Fishstrap"),
    ]
    .into_iter()
    .find(|(file, _)| name.eq_ignore_ascii_case(file))
    .map_or("Other", |(_, label)| label)
}

/// the `version-<hex>` folder holding the player, never the path around it.
fn version_folder(executable: &str) -> Option<String> {
    let folder = executable.rsplit(['\\', '/']).nth(1)?;
    let id = folder.strip_prefix("version-")?;
    (!id.is_empty() && id.len() <= 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| folder.to_string())
}

fn describe_windows(build: &str, revision: Option<u32>, release: Option<&str>) -> Option<String> {
    let number: u32 = build.parse().ok()?;
    // windows 11 still reports itself as 10 and is told apart by build number
    let name = if number >= 22_000 { 11 } else { 10 };
    let release = release
        .filter(|value| value.len() <= 8 && value.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map(|value| format!(" {value}"))
        .unwrap_or_default();
    let revision = revision
        .map(|value| format!(".{value}"))
        .unwrap_or_default();
    Some(format!(
        "Windows {name}{release} (build {number}{revision})"
    ))
}

#[cfg(windows)]
fn windows_version() -> Option<String> {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()?;
    let build: String = key.get_value("CurrentBuild").ok()?;
    let release: Option<String> = key.get_value("DisplayVersion").ok();
    describe_windows(&build, key.get_value("UBR").ok(), release.as_deref())
}

#[cfg(windows)]
fn launch_command() -> Option<String> {
    use winreg::{enums::HKEY_CLASSES_ROOT, RegKey};
    RegKey::predef(HKEY_CLASSES_ROOT)
        .open_subkey(r"roblox-player\shell\open\command")
        .and_then(|key| key.get_value(""))
        .ok()
}

#[cfg(not(windows))]
fn windows_version() -> Option<String> {
    None
}

#[cfg(not(windows))]
fn launch_command() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_version_folder_leaves_a_player_path() {
        let command = r#""C:\Users\synthetic\AppData\Local\Roblox\Versions\version-0a1b2c\RobloxPlayerBeta.exe" %1"#;
        let executable = command_executable(command).unwrap();
        assert_eq!(
            version_folder(executable).as_deref(),
            Some("version-0a1b2c")
        );
        assert_eq!(handler_name(executable), "Roblox");
    }

    #[test]
    fn unexpected_folders_and_launchers_are_not_echoed() {
        let executable = command_executable(r"D:\synthetic\version-secret name\custom.exe %1");
        assert_eq!(executable, Some(r"D:\synthetic\version-secret"));
        assert_eq!(version_folder(r"D:\synthetic\version-not hex\x.exe"), None);
        assert_eq!(version_folder(r"D:\synthetic\x.exe"), None);
        assert_eq!(handler_name(r"D:\synthetic\private-name.exe"), "Other");
        assert_eq!(command_executable("  "), None);
    }

    #[test]
    fn windows_builds_are_named_and_untrusted_values_dropped() {
        assert_eq!(
            describe_windows("22631", Some(4037), Some("23H2")).as_deref(),
            Some("Windows 11 23H2 (build 22631.4037)")
        );
        assert_eq!(
            describe_windows("19045", None, Some("bad value!")).as_deref(),
            Some("Windows 10 (build 19045)")
        );
        assert_eq!(describe_windows("unknown", None, None), None);
    }
}
