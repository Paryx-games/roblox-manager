use std::io;

/// Added to the registered command so RM can tell that Windows started it.
pub const STARTUP_FLAG: &str = "--startup";
/// Set for a restart asked for from inside RM, which must come back visible.
pub const RESTARTED_ENV: &str = "RM_RESTARTED";

pub fn starts_hidden(launched_by_windows: bool, restarted: bool, start_minimised: bool) -> bool {
    launched_by_windows && !restarted && start_minimised
}

/// Entries written by older versions carry no flag.
fn registers(command: &str, exe: &str) -> bool {
    let command = command.trim();
    command
        .strip_suffix(STARTUP_FLAG)
        .unwrap_or(command)
        .trim_end()
        .trim_matches('"')
        .eq_ignore_ascii_case(exe)
}

/// Rewrite this copy's existing entry so it carries the current arguments.
pub fn refresh() -> io::Result<()> {
    if is_enabled()? {
        set_enabled(true)?;
    }
    Ok(())
}

#[cfg(windows)]
pub fn set_enabled(enabled: bool) -> io::Result<()> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    let current_exe = std::env::current_exe()?;
    let (run_key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey_with_flags(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        KEY_SET_VALUE,
    )?;

    if enabled {
        let command = format!("\"{}\" {STARTUP_FLAG}", current_exe.display());
        run_key.set_value("RobloxManager", &command)
    } else {
        match run_key.delete_value("RobloxManager") {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }
}

#[cfg(windows)]
pub fn is_enabled() -> io::Result<bool> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;

    let exe = std::env::current_exe()?;
    let root = RegKey::predef(HKEY_CURRENT_USER);
    let run_key = match root.open_subkey_with_flags(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        KEY_READ,
    ) {
        Ok(key) => key,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    match run_key.get_value::<String, _>("RobloxManager") {
        Ok(command) => Ok(registers(&command, &exe.display().to_string())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(not(windows))]
pub fn set_enabled(_enabled: bool) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Windows startup is only available on Windows",
    ))
}

#[cfg(not(windows))]
pub fn is_enabled() -> io::Result<bool> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Windows startup is only available on Windows",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_and_new_startup_entries_are_both_recognised() {
        let exe = r"C:\Apps\RM\roblox-manager.exe";
        assert!(registers(&format!("\"{exe}\""), exe));
        assert!(registers(&format!("\"{exe}\" {STARTUP_FLAG}"), exe));
        assert!(!registers(
            r#""C:\Other\roblox-manager.exe" --startup"#,
            exe
        ));
    }

    #[test]
    fn only_a_windows_start_with_the_setting_on_is_hidden() {
        assert!(starts_hidden(true, false, true));
        assert!(!starts_hidden(false, false, true));
        assert!(!starts_hidden(true, true, true));
        assert!(!starts_hidden(true, false, false));
    }
}
