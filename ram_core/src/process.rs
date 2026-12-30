//! Windows process management — game launching, singleton objects, instance tracking.
//!
//! # Multi-instance strategy
//!
//! RM reserves `ROBLOX_singletonMutex` and the legacy `ROBLOX_singletonEvent`
//! name in its own process. The legacy name can refer to a mutex or an event.
//! Existing events are opened without changing their state. RM never closes
//! handles inside Roblox processes.
//!
//! **This technique interacts with Hyperion (Byfron) and carries ban risk.**
//! It is gated behind `AppConfig::multi_instance_enabled` (default: off).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use tracing::{debug, info, warn};

use crate::error::CoreError;
use crate::instances::{classify_cmdline, LiveClient};
use crate::models::PrivacyCleanupOptions;

// ---------------------------------------------------------------------------
// Privacy — clear Roblox cookie tracking file
// ---------------------------------------------------------------------------

struct PrivacyBackupEntry {
    original: PathBuf,
    backup: PathBuf,
}

/// Transactional filesystem cleanup for one privacy-protected launch.
///
/// The selected state is moved out of the way before launch. Dropping this
/// guard restores it, while [`PrivacyCleanup::commit`] removes the backup
/// after a successful launch.
pub struct PrivacyCleanup {
    entries: Vec<PrivacyBackupEntry>,
    backup_root: Option<PathBuf>,
    committed: bool,
    skipped: bool,
}

const BACKUP_PREFIX: &str = "RM-privacy-";
/// Marks a backup as waiting to be deleted rather than restored.
const DISCARD_MARKER: &str = ".discard";

impl PrivacyCleanup {
    /// Permanently remove the temporary backup after a successful launch.
    pub fn commit(mut self) -> Result<(), CoreError> {
        self.committed = true;
        if let Some(root) = &self.backup_root {
            std::fs::write(root.join(DISCARD_MARKER), [])
                .and_then(|()| discard_backup(root))
                .map_err(backup_removal_error)?;
        }
        Ok(())
    }
}

// the message never carries the backup path, which holds the Windows user name
fn backup_removal_error(error: std::io::Error) -> CoreError {
    CoreError::Process(format!(
        "Privacy cleanup could not delete its temporary backup: {error}. Close anything using \
         Roblox files and use Clean now again."
    ))
}

/// Delete one marked backup. The marker goes last, so a failure part way through
/// leaves the backup findable by a later run.
fn discard_backup(root: &std::path::Path) -> std::io::Result<()> {
    for item in std::fs::read_dir(root)? {
        let item = item?;
        if item.file_name() != DISCARD_MARKER {
            remove_privacy_path(&item.path())?;
        }
    }
    std::fs::remove_file(root.join(DISCARD_MARKER))?;
    std::fs::remove_dir(root)
}

/// Finish deleting backups that an earlier cleanup could not remove. Backups
/// without the marker may still be needed for a restore and are left alone.
fn discard_leftover_backups(parent: &std::path::Path) -> std::io::Result<()> {
    for item in std::fs::read_dir(parent)? {
        let Ok(item) = item else { continue };
        let ours = item
            .file_name()
            .to_string_lossy()
            .starts_with(BACKUP_PREFIX);
        if ours
            && item.file_type().is_ok_and(|kind| kind.is_dir())
            && item.path().join(DISCARD_MARKER).is_file()
        {
            discard_backup(&item.path())?;
        }
    }
    Ok(())
}

impl Drop for PrivacyCleanup {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        for entry in self.entries.iter().rev() {
            if entry.original.exists() {
                let _ = remove_privacy_path(&entry.original);
            }
            if entry.backup.exists() {
                if let Err(error) = std::fs::rename(&entry.backup, &entry.original) {
                    warn!(
                        path = %entry.original.display(),
                        %error,
                        "Could not restore privacy backup"
                    );
                }
            }
        }
        if let Some(root) = &self.backup_root {
            let _ = std::fs::remove_dir(root);
        }
    }
}

/// Decide whether a launch should skip privacy cleanup instead of aborting.
///
/// The cleanup step cannot safely mutate state while a Roblox client is active,
/// but a launch that already started should not fail just because another client
/// remains in the process list. In that case we skip the cleanup for the current
/// launch and continue, rather than leaving the batch half-complete.
pub fn should_skip_privacy_cleanup(options: PrivacyCleanupOptions, roblox_running: bool) -> bool {
    !options.is_empty() && roblox_running
}

/// Move selected Roblox user state into a temporary backup before launching.
///
/// Cleanup is skipped while any Roblox process is running because the client can
/// recreate or overwrite the state during the transaction. The launch itself is
/// still allowed to proceed without the privacy cleanup for that account.
pub fn prepare_privacy_cleanup(
    options: PrivacyCleanupOptions,
) -> Result<PrivacyCleanup, CoreError> {
    if options.is_empty() {
        return Ok(PrivacyCleanup {
            entries: Vec::new(),
            backup_root: None,
            committed: false,
            skipped: false,
        });
    }
    if should_skip_privacy_cleanup(options, is_roblox_running()) {
        warn!(
            "Privacy cleanup skipped while a Roblox client is running; continuing launch without cleanup"
        );
        return Ok(PrivacyCleanup {
            entries: Vec::new(),
            backup_root: None,
            committed: false,
            skipped: true,
        });
    }

    let local_app_data = std::env::var("LOCALAPPDATA").map_err(|_| {
        CoreError::Process("LOCALAPPDATA is not set; cannot clean Roblox state".into())
    })?;
    let roblox_root = PathBuf::from(local_app_data).join("Roblox");
    let mut targets = Vec::new();
    if options.full_profile {
        targets.extend([
            roblox_root.join("LocalStorage"),
            roblox_root.join("logs"),
            roblox_root.join("Downloads"),
            roblox_root.join("ClientSettings"),
        ]);
    } else if options.local_storage {
        targets.push(roblox_root.join("LocalStorage"));
    } else if options.cookies {
        targets.push(roblox_root.join("LocalStorage").join("RobloxCookies.dat"));
    }

    let backup_root = std::env::temp_dir().join(format!("{BACKUP_PREFIX}{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&backup_root).map_err(|error| {
        CoreError::Process(format!(
            "could not create the privacy backup directory: {error}"
        ))
    })?;
    let mut cleanup = PrivacyCleanup {
        entries: Vec::new(),
        backup_root: Some(backup_root.clone()),
        committed: false,
        skipped: false,
    };
    for (index, original) in targets.into_iter().enumerate() {
        if !original.exists() {
            continue;
        }
        let backup = backup_root.join(format!("item-{index}"));
        if let Err(error) = std::fs::rename(&original, &backup) {
            return Err(CoreError::Process(blocked_cleanup_reason(
                &roblox_root,
                &original,
                &error,
                is_roblox_studio_running(),
            )));
        }
        cleanup
            .entries
            .push(PrivacyBackupEntry { original, backup });
    }
    Ok(cleanup)
}

/// Why one item could not be moved. The path is relative to `%LOCALAPPDATA%` so
/// the message never carries the Windows user name.
fn blocked_cleanup_reason(
    roblox_root: &std::path::Path,
    original: &std::path::Path,
    error: &std::io::Error,
    studio_running: bool,
) -> String {
    let relative = original.strip_prefix(roblox_root).unwrap_or(original);
    let mut reason = format!(
        "Could not move %LOCALAPPDATA%\\Roblox\\{} out of the way: {error}.",
        relative.display()
    );
    // Windows codes: 5 access denied, 32 and 33 in use, 17 different drive
    reason.push_str(match error.raw_os_error() {
        Some(5 | 32 | 33) if studio_running => {
            " Roblox Studio is running and keeps files open there. Close Studio and try again."
        }
        Some(5 | 32 | 33) => {
            " Another program is using it. Close anything that has it open and try again."
        }
        Some(17) => " The temporary folder is on a different drive from the Roblox folder.",
        _ => "",
    });
    reason
}

/// Whether Roblox Studio is open. It shares `%LOCALAPPDATA%\Roblox` with the
/// player and holds files there.
fn is_roblox_studio_running() -> bool {
    new_sysinfo_system().is_ok_and(|mut system| {
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        system
            .processes()
            .values()
            .any(|process| process.name().to_string_lossy() == "RobloxStudioBeta.exe")
    })
}

/// Clean the selected state straight away and delete it for good. Unlike the
/// cleanup before a launch, this never skips silently.
pub fn clean_privacy_now(options: PrivacyCleanupOptions) -> Result<(), CoreError> {
    require_manual_cleanup_allowed(options, is_roblox_running())?;
    discard_leftover_backups(&std::env::temp_dir()).map_err(backup_removal_error)?;
    finish_manual_cleanup(prepare_privacy_cleanup(options)?)
}

/// Roblox can start between the check above and the cleanup, which then skips.
fn finish_manual_cleanup(cleanup: PrivacyCleanup) -> Result<(), CoreError> {
    if cleanup.skipped {
        return Err(roblox_running_error());
    }
    cleanup.commit()
}

fn roblox_running_error() -> CoreError {
    CoreError::Process(
        "Roblox is running. Close every Roblox client, including tray clients, and try again."
            .into(),
    )
}

fn require_manual_cleanup_allowed(
    options: PrivacyCleanupOptions,
    roblox_running: bool,
) -> Result<(), CoreError> {
    if options.is_empty() {
        return Err(CoreError::Process(
            "Turn on privacy cleanup, choose what to clean and save first.".into(),
        ));
    }
    if roblox_running {
        return Err(roblox_running_error());
    }
    Ok(())
}

fn remove_privacy_path(path: &std::path::Path) -> std::io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

#[cfg(windows)]
const SHOW_WINDOW_EVENT: &str = "Local\\RobloxManager-show-window";

/// Let a later copy of RM ask this hidden one to show itself. The listener lasts
/// as long as the process.
#[cfg(windows)]
pub fn listen_for_show_requests(on_request: impl Fn() + Send + 'static) -> Result<(), CoreError> {
    listen_on(SHOW_WINDOW_EVENT, on_request)
}

/// Ask a hidden copy of RM to show its window. False when there is none.
#[cfg(windows)]
pub fn request_hidden_instance() -> bool {
    signal(SHOW_WINDOW_EVENT)
}

#[cfg(windows)]
fn listen_on(name: &str, on_request: impl Fn() + Send + 'static) -> Result<(), CoreError> {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};

    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide.as_ptr()) };
    if event.is_null() {
        return Err(CoreError::Process(
            "Could not listen for a request to show RM".into(),
        ));
    }
    // a raw handle cannot cross threads, its address can. The guard closes it
    // even when the thread never starts, so no unheard event is left behind
    struct Event(usize);
    impl Drop for Event {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0 as windows_sys::Win32::Foundation::HANDLE) };
        }
    }
    let event = Event(event as usize);
    std::thread::Builder::new()
        .name("rm-show-requests".into())
        .spawn(move || {
            let handle = &event;
            let handle = handle.0 as windows_sys::Win32::Foundation::HANDLE;
            while unsafe { WaitForSingleObject(handle, INFINITE) } == WAIT_OBJECT_0 {
                on_request();
            }
        })
        .map(|_| ())
        .map_err(|_| CoreError::Process("Could not listen for a request to show RM".into()))
}

#[cfg(windows)]
fn signal(name: &str) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let event = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, wide.as_ptr()) };
    if event.is_null() {
        return false;
    }
    unsafe {
        // this process was just opened by the user, so it may pass focus on
        AllowSetForegroundWindow(ASFW_ANY);
        let signalled = SetEvent(event) != 0;
        CloseHandle(event);
        signalled
    }
}

/// Empty the clipboard without reading or retaining its contents.
#[cfg(windows)]
pub fn clear_clipboard() -> Result<(), CoreError> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard};
    let cleared = clear_clipboard_with(
        || unsafe { OpenClipboard(std::ptr::null_mut()) != 0 },
        || unsafe { EmptyClipboard() != 0 },
        || unsafe {
            CloseClipboard();
        },
    );
    if cleared {
        Ok(())
    } else {
        Err(CoreError::Process("Clipboard could not be cleared".into()))
    }
}

#[cfg(any(windows, test))]
fn clear_clipboard_with(
    open: impl FnOnce() -> bool,
    empty: impl FnOnce() -> bool,
    close: impl FnOnce(),
) -> bool {
    if !open() {
        return false;
    }
    let result = empty();
    close();
    result
}

/// Rotate the active hardware adapter, with elevation and adapter recovery on failure.
/// Only call after explicit manual action or the saved automatic-rotation opt-in.
pub fn rotate_mac_address(preserve_oui: bool, alternate_oui: &str) -> Result<(), CoreError> {
    #[cfg(not(windows))]
    {
        let _ = (preserve_oui, alternate_oui);
        Err(CoreError::Process(
            "MAC address rotation is only supported on Windows".into(),
        ))
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let suffix = rand::random::<[u8; 3]>();
        let script = mac_rotation_script(preserve_oui, alternate_oui, suffix)?;
        let wrapper = elevated_mac_script(&script);
        let executable = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .ok_or_else(|| CoreError::Process("Windows PowerShell unavailable".into()))?
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let status = std::process::Command::new(executable)
            .args(["-NoProfile", "-NonInteractive", "-Command", &wrapper])
            .creation_flags(0x08000000)
            .status()
            .map_err(|_| CoreError::Process("MAC rotation could not be started".into()))?;
        if !status.success() {
            return Err(CoreError::Process(
                "MAC rotation failed or elevation was cancelled; check adapter support".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(any(windows, test))]
fn elevated_mac_script(script: &str) -> String {
    let escaped_script = script.replace('\'', "''");
    format!(
            "$ErrorActionPreference = 'Stop'; \
             try {{ \
               $principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent()); \
               if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {{ & {{ {script} }} }} \
               else {{ \
                 $rotationProcess = Start-Process -FilePath \"$env:SystemRoot\\System32\\WindowsPowerShell\\v1.0\\powershell.exe\" \
                   -Verb RunAs -Wait -PassThru \
                   -ArgumentList @('-NoProfile', '-NonInteractive', '-Command', '\"{escaped_script}\"'); \
                 exit $rotationProcess.ExitCode; \
               }} \
             }} catch {{ exit 1 }}"
    )
}

#[cfg(any(windows, test))]
fn mac_rotation_script(
    preserve_oui: bool,
    alternate_oui: &str,
    suffix: [u8; 3],
) -> Result<String, CoreError> {
    let normalized: String = alternate_oui
        .chars()
        .filter(|ch| *ch != ':' && *ch != '-')
        .collect();
    if normalized.len() != 6 || !normalized.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(CoreError::Process("Invalid alternate MAC OUI".into()));
    }
    let oui = if preserve_oui {
        "$current.Replace('-', '').Replace(':', '').Substring(0, 6) -replace '(..)(..)(..)', '$1-$2-$3'".to_string()
    } else {
        format!(
            "'{}-{}-{}'",
            &normalized[0..2],
            &normalized[2..4],
            &normalized[4..6]
        )
    };
    Ok(format!(
        "$ErrorActionPreference = 'Stop'; \
         $adapter = Get-NetAdapter | Where-Object {{ $_.Status -eq 'Up' -and $_.HardwareInterface }} | Sort-Object ifIndex | Select-Object -First 1; \
         if ($null -eq $adapter) {{ throw 'No active hardware adapter' }}; \
         if (Get-Process -Name RobloxPlayerBeta -ErrorAction SilentlyContinue) {{ throw 'Close Roblox first' }}; \
         $current = if ($adapter.PermanentAddress) {{ $adapter.PermanentAddress }} else {{ $adapter.MacAddress }}; \
         $oui = {oui}; \
         $newAddress = $oui + '-{:02X}-{:02X}-{:02X}'; \
         try {{ \
           Disable-NetAdapter -Name $adapter.Name -Confirm:$false; \
           Set-NetAdapter -Name $adapter.Name -MacAddress $newAddress -NoRestart -Confirm:$false; \
         }} finally {{ Enable-NetAdapter -Name $adapter.Name -Confirm:$false }}; \
         for ($attempt = 0; $attempt -lt 100; $attempt++) {{ \
           $updated = Get-NetAdapter -Name $adapter.Name; \
           if ($updated.Status -eq 'Up' -and $updated.MacAddress.Replace('-', '').Replace(':', '') -eq $newAddress.Replace('-', '')) {{ return }}; \
           Start-Sleep -Milliseconds 300; \
         }}; throw 'Adapter did not confirm the new address'",
        suffix[0], suffix[1], suffix[2]
    ))
}

// ---------------------------------------------------------------------------
// Game launch via URI scheme
// ---------------------------------------------------------------------------

/// The last `launchtime` this process handed out.
///
/// `launchtime` is the whole basis of [`crate::instances`] attribution: it is
/// stamped into the launch URI, reaches the spawned client's command line, and
/// is looked up there. That only works if it is unique, and the obvious source
/// (`Utc::now().timestamp_millis()`) is not: two launches in the same
/// millisecond collide, and a bulk launch fires them back to back.
static LAST_LAUNCHTIME: AtomicI64 = AtomicI64::new(0);

/// Mint a `launchtime` that no other launch in this process will ever reuse.
///
/// Normally the wall clock in milliseconds. When the clock has not advanced
/// since the last call (or has gone backwards over an NTP correction) it
/// returns one past the previous value instead of a duplicate. Uniqueness is
/// guaranteed outright rather than merely likely, because a collision would
/// silently attribute one account's client to another.
///
/// Call this immediately before [`launch_game`] and register the mapping with
/// [`crate::instances::InstanceRegistry::note_launch`] before the launch goes
/// out, so a sweep landing in between cannot see the client first.
pub fn next_launchtime() -> i64 {
    let now = chrono::Utc::now().timestamp_millis();
    // `try_update` retries its compare-exchange internally, so two threads
    // racing here still come away with different numbers. The closure never
    // returns `None`, so the `Result` cannot actually be `Err`.
    let previous = LAST_LAUNCHTIME
        .try_update(Ordering::SeqCst, Ordering::SeqCst, |last| {
            Some(if now > last { now } else { last + 1 })
        })
        .unwrap_or(now);
    if now > previous {
        now
    } else {
        previous + 1
    }
}

/// Assemble the `placelauncherurl` query for one launch.
///
/// Three shapes, each mirroring one that has been observed working rather than
/// assembled from first principles:
///
/// * **`RequestGameJob`** when a job ID is given. This is what the Roblox web
///   client itself emits when you join a specific server, down to the
///   `joinAttemptId` and the `www.roblox.com` host. RM used to send
///   `RequestGame` with a `gameId` bolted on, a form that appears nowhere in
///   any captured launch and was never verified to place the client in the
///   requested server at all.
/// * **`RequestPrivateGame`** for private servers, unchanged.
/// * **`RequestGame`** for a plain place launch, unchanged. This is the form
///   RM has always sent and the one every captured RM launch used.
fn place_launcher_query(
    place_id: u64,
    job_id: Option<&str>,
    link_code: Option<&str>,
    access_code: Option<&str>,
    data: Option<&str>,
) -> String {
    let browser_tracker_id: u64 = rand::random::<u64>() % 1_000_000_000;

    // A specific server, and not a private one: the web client's job-join form.
    if let (Some(jid), None) = (job_id, link_code) {
        let join_attempt = uuid::Uuid::new_v4();
        let mut query = format!(
            "https%3A%2F%2Fwww.roblox.com%2Fgame%2FPlaceLauncher.ashx\
             %3Frequest%3DRequestGameJob\
             %26browserTrackerId%3D{browser_tracker_id}\
             %26placeId%3D{place_id}\
             %26gameId%3D{jid}\
             %26joinAttemptId%3D{join_attempt}"
        );
        append_launch_data(&mut query, data);
        return query;
    }

    let request_type = if link_code.is_some() {
        "RequestPrivateGame"
    } else {
        "RequestGame"
    };
    let mut query = format!(
        "https%3A%2F%2Fassetgame.roblox.com%2Fgame%2FPlaceLauncher.ashx\
         %3Frequest%3D{request_type}\
         %26browserTrackerId%3D{browser_tracker_id}\
         %26placeId%3D{place_id}\
         %26isPlayTogetherGame%3Dfalse"
    );
    if let Some(jid) = job_id {
        // Only reachable alongside a link code, where the private-server
        // request already names the server and the job ID is supplementary.
        query.push_str(&format!("%26gameId%3D{jid}"));
    }
    if let Some(ac) = access_code {
        query.push_str(&format!("%26accessCode%3D{ac}"));
    } else if let Some(code) = link_code {
        // Fallback: use linkCode as accessCode for old-format URLs.
        query.push_str(&format!("%26accessCode%3D{code}"));
    }
    if let Some(lc) = link_code {
        query.push_str(&format!("%26linkCode%3D{lc}"));
    }
    append_launch_data(&mut query, data);
    query
}

/// Reject server identifiers that could change the structure of the launch URI.
/// The error never repeats a value, since the codes are private.
pub fn validate_launch_identifiers(
    job_id: Option<&str>,
    link_code: Option<&str>,
    access_code: Option<&str>,
) -> Result<(), CoreError> {
    let is_safe = [job_id, link_code, access_code]
        .into_iter()
        .flatten()
        .all(|value| {
            value.len() <= 512
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        });
    if is_safe {
        Ok(())
    } else {
        Err(CoreError::Process(
            "The job ID or private server code contains unsupported characters".into(),
        ))
    }
}

fn append_launch_data(query: &mut String, data: Option<&str>) {
    if let Some(value) = data.map(str::trim).filter(|value| !value.is_empty()) {
        let value = value.strip_prefix('?').unwrap_or(value);
        query.push_str("%26data%3D");
        // `+` separates launch URI fields and whitespace splits arguments, so
        // neither may reach the URI literally. Existing percent escapes stay.
        for character in value.chars() {
            match character {
                '+' => query.push_str("%2B"),
                character if character.is_ascii_whitespace() || character.is_ascii_control() => {
                    query.push_str(&format!("%{:02X}", u32::from(character)));
                }
                character => query.push(character),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RobloxResourceLimits {
    pub cpu_percent: Option<u32>,
    pub memory_limit_mb: Option<u64>,
}

impl RobloxResourceLimits {
    /// Limits to put on a client as it starts. A throttle is applied here because
    /// RM still holds the new process's full handle; RAM has no throttle.
    pub fn for_launch(config: &crate::models::AppConfig) -> Self {
        Self {
            cpu_percent: config
                .roblox_cpu_limit_percent
                .filter(|percent| (1..100).contains(percent))
                .filter(|_| {
                    config.roblox_cpu_limit_action == crate::models::CpuLimitAction::Throttle
                }),
            memory_limit_mb: None,
        }
    }

    pub fn is_enabled(self) -> bool {
        self.cpu_percent.is_some() || self.memory_limit_mb.is_some()
    }

    pub fn validate(self) -> Result<(), &'static str> {
        self.validate_with_memory_limit(system_memory_limit_mb())
    }

    pub fn validate_with_memory_limit(
        self,
        max_memory_mb: Option<u64>,
    ) -> Result<(), &'static str> {
        if self
            .cpu_percent
            .is_some_and(|percent| !(1..100).contains(&percent))
        {
            return Err("The Roblox CPU cap must be between 1 and 99 percent");
        }
        if let Some(megabytes) = self.memory_limit_mb {
            let max_memory_mb =
                max_memory_mb.ok_or("The system memory limit could not be determined")?;
            validate_memory_limit(megabytes, max_memory_mb)?;
        }
        Ok(())
    }
}

#[cfg(windows)]
pub struct RobloxResourceMonitor {
    system: Option<sysinfo::System>,
}

#[cfg(windows)]
fn process_ids_to_refresh(
    cached: impl IntoIterator<Item = sysinfo::Pid>,
    pids: &[u32],
) -> Vec<sysinfo::Pid> {
    cached
        .into_iter()
        .chain(pids.iter().copied().map(sysinfo::Pid::from_u32))
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(windows)]
impl Default for RobloxResourceMonitor {
    fn default() -> Self {
        let system = match new_sysinfo_system() {
            Ok(mut system) => {
                system.refresh_cpu_all();
                Some(system)
            }
            Err(error) => {
                warn!(error = %error, "Roblox resource monitoring could not initialize");
                None
            }
        };
        Self { system }
    }
}

#[cfg(windows)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RobloxProcessUsage {
    pub cpu_percent: u32,
    pub memory_mb: u64,
}

fn normalize_cpu_usage(cpu_usage: f32, logical_cpu_count: usize) -> u32 {
    (cpu_usage / logical_cpu_count.max(1) as f32)
        .round()
        .clamp(0.0, 100.0) as u32
}

fn process_memory_megabytes(memory_bytes: u64) -> u64 {
    memory_bytes / (1024 * 1024)
}

#[cfg(windows)]
impl RobloxResourceMonitor {
    pub fn sample(&mut self, pids: &[u32]) -> std::collections::HashMap<u32, RobloxProcessUsage> {
        let Some(system) = self.system.as_mut() else {
            return std::collections::HashMap::new();
        };
        let process_ids = process_ids_to_refresh(system.processes().keys().copied(), pids);
        system.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::Some(&process_ids),
            true,
            sysinfo::ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory(),
        );
        let logical_cpu_count = system.cpus().len().max(1);
        pids.iter()
            .filter_map(|pid| {
                let process = system.process(sysinfo::Pid::from_u32(*pid))?;
                Some((
                    *pid,
                    RobloxProcessUsage {
                        cpu_percent: normalize_cpu_usage(process.cpu_usage(), logical_cpu_count),
                        memory_mb: process_memory_megabytes(process.memory()),
                    },
                ))
            })
            .collect()
    }
}

const MIN_MEMORY_LIMIT_MB: u64 = 1024;

/// Return the installed physical memory in whole MiB for the settings limit.
pub fn system_memory_limit_mb() -> Option<u64> {
    let mut system = match new_sysinfo_system() {
        Ok(system) => system,
        Err(error) => {
            warn!(error = %error, "System memory information is unavailable");
            return None;
        }
    };
    system.refresh_memory();
    let megabytes = system.total_memory() / (1024 * 1024);
    (megabytes > 0).then_some(megabytes)
}

fn validate_memory_limit(megabytes: u64, max_memory_mb: u64) -> Result<(), &'static str> {
    if megabytes < MIN_MEMORY_LIMIT_MB || megabytes > max_memory_mb {
        return Err(
            "The Roblox memory cap must be between 1024 MB and the installed system memory",
        );
    }
    Ok(())
}

fn job_cpu_rate(percent: u32) -> Option<u32> {
    (1..100).contains(&percent).then(|| percent * 100)
}

fn matches_expected_launchtime(cmdline: &str, expected_launchtime: i64) -> bool {
    crate::instances::parse_launchtime(cmdline) == Some(expected_launchtime)
}

#[cfg(windows)]
fn cpu_throttle_process_access() -> u32 {
    use windows_sys::Win32::System::Threading::{
        PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE, PROCESS_VM_READ,
    };

    PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA | PROCESS_TERMINATE | PROCESS_VM_READ
}

fn job_memory_limit_bytes(megabytes: u64, max_memory_mb: u64) -> Option<usize> {
    validate_memory_limit(megabytes, max_memory_mb).ok()?;
    megabytes
        .checked_mul(1024 * 1024)
        .and_then(|bytes| usize::try_from(bytes).ok())
}

#[cfg(windows)]
fn apply_job_limits(child: &std::process::Child, limits: RobloxResourceLimits) -> Result<(), ()> {
    use std::mem::{size_of, zeroed};
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectCpuRateControlInformation,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_CPU_RATE_CONTROL_INFORMATION, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
        JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP, JOB_OBJECT_LIMIT_JOB_MEMORY,
    };

    let cpu_rate = match limits.cpu_percent {
        Some(percent) => Some(job_cpu_rate(percent).ok_or(())?),
        None => None,
    };
    let memory_limit = match limits.memory_limit_mb {
        Some(megabytes) => {
            let max_memory_mb = system_memory_limit_mb().ok_or(())?;
            Some(job_memory_limit_bytes(megabytes, max_memory_mb).ok_or(())?)
        }
        None => None,
    };
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(());
    }

    let mut success = true;
    if let Some(memory_limit) = memory_limit {
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_JOB_MEMORY;
        info.JobMemoryLimit = memory_limit;
        success = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        } != 0;
    }

    if success {
        if let Some(cpu_rate) = cpu_rate {
            let info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
                ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE
                    | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
                Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 { CpuRate: cpu_rate },
            };
            success = unsafe {
                SetInformationJobObject(
                    job,
                    JobObjectCpuRateControlInformation,
                    (&info as *const JOBOBJECT_CPU_RATE_CONTROL_INFORMATION).cast(),
                    size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
                )
            } != 0;
        }
    }

    if success {
        success = unsafe { AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE) } != 0;
    }
    success = unsafe { CloseHandle(job) } != 0 && success;
    if success {
        Ok(())
    } else {
        Err(())
    }
}

fn spawn_player_command(
    mut command: std::process::Command,
    limits: RobloxResourceLimits,
) -> Result<(), CoreError> {
    limits
        .validate()
        .map_err(|message| CoreError::Process(message.to_owned()))?;
    #[cfg(not(windows))]
    if limits.is_enabled() {
        return Err(CoreError::Process(
            "Roblox resource limits are only supported on Windows".into(),
        ));
    }

    let mut child = command
        .spawn()
        .map_err(|_| CoreError::Process("Roblox player could not be started".into()))?;
    #[cfg(windows)]
    if limits.is_enabled() && apply_job_limits(&child, limits).is_err() {
        let termination_error = match child.kill() {
            Ok(()) => child.wait().err(),
            Err(error) => match child.try_wait() {
                Ok(Some(_)) => None,
                Ok(None) => Some(error),
                Err(wait_error) => Some(wait_error),
            },
        };
        if let Some(error) = termination_error {
            return Err(CoreError::Process(format!(
                "Roblox resource limits could not be applied, and RM could not confirm the client stopped: {error}"
            )));
        }
        return Err(CoreError::Process(
            "Roblox resource limits could not be applied; the client was stopped".into(),
        ));
    }
    Ok(())
}

#[cfg(windows)]
pub struct CpuThrottleJob(usize);

#[cfg(windows)]
impl Drop for CpuThrottleJob {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
        unsafe {
            CloseHandle(self.0 as HANDLE);
        }
    }
}

#[cfg(windows)]
fn verify_roblox_launch(
    handle: windows_sys::Win32::Foundation::HANDLE,
    pid: u32,
    expected_launchtime: i64,
) -> Result<(), CoreError> {
    use windows_sys::Win32::System::Threading::QueryFullProcessImageNameW;

    let mut buffer = [0u16; 260];
    let mut length = buffer.len() as u32;
    if unsafe { QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut length) } == 0 {
        return Err(CoreError::Process(format!(
            "Could not identify PID {pid}. No action was taken."
        )));
    }
    let image = String::from_utf16_lossy(&buffer[..length as usize]);
    if !image
        .rsplit(['\\', '/'])
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case(ROBLOX_PLAYER_EXE))
    {
        return Err(CoreError::Process(format!(
            "PID {pid} is not a Roblox client any more. No action was taken."
        )));
    }
    let Some(cmdline) = (unsafe { read_cmdline_from_handle(handle) }) else {
        return Err(CoreError::Process(format!(
            "Could not read PID {pid} to confirm its RM launch. No action was taken."
        )));
    };
    if matches_expected_launchtime(&cmdline, expected_launchtime) {
        Ok(())
    } else {
        Err(CoreError::Process(format!(
            "PID {pid} no longer matches its recorded RM launch. No action was taken."
        )))
    }
}

/// Put a running process under a hard CPU cap, measured across all cores.
#[cfg(windows)]
fn cap_process_cpu(
    process: windows_sys::Win32::Foundation::HANDLE,
    cpu_rate: u32,
) -> Result<CpuThrottleJob, CoreError> {
    use std::mem::size_of;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectCpuRateControlInformation,
        SetInformationJobObject, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION,
        JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
        JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
    };

    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(CoreError::Process(
            "Windows could not create a CPU throttle for the Roblox client.".into(),
        ));
    }
    let job = CpuThrottleJob(job as usize);
    let information = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
        ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
        Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 { CpuRate: cpu_rate },
    };
    let applied = unsafe {
        SetInformationJobObject(
            job.0 as _,
            JobObjectCpuRateControlInformation,
            (&information as *const JOBOBJECT_CPU_RATE_CONTROL_INFORMATION).cast(),
            size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
        ) != 0
            && AssignProcessToJobObject(job.0 as _, process) != 0
    };
    if applied {
        Ok(job)
    } else {
        Err(CoreError::Process(
            "Windows could not apply CPU throttling to the Roblox client.".into(),
        ))
    }
}

#[cfg(windows)]
pub fn throttle_verified_instance(
    pid: u32,
    expected_launchtime: i64,
    cpu_percent: u32,
) -> Result<CpuThrottleJob, CoreError> {
    use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
    use windows_sys::Win32::System::Threading::OpenProcess;

    let cpu_rate = job_cpu_rate(cpu_percent).ok_or_else(|| {
        CoreError::Process("The Roblox CPU throttle must be between 1 and 99 percent".into())
    })?;
    let process = unsafe { OpenProcess(cpu_throttle_process_access(), FALSE, pid) };
    if process.is_null() {
        return Err(CoreError::Process(format!(
            "Could not open PID {pid} to apply CPU throttling."
        )));
    }

    let result = verify_roblox_launch(process, pid, expected_launchtime)
        .and_then(|()| cap_process_cpu(process, cpu_rate));
    unsafe {
        CloseHandle(process);
    }
    result
}

#[cfg(not(windows))]
pub fn throttle_verified_instance(
    _pid: u32,
    _expected_launchtime: i64,
    _cpu_percent: u32,
) -> Result<(), CoreError> {
    Err(CoreError::Process(
        "CPU throttling is only supported on Windows".into(),
    ))
}

/// Build the `roblox-player://` URI and pass it directly to the Roblox player.
///
/// `ticket` — the rbx-authentication-ticket from [`crate::auth::RobloxClient`].
/// `place_id` — numeric Roblox place ID.
/// `job_id` — optional server Job ID for joining a specific server.
/// `link_code` — optional private server link code.
/// `access_code` — optional UUID access code for private servers.
/// `data` — optional launch data query, with an optional leading `?`.
/// `launchtime` — the attribution token, from [`next_launchtime`].
///
/// `launchtime` is taken rather than minted here on purpose. The caller has to
/// register it against the account *before* the client can exist, and the only
/// way to guarantee that ordering is for the caller to hold the number first.
/// Returning it from this function would leave a window between the spawn and
/// the registration in which a sweep could see the client and fall back to
/// guessing at a process RM already knows the answer for.
pub fn launch_game(
    ticket: &str,
    place_id: u64,
    job_id: Option<&str>,
    link_code: Option<&str>,
    access_code: Option<&str>,
    data: Option<&str>,
    launchtime: i64,
    player_path: Option<&std::path::Path>,
) -> Result<(), CoreError> {
    launch_game_with_args(
        ticket,
        place_id,
        job_id,
        link_code,
        access_code,
        data,
        launchtime,
        player_path,
        &[],
    )
}

/// Launch with already parsed arguments, without a shell.
#[allow(clippy::too_many_arguments)]
pub fn launch_game_with_args(
    ticket: &str,
    place_id: u64,
    job_id: Option<&str>,
    link_code: Option<&str>,
    access_code: Option<&str>,
    data: Option<&str>,
    launchtime: i64,
    player_path: Option<&std::path::Path>,
    args: &[String],
) -> Result<(), CoreError> {
    launch_game_with_limits(
        ticket,
        place_id,
        job_id,
        link_code,
        access_code,
        data,
        launchtime,
        player_path,
        args,
        RobloxResourceLimits::default(),
    )
}

/// Launch with parsed arguments and per-client Windows resource limits.
#[allow(clippy::too_many_arguments)]
pub fn launch_game_with_limits(
    ticket: &str,
    place_id: u64,
    job_id: Option<&str>,
    link_code: Option<&str>,
    access_code: Option<&str>,
    data: Option<&str>,
    launchtime: i64,
    player_path: Option<&std::path::Path>,
    args: &[String],
    limits: RobloxResourceLimits,
) -> Result<(), CoreError> {
    validate_launch_identifiers(job_id, link_code, access_code)?;
    let query = place_launcher_query(place_id, job_id, link_code, access_code, data);
    let uri = format!(
        "roblox-player:1+launchmode:play\
         +gameinfo:{ticket}\
         +launchtime:{launchtime}\
         +placelauncherurl:{query}"
    );

    info!("Launching game - place {place_id} (launchtime {launchtime})");
    // Never the raw URI: `gameinfo:` carries a live Roblox authentication
    // ticket, and this line runs under `RUST_LOG=debug` straight into rm.log,
    // which users paste into bug reports. The redacted form still shows how the
    // URI was assembled, which is the only reason to log it.
    debug!("URI: {}", crate::redact::scrub(&uri));

    let executable = resolve_player_executable(player_path)?;
    open_player(&uri, &executable, args, limits)?;
    Ok(())
}

fn home_player_command(
    ticket: &str,
    launchtime: i64,
    executable: &std::path::Path,
    args: &[String],
) -> std::process::Command {
    let mut command = std::process::Command::new(executable);
    command
        .args([
            "--app",
            "-a",
            "https://www.roblox.com/Login/Negotiate.ashx",
            "-t",
        ])
        .arg(ticket)
        .arg(format!("--launchtime={launchtime}"))
        .args(args);
    command
}

/// Open the installed client's home screen using an account authentication ticket.
pub fn launch_home_with_args(
    ticket: &str,
    launchtime: i64,
    player_path: Option<&std::path::Path>,
    args: &[String],
) -> Result<(), CoreError> {
    launch_home_with_limits(
        ticket,
        launchtime,
        player_path,
        args,
        RobloxResourceLimits::default(),
    )
}

/// Open the Roblox home screen with per-client Windows resource limits.
pub fn launch_home_with_limits(
    ticket: &str,
    launchtime: i64,
    player_path: Option<&std::path::Path>,
    args: &[String],
    limits: RobloxResourceLimits,
) -> Result<(), CoreError> {
    let executable = resolve_player_executable(player_path)?;
    info!("Opening Roblox home screen");
    spawn_player_command(
        home_player_command(ticket, launchtime, &executable, args),
        limits,
    )
}

pub fn resolve_player_executable(
    player_path: Option<&std::path::Path>,
) -> Result<PathBuf, CoreError> {
    let path = player_path
        .map(PathBuf::from)
        .or_else(find_roblox_player)
        .ok_or_else(|| CoreError::Process("RobloxPlayerBeta.exe was not found".into()))?;
    let executable = if path.is_dir() {
        path.join(ROBLOX_PLAYER_EXE)
    } else {
        path
    };
    if !executable.is_file()
        || !executable.file_name().is_some_and(|name| {
            name.to_string_lossy()
                .eq_ignore_ascii_case(ROBLOX_PLAYER_EXE)
        })
    {
        return Err(CoreError::Process(
            "Choose an existing RobloxPlayerBeta.exe".into(),
        ));
    }
    Ok(executable)
}

fn open_player(
    uri: &str,
    executable: &std::path::Path,
    args: &[String],
    limits: RobloxResourceLimits,
) -> Result<(), CoreError> {
    spawn_player_command(player_command(uri, executable, args), limits)
}

fn player_command(
    uri: &str,
    executable: &std::path::Path,
    args: &[String],
) -> std::process::Command {
    let mut command = std::process::Command::new(executable);
    command.arg(uri).args(args);
    command
}

// ---------------------------------------------------------------------------
// Roblox player path discovery
// ---------------------------------------------------------------------------

/// Attempt to locate the Roblox player executable.
pub fn find_roblox_player() -> Option<PathBuf> {
    // Standard install location under LocalAppData
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let versions_dir = PathBuf::from(&local).join("Roblox").join("Versions");
        if versions_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&versions_dir) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join("RobloxPlayerBeta.exe");
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Process tracking
// ---------------------------------------------------------------------------

/// Image name of the Roblox client process. The bootstrapper and the installer
/// have other names; only this one is an actual game client.
pub const ROBLOX_PLAYER_EXE: &str = "RobloxPlayerBeta.exe";

fn new_sysinfo_system() -> Result<sysinfo::System, CoreError> {
    sysinfo::System::new()
        .map_err(|_| CoreError::Process("System process information is unavailable".into()))
}

fn query_roblox_pids() -> Result<std::collections::HashSet<u32>, CoreError> {
    let mut sys = new_sysinfo_system()?;
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    Ok(sys
        .processes()
        .values()
        .filter(|process| process.name().to_string_lossy() == ROBLOX_PLAYER_EXE)
        .map(|process| process.pid().as_u32())
        .collect())
}

fn process_query_indicates_roblox_running(
    pids: Result<std::collections::HashSet<u32>, CoreError>,
) -> bool {
    match pids {
        Ok(pids) => !pids.is_empty(),
        Err(_) => true,
    }
}

/// PIDs of every running Roblox client.
///
/// The single source of truth for "what is running": [`is_roblox_running`],
/// [`roblox_instance_count`] and [`crate::instances`] all read from this, so
/// they cannot disagree about the same moment.
pub fn roblox_pids() -> std::collections::HashSet<u32> {
    match query_roblox_pids() {
        Ok(pids) => pids,
        Err(error) => {
            warn!(error = %error, "Roblox process enumeration failed");
            std::collections::HashSet::new()
        }
    }
}

/// Check if any `RobloxPlayerBeta.exe` is currently running.
pub fn is_roblox_running() -> bool {
    let pids = query_roblox_pids();
    if let Err(error) = &pids {
        warn!(error = %error, "Could not confirm whether Roblox is running");
    }
    process_query_indicates_roblox_running(pids)
}

/// Enumerates live Roblox clients and reads each one's `launchtime`, keeping
/// what it learns so the same process is not read twice.
///
/// Reading a command line means `OpenProcess` + `NtQueryInformationProcess` +
/// three `ReadProcessMemory` calls per client. Cheap once, wasteful every two
/// seconds forever, so a successful answer is cached.
///
/// # Keying
///
/// Entries are keyed on `(pid, start_time)`, never the PID alone. Windows
/// recycles PIDs, and a cache hit on a recycled PID would report the *previous*
/// process's account. A changed start time is therefore a different process and
/// gets read afresh.
///
/// `start_time` comes from `sysinfo`, which on Windows reads it via
/// `GetProcessTimes`. It was checked against a live Hyperion-protected client
/// on the target machine and reports a correct creation time even though the
/// same `sysinfo` process entry returns an *empty* command line, which is why
/// the command line itself goes through the native PEB walk instead. There was
/// no need to call `GetProcessTimes` directly.
///
/// Its resolution is one second, so in principle a process that started, died,
/// and had its PID reissued all inside the same second could hit a stale entry.
/// The consequence would be one wrong `launchtime` for one client, corrected on
/// the next sweep after that process exits.
#[derive(Debug, Default)]
pub struct LaunchTokenCache {
    /// Only *successful* reads live here. A read that failed is retried on the
    /// next sweep: a client's PEB is not always readable the instant it
    /// appears, and caching that failure would strand the client on the
    /// inferred path for its whole lifetime.
    resolved: HashMap<(u32, u64), crate::instances::LaunchToken>,
}

impl LaunchTokenCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every running Roblox client, with whatever is known about who launched
    /// it.
    pub fn scan(&mut self) -> Vec<LiveClient> {
        self.try_scan().unwrap_or_default()
    }

    /// Like `scan`, but `None` when the process list could not be read, so a
    /// failed scan is never mistaken for every client having exited.
    pub fn try_scan(&mut self) -> Option<Vec<LiveClient>> {
        let mut sys = match new_sysinfo_system() {
            Ok(sys) => sys,
            Err(error) => {
                warn!(error = %error, "Roblox process scan is unavailable");
                return None;
            }
        };
        let updated = sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        if !process_list_was_read(updated) {
            warn!("Roblox process scan could not list the running processes");
            return None;
        }

        let mut clients = Vec::new();
        for process in sys.processes().values() {
            if process.name().to_string_lossy() != ROBLOX_PLAYER_EXE {
                continue;
            }
            let pid = process.pid().as_u32();
            let key = (pid, process.start_time());
            let token = match self.resolved.get(&key) {
                Some(known) => *known,
                None => {
                    // Never `sysinfo`'s own `cmd()`: it comes back empty for
                    // every Roblox client (Hyperion), verified on the target
                    // machine. Straight to the PEB walk.
                    let token = classify_cmdline(native_get_cmdline(pid).as_deref());
                    if token != crate::instances::LaunchToken::Unreadable {
                        self.resolved.insert(key, token);
                    }
                    token
                }
            };
            clients.push(LiveClient {
                pid,
                start_time: key.1,
                token,
            });
        }

        // Drop anything that is no longer running, or the map grows for the
        // life of the session.
        let live: std::collections::HashSet<(u32, u64)> =
            clients.iter().map(|c| (c.pid, c.start_time)).collect();
        self.resolved.retain(|key, _| live.contains(key));

        Some(clients)
    }
}

/// `sysinfo` reports a failed snapshot of the system as zero processes
/// refreshed, which looks the same as a machine with no Roblox client. A
/// running machine always has processes, so zero means the list was not read.
fn process_list_was_read(updated: usize) -> bool {
    updated > 0
}

/// Count how many Roblox player instances are running.
pub fn roblox_instance_count() -> usize {
    roblox_pids().len()
}

/// A handle held on a running client so its exit code can be read afterwards.
#[cfg(windows)]
pub struct ExitWatch(isize);

#[cfg(windows)]
impl ExitWatch {
    fn open(pid: u32) -> Option<Self> {
        use windows_sys::Win32::Foundation::FALSE;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
        };

        let handle =
            unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, FALSE, pid) };
        (!handle.is_null()).then_some(Self(handle as isize))
    }

    /// `None` while the process is still running or if Windows will not say.
    pub fn exit_code(&self) -> Option<u32> {
        use windows_sys::Win32::System::Threading::GetExitCodeProcess;
        const STILL_ACTIVE: u32 = 259;

        let mut code = 0;
        let read = unsafe { GetExitCodeProcess(self.0 as _, &mut code) } != 0;
        (read && code != STILL_ACTIVE).then_some(code)
    }

    /// How long the process ran, from Windows' own start and exit times. `None`
    /// while it is still running, so uptime never includes RM's delay in noticing.
    pub fn lifetime(&self) -> Option<std::time::Duration> {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::GetProcessTimes;

        let zero = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
        let read = unsafe {
            GetProcessTimes(
                self.0 as _,
                &mut created,
                &mut exited,
                &mut kernel,
                &mut user,
            )
        } != 0;
        let ticks =
            |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        // 100ns ticks; a zero exit time means it has not exited
        (read && ticks(exited) >= ticks(created) && ticks(exited) != 0).then(|| {
            std::time::Duration::from_nanos((ticks(exited) - ticks(created)).saturating_mul(100))
        })
    }
}

#[cfg(windows)]
impl Drop for ExitWatch {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0 as _) };
    }
}

/// Watch a client only after proving it is the launch RM thinks it is.
#[cfg(windows)]
pub fn watch_roblox_exit(pid: u32, expected_launchtime: i64) -> Option<ExitWatch> {
    let watch = ExitWatch::open(pid)?;
    verify_roblox_launch(watch.0 as _, pid, expected_launchtime).ok()?;
    Some(watch)
}

#[cfg(not(windows))]
pub struct ExitWatch;

#[cfg(not(windows))]
impl ExitWatch {
    pub fn exit_code(&self) -> Option<u32> {
        None
    }

    pub fn lifetime(&self) -> Option<std::time::Duration> {
        None
    }
}

#[cfg(not(windows))]
pub fn watch_roblox_exit(_pid: u32, _expected_launchtime: i64) -> Option<ExitWatch> {
    None
}

/// Kill all running Roblox player instances.
pub fn kill_all_roblox() -> Result<usize, CoreError> {
    let mut sys = new_sysinfo_system()?;
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let pids: Vec<_> = sys
        .processes()
        .iter()
        .filter(|(_, p)| p.name().to_string_lossy() == "RobloxPlayerBeta.exe")
        .map(|(pid, _)| *pid)
        .collect();
    let count = pids.len();
    let mut termination_requests = 0;
    let mut termination_request_failures = 0;
    for pid in &pids {
        if let Some(process) = sys.process(*pid) {
            let requested = process.kill();
            if requested {
                termination_requests += 1;
            } else {
                termination_request_failures += 1;
            }
            debug!(
                pid = pid.as_u32(),
                termination_requested = requested,
                "Roblox process termination request"
            );
        }
    }
    info!(
        processes_found = count,
        termination_requests,
        termination_request_failures,
        "Roblox process termination requests completed"
    );
    Ok(count)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceReleaseMultiInstanceReport {
    pub roblox_processes_stopped: usize,
    pub singleton_held: bool,
}

/// Stop Roblox player processes, including tray clients, then verify the
/// singleton can be acquired. With `keep_singleton` RM holds it afterwards, so
/// a client started elsewhere (a browser launch, say) cannot take it before RM
/// does; otherwise RM-owned handles are released. Other applications' processes
/// and handles are untouched.
#[cfg(windows)]
pub fn force_release_multi_instance(
    keep_singleton: bool,
) -> Result<ForceReleaseMultiInstanceReport, CoreError> {
    const TERMINATION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
    const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

    let started = std::time::Instant::now();
    info!(
        process_id = std::process::id(),
        "Force singleton cleanup started"
    );
    let processes_found = kill_all_roblox()?;
    loop {
        let pids = query_roblox_pids()?;
        if pids.is_empty() {
            info!(
                process_id = std::process::id(),
                processes_found,
                elapsed_ms = started.elapsed().as_millis(),
                "Roblox processes have exited; checking singleton availability"
            );
            // releasing first makes the acquire below a real availability probe;
            // when keeping, an already held singleton needs no probe at all
            if !keep_singleton {
                release_multi_instance()?;
            }
            if let Err(error) = enable_multi_instance() {
                warn!(
                    process_id = std::process::id(),
                    elapsed_ms = started.elapsed().as_millis(),
                    error = %error,
                    "Singleton remained unavailable after Roblox processes exited"
                );
                return Err(CoreError::Process(format!(
                    "Roblox processes were stopped, but a singleton object is still owned by another process and RM cannot acquire it: {error}"
                )));
            }
            if !keep_singleton {
                release_multi_instance()?;
            }
            info!(
                process_id = std::process::id(),
                processes_found,
                singleton_held = keep_singleton,
                elapsed_ms = started.elapsed().as_millis(),
                "Force singleton cleanup completed"
            );
            return Ok(ForceReleaseMultiInstanceReport {
                roblox_processes_stopped: processes_found,
                singleton_held: keep_singleton,
            });
        }
        if started.elapsed() >= TERMINATION_TIMEOUT {
            return Err(CoreError::Process(format!(
                "Could not stop {} Roblox player process(es); close them manually and retry",
                pids.len()
            )));
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

#[cfg(not(windows))]
pub fn force_release_multi_instance(
    _keep_singleton: bool,
) -> Result<ForceReleaseMultiInstanceReport, CoreError> {
    Err(CoreError::Process(
        "multi-instance is only supported on Windows".into(),
    ))
}

fn is_tray_client(p: &sysinfo::Process) -> bool {
    // Log the *answer*, never the command line. A Roblox client's command line
    // contains the full launch URI, and that carries a live `gameinfo:`
    // authentication ticket. This runs at INFO for anyone with multi-instance or
    // kill-background enabled, so the old `info!("native cmdline: {cmdline:?}")`
    // here put 1,593 tickets into one user's log file before it was caught. The
    // scrubbing writer in `ram_ui` does redact them on the way to disk, but the
    // only line worth writing is whether the flag was there. Anything that
    // genuinely needs a command line in a log must pass it through
    // `crate::redact::scrub` first.
    let args: Vec<String> = p
        .cmd()
        .iter()
        .map(|a| a.to_string_lossy().to_string())
        .collect();
    if !args.is_empty() {
        // sysinfo could read the command line, so check directly
        let tray = args.iter().any(|a| a.contains("--launch-to-tray"));
        return tray;
    }
    // sysinfo returned an empty cmd, which is what it does for every Roblox
    // client. Fall back to reading the PEB directly.
    match native_get_cmdline(p.pid().as_u32()) {
        Some(cmdline) => cmdline.contains("--launch-to-tray"),
        None => false,
    }
}

/// Written by the player once a place has loaded far enough to be played.
const IN_GAME_MARKER: &str = "setStage: (stage:UGCGame)";
/// Both the launch time and the marker appear early in a player log.
const MAX_PLAYER_LOG_BYTES: u64 = 4 * 1024 * 1024;

/// Whether the client started with this `launchtime` has reported being in a
/// game. Log contents are only searched, never kept or logged.
pub fn client_joined_game(launchtime: i64) -> bool {
    std::env::var_os("LOCALAPPDATA").is_some_and(|local| {
        logs_show_joined_game(
            &PathBuf::from(local).join("Roblox").join("logs"),
            launchtime,
        )
    })
}

fn logs_show_joined_game(directory: &std::path::Path, launchtime: i64) -> bool {
    use std::io::Read;

    let Ok(millis) = u64::try_from(launchtime) else {
        return false;
    };
    // skip logs that were last written before this launch existed
    let earliest =
        std::time::UNIX_EPOCH + std::time::Duration::from_millis(millis.saturating_sub(60_000));
    let token = launchtime.to_string();
    let Ok(entries) = std::fs::read_dir(directory) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.contains("Player") || !name.ends_with(".log") {
            return false;
        }
        if !entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified >= earliest)
        {
            return false;
        }
        let mut data = Vec::new();
        std::fs::File::open(entry.path())
            .and_then(|file| file.take(MAX_PLAYER_LOG_BYTES).read_to_end(&mut data))
            .is_ok()
            && log_shows_joined_game(&String::from_utf8_lossy(&data), &token)
    })
}

fn log_shows_joined_game(log: &str, token: &str) -> bool {
    let digit = |c: char| c.is_ascii_digit();
    log.match_indices(token).any(|(at, _)| {
        let after = &log[at + token.len()..];
        !log[..at].ends_with(digit) && !after.starts_with(digit) && after.contains(IN_GAME_MARKER)
    })
}

/// True while any Roblox client other than a background tray process is running.
/// A client that cannot be inspected counts, as does a failed process scan.
pub fn has_roblox_game_client() -> bool {
    let Ok(mut sys) = new_sysinfo_system() else {
        return true;
    };
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .filter(|p| p.name().to_string_lossy() == ROBLOX_PLAYER_EXE)
        .any(|p| !is_tray_client(p))
}

/// Kill Roblox processes that were launched with `--launch-to-tray` (background
/// "always running" instances). These stack up with multi-instance and aren't
/// associated with an actual game session.
pub fn kill_tray_roblox() -> usize {
    let mut sys = match new_sysinfo_system() {
        Ok(sys) => sys,
        Err(error) => {
            warn!(error = %error, "Tray Roblox process scan is unavailable");
            return 0;
        }
    };
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut killed = 0usize;
    let roblox: Vec<_> = sys
        .processes()
        .iter()
        .filter(|(_, p)| p.name().to_string_lossy() == "RobloxPlayerBeta.exe")
        .collect();
    // Every 10 seconds for the whole session when the feature is on, so DEBUG.
    // At INFO this alone was a meaningful share of a 3.7 MB log file.
    debug!(
        "kill_tray_roblox: found {} Roblox process(es)",
        roblox.len()
    );
    let targets: Vec<_> = roblox
        .iter()
        .filter(|(_, p)| {
            let tray = is_tray_client(p);
            debug!("  PID {} - launch-to-tray: {tray}", p.pid());
            tray
        })
        .map(|(pid, p)| (*pid, p.pid()))
        .collect();
    for (pid, sysinfo_pid) in &targets {
        if let Some(process) = sys.process(**pid) {
            if process.kill() {
                info!("  Killed PID {} via sysinfo", sysinfo_pid);
                killed += 1;
            } else {
                // sysinfo kill failed (protected / elevated process) — fall back
                // to taskkill which may succeed depending on UAC configuration.
                info!(
                    "  sysinfo kill failed for PID {}, trying taskkill /F",
                    sysinfo_pid
                );
                let raw: u32 = sysinfo_pid.as_u32();
                let res = std::process::Command::new("taskkill")
                    .args(["/F", "/PID", &raw.to_string()])
                    .output();
                match res {
                    Ok(o) if o.status.success() => {
                        info!("  taskkill succeeded for PID {}", sysinfo_pid);
                        killed += 1;
                    }
                    Ok(o) => {
                        info!(
                            "  taskkill failed for PID {}: {}",
                            sysinfo_pid,
                            String::from_utf8_lossy(&o.stderr).trim()
                        );
                    }
                    Err(e) => {
                        info!("  taskkill spawn error for PID {}: {e}", sysinfo_pid);
                    }
                }
            }
        }
    }
    if killed > 0 {
        info!("Killed {killed} tray Roblox process(es)");
    }
    killed
}

/// Read a process's command line directly from its PEB via the Win32 API.
/// This is the same technique System Informer / Process Hacker uses:
///   OpenProcess → NtQueryInformationProcess(ProcessBasicInformation) → PEB
///   → RTL_USER_PROCESS_PARAMETERS → CommandLine (UNICODE_STRING)
///   all read via ReadProcessMemory.
///
/// Works without admin privileges for same-user processes.
#[cfg(windows)]
fn native_get_cmdline(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
    };

    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, FALSE, pid) };
    if handle.is_null() {
        debug!("  native_get_cmdline: OpenProcess failed for PID {pid}");
        return None;
    }
    let result = unsafe { read_cmdline_from_handle(handle) };
    unsafe { CloseHandle(handle) };
    result
}

/// The PEB walk itself, against a handle the caller already holds.
///
/// Split out from [`native_get_cmdline`] so that a caller about to *act* on a
/// process can check and act through one handle. A handle names one specific
/// process object for as long as it is open, so nothing can slip a recycled PID
/// in between the check and the kill. Re-opening by PID would leave exactly
/// that gap, which is the difference between a hint and a guarantee.
///
/// # Safety
///
/// `handle` must be a live process handle opened with at least
/// `PROCESS_QUERY_INFORMATION | PROCESS_VM_READ`.
#[cfg(windows)]
unsafe fn read_cmdline_from_handle(
    handle: windows_sys::Win32::Foundation::HANDLE,
) -> Option<String> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Foundation::{FALSE, HANDLE};
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;

    // NtQueryInformationProcess is not in windows-sys, so we load it from ntdll.
    #[repr(C)]
    struct ProcessBasicInformation {
        exit_status: usize,
        peb_base_address: usize,
        affinity_mask: usize,
        base_priority: i32,
        unique_process_id: usize,
        inherited_from_unique_process_id: usize,
    }

    type NtQueryInformationProcessFn = unsafe extern "system" fn(
        process_handle: HANDLE,
        process_information_class: u32,
        process_information: *mut std::ffi::c_void,
        process_information_length: u32,
        return_length: *mut u32,
    ) -> i32;

    // Locate NtQueryInformationProcess in ntdll.dll
    let ntdll = unsafe {
        windows_sys::Win32::System::LibraryLoader::GetModuleHandleA(c"ntdll.dll".as_ptr().cast())
    };
    if ntdll.is_null() {
        return None;
    }
    let fn_ptr = unsafe {
        windows_sys::Win32::System::LibraryLoader::GetProcAddress(
            ntdll,
            c"NtQueryInformationProcess".as_ptr().cast(),
        )
    };
    let nt_query: NtQueryInformationProcessFn = unsafe { std::mem::transmute(fn_ptr?) };

    (|| -> Option<String> {
        // Step 1: Get the PEB address via NtQueryInformationProcess
        let mut pbi: ProcessBasicInformation = unsafe { zeroed() };
        let status = unsafe {
            nt_query(
                handle,
                0, // ProcessBasicInformation
                &mut pbi as *mut _ as *mut std::ffi::c_void,
                size_of::<ProcessBasicInformation>() as u32,
                std::ptr::null_mut(),
            )
        };
        if status != 0 {
            debug!("  native_get_cmdline: NtQueryInformationProcess failed: 0x{status:08x}");
            return None;
        }

        // Step 2: Read the PEB to find ProcessParameters pointer.
        // PEB layout (64-bit): offset 0x20 = ProcessParameters pointer
        // PEB layout (32-bit): offset 0x10 = ProcessParameters pointer
        let params_ptr_offset = if size_of::<usize>() == 8 {
            0x20usize
        } else {
            0x10usize
        };
        let mut process_params_addr: usize = 0;
        let mut bytes_read: usize = 0;
        let ok = unsafe {
            ReadProcessMemory(
                handle,
                (pbi.peb_base_address + params_ptr_offset) as *const std::ffi::c_void,
                &mut process_params_addr as *mut _ as *mut std::ffi::c_void,
                size_of::<usize>(),
                &mut bytes_read,
            )
        };
        if ok == FALSE || bytes_read != size_of::<usize>() {
            debug!("  native_get_cmdline: ReadProcessMemory (PEB) failed");
            return None;
        }

        // Step 3: Read the CommandLine UNICODE_STRING from RTL_USER_PROCESS_PARAMETERS.
        // Offset to CommandLine: 0x70 on 64-bit, 0x40 on 32-bit
        let cmdline_offset = if size_of::<usize>() == 8 {
            0x70usize
        } else {
            0x40usize
        };

        // UNICODE_STRING: { Length: u16, MaximumLength: u16, padding(on 64-bit): u32, Buffer: *mut u16 }
        #[repr(C)]
        struct UnicodeString {
            length: u16, // in bytes
            maximum_length: u16,
            _padding: u32, // alignment padding on 64-bit
            buffer: usize, // pointer
        }

        let mut us: UnicodeString = unsafe { zeroed() };
        let us_size = if size_of::<usize>() == 8 {
            // On 64-bit, UNICODE_STRING is 16 bytes (2+2+4 padding + 8 ptr)
            16usize
        } else {
            // On 32-bit, UNICODE_STRING is 8 bytes (2+2+4 ptr)
            8usize
        };
        let ok = unsafe {
            ReadProcessMemory(
                handle,
                (process_params_addr + cmdline_offset) as *const std::ffi::c_void,
                &mut us as *mut _ as *mut std::ffi::c_void,
                us_size,
                &mut bytes_read,
            )
        };
        if ok == FALSE || bytes_read != us_size {
            debug!("  native_get_cmdline: ReadProcessMemory (UNICODE_STRING) failed");
            return None;
        }

        let char_count = us.length as usize / 2;
        if char_count == 0 || us.buffer == 0 {
            return None;
        }

        // Step 4: Read the actual command line string
        let mut buf = vec![0u16; char_count];
        let ok = unsafe {
            ReadProcessMemory(
                handle,
                us.buffer as *const std::ffi::c_void,
                buf.as_mut_ptr() as *mut std::ffi::c_void,
                us.length as usize,
                &mut bytes_read,
            )
        };
        if ok == FALSE {
            debug!("  native_get_cmdline: ReadProcessMemory (string data) failed");
            return None;
        }

        Some(String::from_utf16_lossy(&buf))
    })()
}

// ---------------------------------------------------------------------------
// Per-account actions — kill and focus one attributed client
// ---------------------------------------------------------------------------

/// Terminate one Roblox client, but only after proving it is still the client
/// RM attributed to this account.
///
/// The PID-to-account map is a hint. It is refreshed every couple of seconds,
/// which means there is always a window in which the process it names has
/// exited and Windows has handed the number to something else. Killing on the
/// strength of the map alone would eventually kill the wrong process, and the
/// wrong process could be anything on the machine.
///
/// So the map is not what authorises the kill. This is:
///
/// 1. Open the process once, for query, read, **and** terminate. Everything
///    below happens through that one handle, which pins the process object, so
///    there is no gap between deciding and acting.
/// 2. Confirm the image is really `RobloxPlayerBeta.exe`.
/// 3. Read the command line and confirm it carries `expected_launchtime`, the
///    token RM minted for this account's launch.
/// 4. Only then terminate.
///
/// Any failure returns an error naming what did not line up, and kills nothing.
/// Note that step 3 cannot pass for an [`crate::instances::Attribution::Inferred`]
/// mapping whose command line was never readable in the first place, which is
/// the intended outcome: RM does not kill on a guess.
#[cfg(windows)]
pub fn kill_verified_instance(pid: u32, expected_launchtime: i64) -> Result<(), CoreError> {
    use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, TerminateProcess, PROCESS_QUERY_INFORMATION, PROCESS_TERMINATE,
        PROCESS_VM_READ,
    };

    let handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_INFORMATION | PROCESS_VM_READ | PROCESS_TERMINATE,
            FALSE,
            pid,
        )
    };
    if handle.is_null() {
        return Err(CoreError::Process(format!(
            "Could not open PID {pid}. It has probably already exited."
        )));
    }

    // Everything from here runs through `handle`, so bail out via this closure
    // rather than returning directly: the handle has to be closed either way.
    let verdict = (|| -> Result<(), CoreError> {
        verify_roblox_launch(handle, pid, expected_launchtime)?;
        if unsafe { TerminateProcess(handle, 1) } == 0 {
            return Err(CoreError::Process(format!(
                "Windows refused to terminate PID {pid}."
            )));
        }
        Ok(())
    })();

    unsafe { CloseHandle(handle) };
    if verdict.is_ok() {
        info!("Killed verified Roblox client PID {pid}");
    }
    verdict
}

#[cfg(not(windows))]
pub fn kill_verified_instance(_pid: u32, _expected_launchtime: i64) -> Result<(), CoreError> {
    Err(CoreError::Process(
        "per-account kill is only supported on Windows".into(),
    ))
}

/// Every visible, titled top-level window belonging to one of `pids`.
///
/// Shared by focus and retitling so both agree on what "the client's window"
/// means. The visible-and-titled filter is the same one `arrange_roblox_windows`
/// uses, and it is what skips Roblox's invisible helper windows.
#[cfg(windows)]
fn windows_for_pids(
    pids: &std::collections::HashSet<u32>,
) -> Vec<(windows_sys::Win32::Foundation::HWND, u32)> {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, TRUE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
    };

    struct EnumState<'a> {
        pids: &'a std::collections::HashSet<u32>,
        found: Vec<(HWND, u32)>,
    }

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam as *mut EnumState);
        if IsWindowVisible(hwnd) == 0 {
            return TRUE;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if !state.pids.contains(&pid) {
            return TRUE;
        }
        if GetWindowTextLengthW(hwnd) > 0 {
            state.found.push((hwnd, pid));
        }
        TRUE
    }

    let mut state = EnumState {
        pids,
        found: Vec::new(),
    };
    unsafe {
        EnumWindows(Some(callback), &mut state as *mut EnumState as LPARAM);
    }
    state.found
}

/// Bring one client's window to the front.
///
/// `SetForegroundWindow` is not a request Windows always honours. It succeeds
/// when the calling process already owns the foreground window, which is the
/// case here because the user just clicked a menu item in RM, and that is why
/// this is called straight from the UI thread rather than queued to the backend.
/// If it is refused anyway, the fallback attaches RM's input queue to the
/// target's for the duration of the call, which is the standard way to borrow
/// the foreground right.
///
/// Returns false when the client has no visible window, or when Windows refused
/// both attempts. Callers should say so rather than pretending it worked.
#[cfg(windows)]
pub fn focus_instance(pid: u32) -> bool {
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic,
        SetForegroundWindow, ShowWindowAsync, SW_RESTORE,
    };

    let pids: std::collections::HashSet<u32> = std::iter::once(pid).collect();
    let Some(&(hwnd, _)) = windows_for_pids(&pids).first() else {
        debug!("focus_instance: PID {pid} has no visible window");
        return false;
    };

    unsafe {
        // A minimized window will not come forward on its own.
        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
        if SetForegroundWindow(hwnd) != 0 {
            return true;
        }

        // Refused. Borrow the foreground thread's input state and try again.
        let foreground = GetForegroundWindow();
        if foreground.is_null() {
            return false;
        }
        let target_thread = GetWindowThreadProcessId(foreground, std::ptr::null_mut());
        let our_thread = GetCurrentThreadId();
        if target_thread == 0 || target_thread == our_thread {
            return false;
        }
        AttachThreadInput(our_thread, target_thread, 1);
        BringWindowToTop(hwnd);
        let ok = SetForegroundWindow(hwnd) != 0;
        SetFocus(hwnd);
        AttachThreadInput(our_thread, target_thread, 0);
        ok
    }
}

#[cfg(not(windows))]
pub fn focus_instance(_pid: u32) -> bool {
    false
}

/// Retitle each client's window so tiled clients are tellable apart.
///
/// Roblox rewrites its own title as it loads (it starts as "Roblox" and becomes
/// the place name), so this is called again on every sweep. It is cheap to
/// repeat because it reads the current title first and only calls
/// `SetWindowTextW` when it actually differs, so the steady state is one
/// `GetWindowTextW` per client every couple of seconds and no writes at all.
/// That is what keeps "reapply on sweep" from being a busy loop.
///
/// Returns `(pid, title_that_was_there)` for every window actually rewritten,
/// so the caller can put the original back when the feature is turned off.
///
/// That return value is also how the caller keeps its idea of the original
/// *fresh*. Roblox rewrites its own title as it loads, so the first thing we
/// displace is usually the placeholder "Roblox" rather than the place name the
/// user would expect to see restored. Every later rewrite by Roblox shows up
/// here as another prior title, so a caller that keeps the most recent one ends
/// up holding Roblox's latest intent rather than whatever happened to be there
/// the first time we looked.
///
/// The caller decides what the titles say, which is deliberate: honouring
/// `anonymize_names` needs the account list, and a window title is readable by
/// every process on the machine and shows up in screenshots and screen shares.
#[cfg(windows)]
pub fn apply_instance_titles(titles: &[(u32, String)]) -> Vec<(u32, String)> {
    if titles.is_empty() {
        return Vec::new();
    }
    let wanted: HashMap<u32, &str> = titles
        .iter()
        .map(|(pid, title)| (*pid, title.as_str()))
        .collect();
    let pids: std::collections::HashSet<u32> = wanted.keys().copied().collect();

    let mut displaced = Vec::new();
    for (hwnd, pid) in windows_for_pids(&pids) {
        let Some(&want) = wanted.get(&pid) else {
            continue;
        };
        let current = window_title(hwnd);
        if current == want {
            continue;
        }
        // a title that timed out can still land later, so remember what it replaces
        set_window_title(hwnd, want);
        displaced.push((pid, current));
    }
    displaced
}

#[cfg(not(windows))]
pub fn apply_instance_titles(_titles: &[(u32, String)]) -> Vec<(u32, String)> {
    Vec::new()
}

/// Put back the titles RM displaced, for when the feature is switched off or
/// RM is closing. Best effort: a client that has since exited is skipped, and
/// so is one whose title no longer matches anything we know about.
///
/// Returns how many were restored.
#[cfg(windows)]
pub fn restore_instance_titles(originals: &[(u32, String)]) -> usize {
    if originals.is_empty() {
        return 0;
    }
    let wanted: HashMap<u32, &str> = originals
        .iter()
        .map(|(pid, title)| (*pid, title.as_str()))
        .collect();
    let pids: std::collections::HashSet<u32> = wanted.keys().copied().collect();

    let mut restored = 0usize;
    for (hwnd, pid) in windows_for_pids(&pids) {
        let Some(&want) = wanted.get(&pid) else {
            continue;
        };
        if window_title(hwnd) == want {
            continue;
        }
        if set_window_title(hwnd, want) {
            restored += 1;
        }
    }
    restored
}

#[cfg(not(windows))]
pub fn restore_instance_titles(_originals: &[(u32, String)]) -> usize {
    0
}

/// Set another window's title without waiting on a client that has stopped
/// handling messages, which `SetWindowTextW` would do for as long as it hangs.
#[cfg(windows)]
fn set_window_title(hwnd: windows_sys::Win32::Foundation::HWND, title: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_SETTEXT,
    };
    const TIMEOUT_MS: u32 = 500;
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let mut accepted = 0usize;
    let sent = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_SETTEXT,
            0,
            wide.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            TIMEOUT_MS,
            &mut accepted,
        )
    };
    sent != 0 && accepted != 0
}

/// Read one window's title.
#[cfg(windows)]
fn window_title(hwnd: windows_sys::Win32::Foundation::HWND) -> String {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    let mut buf = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

// ---------------------------------------------------------------------------
// Multi-instance singleton objects (Windows-only, opt-in)
// ---------------------------------------------------------------------------

/// Roblox's singleton lock names have changed across client versions. Some
/// builds create `ROBLOX_singletonMutex`, while others expose the legacy
/// `ROBLOX_singletonEvent` name. We need to claim both to reliably suppress the
/// single-instance gate.
#[cfg(windows)]
pub fn roblox_singleton_names() -> Vec<&'static str> {
    vec!["ROBLOX_singletonEvent", "ROBLOX_singletonMutex"]
}

/// Hold the Roblox singleton mutex in RM's own process so that Roblox cannot
/// acquire it exclusively. This allows multiple Roblox clients to coexist.
///
/// The original Roblox Account Manager uses the same technique: it creates
/// `ROBLOX_singletonMutex` before any Roblox client launches, pre-empting the
/// exclusive lock. Some Roblox builds also check the legacy
/// `ROBLOX_singletonEvent` object, so we reserve both names for the life of the
/// process. The legacy name may already refer to an event instead of a mutex;
/// in that case we retain a handle without signalling or resetting the event.
///
/// **This technique interacts with Hyperion (Byfron) and carries ban risk.**
/// It is gated behind `AppConfig::multi_instance_enabled` (default: off).
#[cfg(windows)]
mod multi_instance {
    use std::sync::{mpsc, Mutex};
    use tracing::{debug, info, warn};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, SetLastError, ERROR_ALREADY_EXISTS, ERROR_INVALID_HANDLE,
        HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::Threading::{
        CreateMutexW, OpenEventW, ReleaseMutex, WaitForSingleObject, SYNCHRONIZATION_SYNCHRONIZE,
    };

    use crate::error::CoreError;

    /// Keep the owning thread alive for the lifetime of the program.
    static HELD_OBJECTS: Mutex<Option<SingletonOwner>> = Mutex::new(None);

    // Mutex ownership must be released on the thread that acquired it.
    struct SingletonHandle(HANDLE, bool);

    impl Drop for SingletonHandle {
        fn drop(&mut self) {
            if self.1 {
                unsafe { ReleaseMutex(self.0) };
            }
            // rollback only releases our own references, never another process's handles
            unsafe { CloseHandle(self.0) };
        }
    }

    fn acquire_named_objects(
        held: &mut Option<Vec<SingletonHandle>>,
        names: &[(&str, bool)],
    ) -> Result<(), CoreError> {
        if held.is_some() {
            return Ok(());
        }
        let mut candidate = Vec::with_capacity(names.len());
        for &(name, allow_event) in names {
            let raw_name: Vec<u16> = format!("{name}\0").encode_utf16().collect();
            unsafe { SetLastError(0) };
            let mut handle = unsafe { CreateMutexW(std::ptr::null(), 1, raw_name.as_ptr()) };
            let mut error = unsafe { GetLastError() };
            let mut owns_mutex = !handle.is_null() && error != ERROR_ALREADY_EXISTS;
            let mutex_created = owns_mutex;
            let mut is_event = false;
            if handle.is_null() && allow_event && error == ERROR_INVALID_HANDLE {
                // the name is occupied by another object type; only accept an existing event
                handle = unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, raw_name.as_ptr()) };
                if handle.is_null() {
                    error = unsafe { GetLastError() };
                } else {
                    is_event = true;
                    debug!(
                        process_id = std::process::id(),
                        name, "Retained existing legacy Roblox singleton event"
                    );
                }
            }
            if handle.is_null() {
                warn!(
                    process_id = std::process::id(),
                    name,
                    windows_error = error,
                    "Could not acquire Roblox singleton object"
                );
                return Err(CoreError::Process(format!(
                    "failed to acquire Roblox singleton object {name} (Windows error {error}); close Roblox and retry"
                )));
            }
            let mut handle = SingletonHandle(handle, false);
            if !owns_mutex && !is_event {
                let wait = unsafe { WaitForSingleObject(handle.0, 0) };
                owns_mutex = matches!(wait, WAIT_OBJECT_0 | WAIT_ABANDONED);
                if !owns_mutex {
                    let reason = if wait == WAIT_TIMEOUT {
                        warn!(
                            process_id = std::process::id(),
                            name,
                            wait_result = "timeout",
                            "Roblox singleton mutex is owned by another thread or process"
                        );
                        "is already owned; close Roblox and other multi-instance tools, then retry"
                            .to_string()
                    } else {
                        let error = unsafe { GetLastError() };
                        warn!(
                            process_id = std::process::id(),
                            name,
                            wait_result = wait,
                            windows_error = error,
                            "Could not lock Roblox singleton mutex"
                        );
                        format!("could not be locked (Windows error {error})")
                    };
                    return Err(CoreError::Process(format!(
                        "Roblox singleton object {name} {reason}"
                    )));
                }
                debug!(
                    process_id = std::process::id(),
                    name,
                    wait_result = wait,
                    "Acquired existing Roblox singleton mutex"
                );
            }
            if mutex_created {
                debug!(
                    process_id = std::process::id(),
                    name, "Created and acquired Roblox singleton mutex"
                );
            }
            handle.1 = owns_mutex;
            candidate.push(handle);
        }
        *held = Some(candidate);
        Ok(())
    }

    struct SingletonOwner {
        stop: Option<mpsc::Sender<()>>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Drop for SingletonOwner {
        fn drop(&mut self) {
            self.stop.take();
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    fn acquire_owner(
        held: &mut Option<SingletonOwner>,
        names: &[(&str, bool)],
    ) -> Result<(), CoreError> {
        if held.is_some() {
            return Ok(());
        }
        let names: Vec<_> = names
            .iter()
            .map(|(name, event)| (name.to_string(), *event))
            .collect();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let (stop_tx, stop_rx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("roblox-singleton-owner".into())
            .spawn(move || {
                let names: Vec<_> = names
                    .iter()
                    .map(|(name, event)| (name.as_str(), *event))
                    .collect();
                let mut objects = None;
                let result = acquire_named_objects(&mut objects, &names);
                let acquired = result.is_ok();
                if acquired {
                    debug!(
                        process_id = std::process::id(),
                        owner_thread = ?std::thread::current().id(),
                        "Roblox singleton owner thread acquired its handles"
                    );
                }
                if ready_tx.send(result).is_ok() && acquired {
                    // Windows abandons owned mutexes when their thread exits, even if handles remain.
                    let _ = stop_rx.recv();
                }
                drop(objects);
                if acquired {
                    debug!(
                        process_id = std::process::id(),
                        owner_thread = ?std::thread::current().id(),
                        "Roblox singleton owner thread released its handles"
                    );
                }
            })
            .map_err(|_| CoreError::Process("Could not start Roblox singleton owner".into()))?;
        let owner = SingletonOwner {
            stop: Some(stop_tx),
            thread: Some(thread),
        };
        ready_rx.recv().map_err(|_| {
            CoreError::Process("Roblox singleton owner stopped during setup".into())
        })??;
        *held = Some(owner);
        Ok(())
    }

    fn release_owner(held: &mut Option<SingletonOwner>) -> bool {
        let owner = held.take();
        let was_held = owner.is_some();
        drop(owner);
        was_held
    }

    /// Acquire the Roblox singleton objects and hold them for the process
    /// lifetime. Failed attempts release partial acquisitions and remain retryable.
    pub fn acquire_singleton_objects() -> Result<(), CoreError> {
        let mut held = HELD_OBJECTS
            .lock()
            .map_err(|_| CoreError::Process("Roblox singleton state unavailable".into()))?;
        let already_held = held.is_some();
        let names: Vec<_> = crate::process::roblox_singleton_names()
            .into_iter()
            .map(|name| (name, name == "ROBLOX_singletonEvent"))
            .collect();
        acquire_owner(&mut held, &names)?;
        if !already_held {
            info!(
                process_id = std::process::id(),
                "Acquired Roblox singleton objects - multi-instance enabled"
            );
        }
        Ok(())
    }

    /// Release only the Roblox singleton handles owned by RM.
    pub fn release_singleton_objects() -> Result<bool, CoreError> {
        let mut held = HELD_OBJECTS
            .lock()
            .map_err(|_| CoreError::Process("Roblox singleton state unavailable".into()))?;
        let released = release_owner(&mut held);
        if released {
            info!(
                process_id = std::process::id(),
                "Released Roblox singleton objects held by RM"
            );
        }
        Ok(released)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows_sys::Win32::Foundation::{
            CloseHandle, ERROR_FILE_NOT_FOUND, WAIT_OBJECT_0, WAIT_TIMEOUT,
        };
        use windows_sys::Win32::System::Threading::{
            CreateEventW, CreateMutexW, CreateSemaphoreW, OpenMutexW, ReleaseMutex,
            WaitForSingleObject,
        };

        fn names() -> (String, String) {
            let id = uuid::Uuid::new_v4();
            (
                format!("RM-test-legacy-{id}"),
                format!("RM-test-current-{id}"),
            )
        }

        fn wide(name: &str) -> Vec<u16> {
            name.encode_utf16().chain([0]).collect()
        }

        #[test]
        fn existing_legacy_events_are_held_without_changing_their_state() {
            for initial_state in [0, 1] {
                let (legacy, current) = names();
                let event = SingletonHandle(
                    unsafe {
                        CreateEventW(std::ptr::null(), 1, initial_state, wide(&legacy).as_ptr())
                    },
                    false,
                );
                assert!(!event.0.is_null());
                let mut held = None;
                acquire_named_objects(&mut held, &[(&legacy, true), (&current, false)]).unwrap();
                let handles = held.as_ref().unwrap();
                assert_eq!(handles.len(), 2);
                assert!(handles.iter().all(|handle| !handle.0.is_null()));
                let expected = if initial_state == 0 {
                    WAIT_TIMEOUT
                } else {
                    WAIT_OBJECT_0
                };
                assert_eq!(unsafe { WaitForSingleObject(event.0, 0) }, expected);
                // our handle keeps the same event alive after the original owner closes its handle
                drop(event);
                let reopened = SingletonHandle(
                    unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(&legacy).as_ptr()) },
                    false,
                );
                assert!(!reopened.0.is_null());
                assert_eq!(unsafe { WaitForSingleObject(reopened.0, 0) }, expected);
            }
        }

        #[test]
        fn existing_legacy_auto_reset_event_is_not_consumed() {
            let (legacy, current) = names();
            let event = SingletonHandle(
                unsafe { CreateEventW(std::ptr::null(), 0, 1, wide(&legacy).as_ptr()) },
                false,
            );
            assert!(!event.0.is_null());

            let mut held = None;
            acquire_named_objects(&mut held, &[(&legacy, true), (&current, false)]).unwrap();
            assert_eq!(unsafe { WaitForSingleObject(event.0, 0) }, WAIT_OBJECT_0);
        }

        #[test]
        fn fresh_names_remain_mutexes_and_repeated_acquisition_is_a_no_op() {
            let (legacy, current) = names();
            let mut held = None;
            acquire_named_objects(&mut held, &[(&legacy, true), (&current, false)]).unwrap();
            let original: Vec<_> = held
                .as_ref()
                .unwrap()
                .iter()
                .map(|handle| handle.0)
                .collect();
            acquire_named_objects(&mut held, &[(&legacy, true), (&current, false)]).unwrap();
            assert_eq!(
                held.as_ref()
                    .unwrap()
                    .iter()
                    .map(|handle| handle.0)
                    .collect::<Vec<_>>(),
                original
            );
            for name in [&legacy, &current] {
                let handle = SingletonHandle(
                    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(name).as_ptr()) },
                    false,
                );
                assert!(!handle.0.is_null());
            }
        }

        #[test]
        fn newly_created_mutexes_are_owned_before_they_can_be_claimed_elsewhere() {
            let (legacy, current) = names();
            let mut held = None;
            acquire_named_objects(&mut held, &[(&legacy, true), (&current, false)]).unwrap();

            for name in [&legacy, &current] {
                let name = name.clone();
                let wait = std::thread::spawn(move || {
                    let handle = SingletonHandle(
                        unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(&name).as_ptr()) },
                        false,
                    );
                    assert!(!handle.0.is_null());
                    unsafe { WaitForSingleObject(handle.0, 0) }
                })
                .join()
                .unwrap();
                assert_eq!(wait, WAIT_TIMEOUT);
            }
        }

        #[test]
        fn releasing_owner_unlocks_only_mutexes_held_by_rm() {
            let (legacy, current) = names();
            let mut held = None;
            acquire_owner(&mut held, &[(&legacy, true), (&current, false)]).unwrap();
            let handles: Vec<_> = [&legacy, &current]
                .into_iter()
                .map(|name| {
                    SingletonHandle(
                        unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(name).as_ptr()) },
                        false,
                    )
                })
                .collect();
            assert!(handles.iter().all(|handle| !handle.0.is_null()));
            assert!(handles
                .iter()
                .all(|handle| unsafe { WaitForSingleObject(handle.0, 0) } == WAIT_TIMEOUT));

            assert!(release_owner(&mut held));
            assert!(held.is_none());
            assert!(handles
                .iter()
                .all(|handle| unsafe { WaitForSingleObject(handle.0, 0) } == WAIT_OBJECT_0));
            assert!(!release_owner(&mut held));
        }

        #[test]
        fn release_does_not_unlock_mutex_owned_by_another_thread() {
            let (_, current) = names();
            let owner_name = current.clone();
            let (ready_tx, ready_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let owner = std::thread::spawn(move || {
                let handle =
                    unsafe { CreateMutexW(std::ptr::null(), 1, wide(&owner_name).as_ptr()) };
                let created = !handle.is_null();
                ready_tx.send(created).unwrap();
                if created {
                    release_rx.recv().unwrap();
                    unsafe {
                        ReleaseMutex(handle);
                        CloseHandle(handle);
                    }
                }
            });
            let created = ready_rx.recv().unwrap();
            let external_handle = created.then(|| {
                SingletonHandle(
                    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(&current).as_ptr()) },
                    false,
                )
            });
            let mut held = None;
            let released = release_owner(&mut held);
            let wait = external_handle
                .as_ref()
                .map(|handle| unsafe { WaitForSingleObject(handle.0, 0) });

            release_tx.send(()).unwrap();
            owner.join().unwrap();
            assert!(created);
            assert!(external_handle
                .as_ref()
                .is_some_and(|handle| !handle.0.is_null()));
            assert!(!released);
            assert_eq!(wait, Some(WAIT_TIMEOUT));
        }

        #[test]
        fn partial_failure_closes_our_handles_and_can_be_retried() {
            let (legacy, current) = names();
            let blocker = SingletonHandle(
                unsafe { CreateSemaphoreW(std::ptr::null(), 0, 1, wide(&current).as_ptr()) },
                false,
            );
            assert!(!blocker.0.is_null());
            let mut held = None;
            assert!(
                acquire_named_objects(&mut held, &[(&legacy, true), (&current, false)]).is_err()
            );
            assert!(held.is_none());
            let released =
                unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(&legacy).as_ptr()) };
            assert!(released.is_null());
            assert_eq!(unsafe { GetLastError() }, ERROR_FILE_NOT_FOUND);
            drop(blocker);
            acquire_named_objects(&mut held, &[(&legacy, true), (&current, false)]).unwrap();
            assert_eq!(held.as_ref().unwrap().len(), 2);
        }

        #[test]
        fn other_legacy_object_types_are_rejected_without_closing_their_handles() {
            let (legacy, current) = names();
            let blocker = SingletonHandle(
                unsafe { CreateSemaphoreW(std::ptr::null(), 0, 1, wide(&legacy).as_ptr()) },
                false,
            );
            assert!(!blocker.0.is_null());
            let mut held = None;
            assert!(
                acquire_named_objects(&mut held, &[(&legacy, true), (&current, false)]).is_err()
            );
            assert!(held.is_none());
            assert_eq!(unsafe { WaitForSingleObject(blocker.0, 0) }, WAIT_TIMEOUT);
        }

        #[test]
        fn concurrent_calls_share_one_complete_acquisition() {
            let names = std::sync::Arc::new(names());
            let held = std::sync::Arc::new(Mutex::new(None));
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    let names = names.clone();
                    let held = held.clone();
                    std::thread::spawn(move || {
                        let mut guard = held.lock().unwrap();
                        acquire_owner(&mut guard, &[(&names.0, true), (&names.1, false)]).unwrap();
                        guard
                            .as_ref()
                            .unwrap()
                            .thread
                            .as_ref()
                            .unwrap()
                            .thread()
                            .id()
                    })
                })
                .collect();
            let acquired: Vec<_> = threads
                .into_iter()
                .map(|thread| thread.join().unwrap())
                .collect();
            assert!(acquired.windows(2).all(|pair| pair[0] == pair[1]));
            let handles: Vec<_> = [&names.0, &names.1]
                .into_iter()
                .map(|name| {
                    SingletonHandle(
                        unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(name).as_ptr()) },
                        false,
                    )
                })
                .collect();
            for handle in &handles {
                assert!(!handle.0.is_null());
                assert_eq!(unsafe { WaitForSingleObject(handle.0, 0) }, WAIT_TIMEOUT);
            }
            drop(held.lock().unwrap().take());
            for handle in &handles {
                assert_eq!(unsafe { WaitForSingleObject(handle.0, 0) }, WAIT_OBJECT_0);
                unsafe { ReleaseMutex(handle.0) };
            }
        }

        #[test]
        fn occupied_mutex_rejects_setup_then_retry_acquires_existing_mutex() {
            let (legacy, current) = names();
            let blocker = SingletonHandle(
                unsafe { CreateMutexW(std::ptr::null(), 1, wide(&current).as_ptr()) },
                true,
            );
            assert!(!blocker.0.is_null());
            let mut held = None;
            let error = acquire_owner(&mut held, &[(&legacy, true), (&current, false)])
                .expect_err("another thread owns the mutex");
            assert!(error.to_string().contains("already owned"));
            assert!(held.is_none());
            let released =
                unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(&legacy).as_ptr()) };
            assert!(released.is_null());
            assert_eq!(unsafe { GetLastError() }, ERROR_FILE_NOT_FOUND);

            // Keep the original handle alive to exercise opening and locking an existing mutex.
            assert_ne!(unsafe { ReleaseMutex(blocker.0) }, 0);
            acquire_owner(&mut held, &[(&legacy, true), (&current, false)]).unwrap();
            assert_eq!(unsafe { WaitForSingleObject(blocker.0, 0) }, WAIT_TIMEOUT);
            drop(held);
            assert_eq!(unsafe { WaitForSingleObject(blocker.0, 0) }, WAIT_OBJECT_0);
        }
    }
}

#[cfg(windows)]
pub fn enable_multi_instance() -> Result<(), CoreError> {
    multi_instance::acquire_singleton_objects()
}

#[cfg(windows)]
pub fn release_multi_instance() -> Result<bool, CoreError> {
    multi_instance::release_singleton_objects()
}

#[cfg(not(windows))]
pub fn enable_multi_instance() -> Result<(), CoreError> {
    Err(CoreError::Process(
        "multi-instance is only supported on Windows".into(),
    ))
}

#[cfg(not(windows))]
pub fn release_multi_instance() -> Result<bool, CoreError> {
    Err(CoreError::Process(
        "multi-instance is only supported on Windows".into(),
    ))
}

// ---------------------------------------------------------------------------
// Window arrangement — multi-monitor tiling and custom grid layouts
// ---------------------------------------------------------------------------

use crate::models::{MonitorGeometry, MonitorTarget, TilingLayoutMode, TilingOptions, WindowRect};

/// Pure calculation for tiling `window_count` windows across given monitors according to `TilingOptions`.
pub fn calculate_tiling_rects(
    monitors: &[MonitorGeometry],
    window_count: usize,
    options: &TilingOptions,
) -> Vec<WindowRect> {
    if window_count == 0 || monitors.is_empty() {
        return Vec::new();
    }

    let padding = options.padding as i32;

    match &options.target_monitor {
        MonitorTarget::All => {
            let mon_count = monitors.len();
            let mut results = Vec::with_capacity(window_count);

            let base_per_mon = window_count / mon_count;
            let remainder = window_count % mon_count;

            for (i, mon) in monitors.iter().enumerate() {
                let count_for_mon = base_per_mon + if i < remainder { 1 } else { 0 };
                if count_for_mon == 0 {
                    continue;
                }
                let mon_rects = calculate_monitor_grid(
                    mon,
                    count_for_mon,
                    &options.layout_mode,
                    options.custom_cols,
                    options.custom_rows,
                    padding,
                );
                results.extend(mon_rects);
            }
            results
        }
        MonitorTarget::Index(idx) => {
            let mon = monitors.get(*idx).unwrap_or_else(|| {
                monitors
                    .iter()
                    .find(|m| m.is_primary)
                    .unwrap_or(&monitors[0])
            });
            calculate_monitor_grid(
                mon,
                window_count,
                &options.layout_mode,
                options.custom_cols,
                options.custom_rows,
                padding,
            )
        }
        MonitorTarget::Primary => {
            let mon = monitors
                .iter()
                .find(|m| m.is_primary)
                .unwrap_or(&monitors[0]);
            calculate_monitor_grid(
                mon,
                window_count,
                &options.layout_mode,
                options.custom_cols,
                options.custom_rows,
                padding,
            )
        }
    }
}

/// Calculate the grid of window rectangles within a single monitor's work area.
fn calculate_monitor_grid(
    mon: &MonitorGeometry,
    count: usize,
    mode: &TilingLayoutMode,
    _custom_cols: u32,
    _custom_rows: u32,
    padding: i32,
) -> Vec<WindowRect> {
    if count == 0 {
        return Vec::new();
    }

    let (cols, rows, center_last_row) = match mode {
        TilingLayoutMode::Auto => {
            let c = (count as f64).sqrt().ceil() as i32;
            let r = ((count as f64) / c as f64).ceil() as i32;
            (c.max(1), r.max(1), true)
        }
        TilingLayoutMode::FixedColumns(c) => {
            let cols = (*c as i32).max(1);
            let rows = ((count as f64) / cols as f64).ceil() as i32;
            (cols, rows.max(1), true)
        }
        TilingLayoutMode::FixedRows(r) => {
            let rows = (*r as i32).max(1);
            let cols = ((count as f64) / rows as f64).ceil() as i32;
            (cols.max(1), rows, false)
        }
        TilingLayoutMode::CustomGrid { cols, rows } => {
            let c = (*cols as i32).max(1);
            let r = (*rows as i32).max(1);
            (c, r, false)
        }
        TilingLayoutMode::SideBySide => (count as i32, 1, false),
        TilingLayoutMode::Stacked => (1, count as i32, false),
    };

    let screen_x = mon.work_x;
    let screen_y = mon.work_y;
    let screen_w = mon.work_w.max(100);
    let screen_h = mon.work_h.max(100);

    let cell_w = screen_w / cols;
    let cell_h = screen_h / rows;

    let mut rects = Vec::with_capacity(count);

    for i in 0..count {
        let raw_col = (i as i32) % cols;
        let raw_row = (i as i32) / cols;

        let (row, col) = if raw_row >= rows {
            (raw_row % rows, raw_col)
        } else {
            (raw_row, raw_col)
        };

        let raw_x = screen_x + col * cell_w;
        let raw_y = screen_y + row * cell_h;

        let (x, w) = if center_last_row && row == rows - 1 {
            let windows_in_last_row = count as i32 - (rows - 1) * cols;
            if windows_in_last_row < cols && windows_in_last_row > 0 {
                let last_col = i as i32 - (rows - 1) * cols;
                let total_width = windows_in_last_row * cell_w;
                let offset = (screen_w - total_width) / 2;
                (screen_x + offset + last_col * cell_w, cell_w)
            } else {
                (raw_x, cell_w)
            }
        } else {
            (raw_x, cell_w)
        };

        let padded_x = x + padding;
        let padded_y = raw_y + padding;
        let padded_w = (w - 2 * padding).max(50);
        let padded_h = (cell_h - 2 * padding).max(50);

        rects.push(WindowRect {
            x: padded_x,
            y: padded_y,
            width: padded_w,
            height: padded_h,
        });
    }

    rects
}

/// The label a display is picked by: its number, then the name it reports.
fn monitor_label(
    index: usize,
    reported: Option<&str>,
    is_primary: bool,
    width: i32,
    height: i32,
) -> String {
    // the name comes from the display's own firmware
    let reported = reported
        .map(|name| name.chars().filter(|c| !c.is_control()).collect::<String>())
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .map(|name| format!(" ({name})"))
        .unwrap_or_default();
    let primary = if is_primary { "Primary, " } else { "" };
    format!(
        "Monitor {}{reported} - {primary}{width}×{height}",
        index + 1
    )
}

#[cfg(windows)]
fn wide_text(buffer: &[u16]) -> String {
    let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

/// Friendly names of the active displays, keyed by GDI device name. Any failure
/// just leaves a display without a name.
#[cfg(windows)]
fn reported_monitor_names() -> std::collections::HashMap<String, String> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
    };

    let mut names = std::collections::HashMap::new();
    let (mut path_count, mut mode_count) = (0u32, 0u32);
    if unsafe {
        GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
    } != 0
    {
        return names;
    }
    let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = vec![unsafe { zeroed() }; path_count as usize];
    let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = vec![unsafe { zeroed() }; mode_count as usize];
    if unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    } != 0
    {
        return names;
    }
    for path in paths.iter().take(path_count as usize) {
        let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = unsafe { zeroed() };
        source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
        source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
        source.header.adapterId = path.sourceInfo.adapterId;
        source.header.id = path.sourceInfo.id;
        let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = unsafe { zeroed() };
        target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
        target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
        target.header.adapterId = path.targetInfo.adapterId;
        target.header.id = path.targetInfo.id;
        if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0
            || unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } != 0
        {
            continue;
        }
        let mut name = wide_text(&target.monitorFriendlyDeviceName);
        if name.is_empty() && target.outputTechnology == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL {
            name = "Built-in display".into();
        }
        if !name.is_empty() {
            names
                .entry(wide_text(&source.viewGdiDeviceName))
                .or_insert(name);
        }
    }
    names
}

/// Enumerate all connected display monitors and their work areas.
#[cfg(windows)]
pub fn enumerate_monitors() -> Vec<MonitorGeometry> {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{LPARAM, RECT, TRUE};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
    };
    // MONITORINFOF_PRIMARY = 1 (not re-exported by windows-sys 0.59 as a named constant)
    const MONITORINFOF_PRIMARY: u32 = 1;

    struct EnumMonState {
        monitors: Vec<MonitorGeometry>,
        /// Names the displays report, keyed by GDI device name.
        reported_names: std::collections::HashMap<String, String>,
    }

    unsafe extern "system" fn enum_mon_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let state = &mut *(lparam as *mut EnumMonState);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;

        if GetMonitorInfoW(hmon, &mut info.monitorInfo) != 0 {
            let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
            let total_x = info.monitorInfo.rcMonitor.left;
            let total_y = info.monitorInfo.rcMonitor.top;
            let total_w = info.monitorInfo.rcMonitor.right - info.monitorInfo.rcMonitor.left;
            let total_h = info.monitorInfo.rcMonitor.bottom - info.monitorInfo.rcMonitor.top;

            let work_x = info.monitorInfo.rcWork.left;
            let work_y = info.monitorInfo.rcWork.top;
            let work_w = info.monitorInfo.rcWork.right - info.monitorInfo.rcWork.left;
            let work_h = info.monitorInfo.rcWork.bottom - info.monitorInfo.rcWork.top;

            let index = state.monitors.len();
            let reported = state.reported_names.get(&wide_text(&info.szDevice));
            let name = monitor_label(
                index,
                reported.map(String::as_str),
                is_primary,
                total_w,
                total_h,
            );

            state.monitors.push(MonitorGeometry {
                index,
                name,
                is_primary,
                total_x,
                total_y,
                total_w,
                total_h,
                work_x,
                work_y,
                work_w,
                work_h,
            });
        }
        TRUE
    }

    let mut state = EnumMonState {
        monitors: Vec::new(),
        reported_names: reported_monitor_names(),
    };
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(enum_mon_proc),
            &mut state as *mut EnumMonState as LPARAM,
        );
    }

    if state.monitors.is_empty() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
        };
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        state.monitors.push(MonitorGeometry {
            index: 0,
            name: format!("Primary Monitor ({}×{})", w, h),
            is_primary: true,
            total_x: 0,
            total_y: 0,
            total_w: w,
            total_h: h,
            work_x: 0,
            work_y: 0,
            work_w: w,
            work_h: h,
        });
    }

    state.monitors
}

#[cfg(not(windows))]
pub fn enumerate_monitors() -> Vec<MonitorGeometry> {
    vec![MonitorGeometry {
        index: 0,
        name: "Primary Monitor (1920×1080)".to_string(),
        is_primary: true,
        total_x: 0,
        total_y: 0,
        total_w: 1920,
        total_h: 1080,
        work_x: 0,
        work_y: 0,
        work_w: 1920,
        work_h: 1080,
    }]
}

#[cfg(windows)]
fn find_roblox_hwnds() -> Vec<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, TRUE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };

    let roblox_pids = match query_roblox_pids() {
        Ok(pids) => pids,
        Err(error) => {
            warn!(error = %error, "Roblox window enumeration is unavailable");
            return Vec::new();
        }
    };

    if roblox_pids.is_empty() {
        return Vec::new();
    }

    struct EnumState {
        pids: std::collections::HashSet<u32>,
        hwnds: Vec<HWND>,
    }

    unsafe extern "system" fn enum_callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam as *mut EnumState);
        if IsWindowVisible(hwnd) == 0 {
            return TRUE;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if !state.pids.contains(&pid) {
            return TRUE;
        }
        let mut title = [0u16; 256];
        let len = GetWindowTextW(hwnd, title.as_mut_ptr(), 256);
        if len > 0 {
            state.hwnds.push(hwnd);
        }
        TRUE
    }

    let mut state = EnumState {
        pids: roblox_pids,
        hwnds: Vec::new(),
    };
    unsafe {
        EnumWindows(Some(enum_callback), &mut state as *mut EnumState as LPARAM);
    }
    state.hwnds
}

#[cfg(windows)]
fn measure_dwm_borders(hwnd0: windows_sys::Win32::Foundation::HWND) -> (i32, i32, i32, i32) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

    place_window(hwnd0, 0, 0, 800, 600);
    std::thread::sleep(std::time::Duration::from_millis(50));
    if !wait_until_restored(hwnd0, std::time::Duration::from_millis(500)) {
        info!("arrange: window did not restore in time, using zero borders");
        return (0, 0, 0, 0);
    }

    let mut window_rect: RECT = unsafe { std::mem::zeroed() };
    let mut frame_rect: RECT = unsafe { std::mem::zeroed() };
    let got_rects = unsafe {
        let wr = GetWindowRect(hwnd0, &mut window_rect);
        let fr = DwmGetWindowAttribute(
            hwnd0,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut frame_rect as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        );
        wr != 0 && fr == 0
    };
    if got_rects {
        let bl = frame_rect.left - window_rect.left;
        let br = window_rect.right - frame_rect.right;
        let bt = frame_rect.top - window_rect.top;
        let bb = window_rect.bottom - frame_rect.bottom;
        info!("arrange: invisible borders: left={bl} right={br} top={bt} bottom={bb}");
        (bl, br, bt, bb)
    } else {
        info!("arrange: could not query DWM frame bounds, using zero borders");
        (0, 0, 0, 0)
    }
}

/// Wait for a posted restore to apply. A minimised or maximised window has the
/// wrong borders, and a hung client may never restore, so the wait is bounded.
#[cfg(windows)]
fn wait_until_restored(
    hwnd: windows_sys::Win32::Foundation::HWND,
    timeout: std::time::Duration,
) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsZoomed};

    let deadline = std::time::Instant::now() + timeout;
    loop {
        if unsafe { IsIconic(hwnd) == 0 && IsZoomed(hwnd) == 0 } {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Restore one window and give it a new rectangle. Both requests are posted, so
/// a client that has stopped responding cannot block the caller.
#[cfg(windows)]
fn place_window(hwnd: windows_sys::Win32::Foundation::HWND, x: i32, y: i32, w: i32, h: i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, ShowWindowAsync, SWP_ASYNCWINDOWPOS, SWP_NOZORDER, SW_RESTORE,
    };

    unsafe {
        ShowWindowAsync(hwnd, SW_RESTORE);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            x,
            y,
            w,
            h,
            SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// Find all visible Roblox player windows and arrange them in a grid across the
/// configured monitor(s) and layout.
#[cfg(windows)]
pub fn arrange_roblox_windows(options: &TilingOptions) {
    let hwnds = find_roblox_hwnds();
    if hwnds.is_empty() {
        info!("arrange_roblox_windows: no visible Roblox windows found");
        return;
    }

    let monitors = enumerate_monitors();
    let rects = calculate_tiling_rects(&monitors, hwnds.len(), options);

    let (border_left, border_right, border_top, border_bottom) = measure_dwm_borders(hwnds[0]);

    info!(
        "arrange_roblox_windows: tiling {} window(s) across {:?} with layout {:?}",
        hwnds.len(),
        options.target_monitor,
        options.layout_mode
    );

    for (&hwnd, rect) in hwnds.iter().zip(rects.iter()) {
        let adj_x = rect.x - border_left;
        let adj_y = rect.y - border_top;
        let adj_w = rect.width + border_left + border_right;
        let adj_h = rect.height + border_top + border_bottom;

        place_window(hwnd, adj_x, adj_y, adj_w, adj_h);
    }

    info!("arrange_roblox_windows: done");
}

#[cfg(not(windows))]
pub fn arrange_roblox_windows(_options: &TilingOptions) {
    info!("Window arrangement is only supported on Windows");
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_blocked_cleanup_names_the_item_and_the_likely_holder() {
        let root = std::path::Path::new(r"C:\Users\synthetic\AppData\Local\Roblox");
        let error = std::io::Error::from_raw_os_error(5);
        let studio = blocked_cleanup_reason(root, &root.join("logs"), &error, true);
        assert!(studio.contains(r"%LOCALAPPDATA%\Roblox\logs"));
        assert!(studio.contains("os error 5"));
        assert!(studio.contains("Close Studio"));
        assert!(!studio.contains("synthetic"));
        let other = blocked_cleanup_reason(root, &root.join("logs"), &error, false);
        assert!(!other.contains("Studio"));
        assert!(other.contains("Another program"));
        let error = std::io::Error::from_raw_os_error(17);
        let drive = blocked_cleanup_reason(root, &root.join("logs"), &error, true);
        assert!(drive.contains("different drive"));
        assert!(!drive.contains("Studio"));
    }

    #[test]
    fn a_skipped_cleanup_is_not_reported_as_cleaned() {
        let skipped = PrivacyCleanup {
            entries: Vec::new(),
            backup_root: None,
            committed: false,
            skipped: true,
        };
        assert!(finish_manual_cleanup(skipped).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn a_backup_that_cannot_be_deleted_is_reported_until_it_is_gone() {
        use std::os::windows::fs::OpenOptionsExt;

        let parent = std::env::temp_dir().join(format!("RM-test-{}", uuid::Uuid::new_v4()));
        let root = parent.join(format!("{BACKUP_PREFIX}held"));
        let restorable = parent.join(format!("{BACKUP_PREFIX}restorable"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&restorable).unwrap();
        std::fs::write(root.join("item-0"), b"synthetic").unwrap();
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(root.join("item-0"))
            .unwrap();
        let cleanup = PrivacyCleanup {
            entries: Vec::new(),
            backup_root: Some(root.clone()),
            committed: false,
            skipped: false,
        };

        let error = cleanup.commit().unwrap_err().to_string();
        assert!(!error.contains("RM-test-"));
        assert!(discard_leftover_backups(&parent).is_err());

        drop(held);
        discard_leftover_backups(&parent).unwrap();
        assert!(!root.exists());
        assert!(restorable.exists());
        std::fs::remove_dir_all(&parent).unwrap();
    }

    #[test]
    fn a_manual_cleanup_refuses_instead_of_skipping() {
        let options = PrivacyCleanupOptions {
            cookies: true,
            ..Default::default()
        };
        assert!(require_manual_cleanup_allowed(options, false).is_ok());
        assert!(require_manual_cleanup_allowed(options, true).is_err());
        assert!(require_manual_cleanup_allowed(Default::default(), false).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn a_show_request_reaches_only_a_listening_copy() {
        let name = format!("Local\\RM-test-{}", uuid::Uuid::new_v4());
        assert!(!signal(&name));
        let (shown, requests) = std::sync::mpsc::channel();
        listen_on(&name, move || {
            let _ = shown.send(());
        })
        .unwrap();
        assert!(signal(&name));
        assert!(requests
            .recv_timeout(std::time::Duration::from_secs(5))
            .is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn placing_a_hung_window_does_not_wait_for_it() {
        use std::sync::mpsc;
        use std::time::Duration;
        use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};

        let (created, window) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        // the owning thread never pumps messages, like a hung client
        let owner = std::thread::spawn(move || {
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    class.as_ptr(),
                    std::ptr::null(),
                    0,
                    0,
                    0,
                    10,
                    10,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                )
            };
            created.send(hwnd as usize).unwrap();
            let _ = released.recv();
            unsafe { DestroyWindow(hwnd) };
        });
        let hwnd = window.recv().unwrap();
        assert_ne!(hwnd, 0);

        let (done, finished) = mpsc::channel();
        let caller = std::thread::spawn(move || {
            place_window(hwnd as _, 0, 0, 20, 20);
            let _ = done.send(());
        });
        let returned = finished.recv_timeout(Duration::from_secs(5)).is_ok();
        drop(release);
        owner.join().unwrap();
        caller.join().unwrap();
        assert!(
            returned,
            "placing waited on a window that was not responding"
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_title_change_gives_up_on_a_window_that_is_not_responding() {
        use std::sync::mpsc;
        use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};

        let (created, window) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        // the owning thread never pumps messages, like a hung client
        let owner = std::thread::spawn(move || {
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    class.as_ptr(),
                    std::ptr::null(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                )
            };
            created.send(hwnd as usize).unwrap();
            let _ = released.recv();
            unsafe { DestroyWindow(hwnd) };
        });
        let hwnd = window.recv().unwrap() as windows_sys::Win32::Foundation::HWND;
        assert!(!hwnd.is_null());

        let started = std::time::Instant::now();
        assert!(!super::set_window_title(hwnd, "synthetic title"));
        assert!(started.elapsed() < std::time::Duration::from_secs(3));

        release.send(()).unwrap();
        owner.join().unwrap();
    }

    #[test]
    fn a_refresh_that_listed_nothing_is_a_failed_scan_and_not_an_empty_one() {
        assert!(!super::process_list_was_read(0));
        assert!(super::process_list_was_read(1));
    }

    #[test]
    fn the_singleton_report_keeps_the_field_names_the_frontend_reads() {
        let report = super::ForceReleaseMultiInstanceReport {
            roblox_processes_stopped: 2,
            singleton_held: true,
        };
        assert_eq!(
            serde_json::to_value(report).unwrap(),
            serde_json::json!({ "robloxProcessesStopped": 2, "singletonHeld": true })
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_real_scan_reads_the_process_list() {
        // this very test process is running, so a working scan is never empty of processes
        assert!(super::LaunchTokenCache::default().try_scan().is_some());
    }

    #[cfg(windows)]
    #[test]
    fn an_exit_watch_reports_the_code_only_after_the_process_ends() {
        let mut child = std::process::Command::new("cmd")
            .args(["/C", "set /p line= & exit 7"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let watch = super::ExitWatch::open(child.id()).unwrap();
        assert_eq!(watch.exit_code(), None);
        // still running, so there is no lifetime to report yet
        assert_eq!(watch.lifetime(), None);
        drop(child.stdin.take());
        child.wait().unwrap();
        assert_eq!(watch.exit_code(), Some(7));
        // taken from the process's own times, so it is short and not RM's clock
        assert!(watch
            .lifetime()
            .is_some_and(|lived| lived < std::time::Duration::from_secs(60)));
        assert!(super::watch_roblox_exit(std::process::id(), 1).is_none());
    }

    #[test]
    fn a_join_counts_only_for_the_log_of_that_launch() {
        let directory =
            std::env::temp_dir().join(format!("rm-player-logs-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let launchtime = chrono::Utc::now().timestamp_millis();
        let joined = format!("launchtime={launchtime}\n[x] setStage: (stage:UGCGame)\n");
        let log = directory.join("0.1_Player_A_last.log");
        assert!(!super::logs_show_joined_game(&directory, launchtime));
        std::fs::write(
            &log,
            format!("launchtime={launchtime}\nsetStage: (stage:Native)\n"),
        )
        .unwrap();
        assert!(!super::logs_show_joined_game(&directory, launchtime));
        std::fs::write(&log, &joined).unwrap();
        assert!(super::logs_show_joined_game(&directory, launchtime));
        assert!(!super::logs_show_joined_game(&directory, launchtime + 1));
        std::fs::write(&log, joined.replace("launchtime=", "launchtime=9")).unwrap();
        assert!(!super::logs_show_joined_game(&directory, launchtime));
        std::fs::rename(&log, directory.join("other.log")).unwrap();
        std::fs::write(directory.join("other.log"), &joined).unwrap();
        assert!(!super::logs_show_joined_game(&directory, launchtime));
        std::fs::remove_dir_all(directory).unwrap();
    }

    use super::*;

    #[test]
    fn clipboard_failure_releases_the_handle_without_reading_contents() {
        let closed = std::cell::Cell::new(false);
        assert!(!clear_clipboard_with(
            || true,
            || false,
            || closed.set(true)
        ));
        assert!(closed.get());
        assert!(!clear_clipboard_with(
            || false,
            || panic!("clipboard was not opened"),
            || panic!("clipboard was not opened")
        ));
        assert!(clear_clipboard_with(|| true, || true, || {}));
    }

    #[cfg(windows)]
    #[test]
    fn mac_scripts_parse_in_windows_powershell_without_running_them() {
        use std::os::windows::process::CommandExt;
        let script = mac_rotation_script(false, "00:1B:21", [1, 2, 3]).unwrap();
        for candidate in [&script, &elevated_mac_script(&script)] {
            assert!(!candidate.contains("-EncodedCommand"));
            assert!(!candidate.contains("-WindowStyle Hidden"));
            let escaped = candidate.replace('\'', "''");
            let parse = format!("$errors = $null; $null = [Management.Automation.Language.Parser]::ParseInput('{escaped}', [ref]$null, [ref]$errors); if ($errors.Count -gt 0) {{ $errors | ForEach-Object {{ Write-Error $_ }}; exit 1 }}");
            let output = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", &parse])
                .creation_flags(0x08000000)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "PowerShell rejected the generated script syntax: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    #[test]
    fn mac_rotation_validates_script_inputs_and_recovers_the_adapter() {
        let script = mac_rotation_script(false, "00:1B:21", [1, 2, 3]).unwrap();
        assert!(script.contains("'00-1B-21'"));
        assert!(script.contains("$oui + '-01-02-03'"));
        assert!(script.contains("finally { Enable-NetAdapter"));
        assert!(script.contains("$updated.MacAddress"));
        assert!(mac_rotation_script(true, "00:1B:21", [1, 2, 3])
            .unwrap()
            .contains("$current.Replace"));
        for oui in ["';secret", "00:11:GG", "0011", "00:11:22; exit"] {
            let error = mac_rotation_script(false, oui, [0; 3])
                .unwrap_err()
                .to_string();
            assert!(!error.contains(oui));
        }
    }

    #[test]
    fn extra_arguments_are_separate_from_the_launch_uri() {
        let args =
            crate::launch_options::parse_arguments(r#"--test "two words" "literal;$(text)""#)
                .unwrap();
        let command = player_command(
            "roblox-player:synthetic",
            std::path::Path::new("RobloxPlayerBeta.exe"),
            &args,
        );
        assert_eq!(
            command
                .get_args()
                .map(|value| value.to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
            vec![
                "roblox-player:synthetic",
                "--test",
                "two words",
                "literal;$(text)"
            ]
        );
    }

    #[test]
    fn monitor_labels_show_the_reported_name_when_there_is_one() {
        assert_eq!(
            monitor_label(0, Some("Synthetic 27\u{7}"), true, 2560, 1440),
            "Monitor 1 (Synthetic 27) - Primary, 2560×1440"
        );
        assert_eq!(
            monitor_label(1, Some("  "), false, 1920, 1080),
            "Monitor 2 - 1920×1080"
        );
    }

    #[cfg(windows)]
    #[test]
    fn enumerated_monitors_are_numbered() {
        for (index, monitor) in enumerate_monitors().iter().enumerate() {
            assert!(
                monitor.name.starts_with(&format!("Monitor {}", index + 1))
                    || monitor.name.starts_with("Primary Monitor")
            );
        }
    }

    #[test]
    fn only_a_cpu_throttle_is_applied_at_launch() {
        use crate::models::{AppConfig, CpuLimitAction};
        let mut config = AppConfig {
            roblox_cpu_limit_percent: Some(30),
            roblox_memory_limit_mb: Some(4096),
            roblox_cpu_limit_action: CpuLimitAction::Throttle,
            ..Default::default()
        };
        let limits = RobloxResourceLimits::for_launch(&config);
        assert_eq!(
            (limits.cpu_percent, limits.memory_limit_mb),
            (Some(30), None)
        );
        config.roblox_cpu_limit_percent = Some(100);
        assert!(!RobloxResourceLimits::for_launch(&config).is_enabled());
        config.roblox_cpu_limit_percent = Some(30);
        config.roblox_cpu_limit_action = CpuLimitAction::Kill;
        assert!(!RobloxResourceLimits::for_launch(&config).is_enabled());
    }

    #[cfg(windows)]
    #[test]
    fn a_running_process_accepts_a_cpu_cap() {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::IsProcessInJob;
        // waits on stdin, so it stays alive until the test drops it
        let mut child = std::process::Command::new("cmd")
            .args(["/c", "set /p synthetic="])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let handle = child.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
        let job = cap_process_cpu(handle, job_cpu_rate(20).unwrap()).unwrap();
        let mut inside = 0;
        let queried = unsafe { IsProcessInJob(handle, job.0 as _, &mut inside) };
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(queried != 0 && inside != 0);
    }

    #[test]
    fn resource_limits_validate_and_map_to_windows_job_units() {
        assert_eq!(RobloxResourceLimits::default().validate(), Ok(()));
        assert!(!RobloxResourceLimits::default().is_enabled());
        assert_eq!(job_cpu_rate(1), Some(100));
        assert_eq!(job_cpu_rate(99), Some(9900));
        assert_eq!(job_cpu_rate(0), None);
        assert_eq!(job_cpu_rate(100), None);
        assert_eq!(job_memory_limit_bytes(1024, 8192), Some(1_073_741_824));
        assert_eq!(
            job_memory_limit_bytes(8192, 8192),
            usize::try_from(8_589_934_592_u64).ok()
        );
        assert_eq!(
            job_memory_limit_bytes(65_537, 131_072),
            usize::try_from(68_720_525_312_u64).ok()
        );
        assert_eq!(job_memory_limit_bytes(1023, 8192), None);
        assert_eq!(job_memory_limit_bytes(8193, 8192), None);
        assert!(validate_memory_limit(1024, 8192).is_ok());
        assert!(validate_memory_limit(8192, 8192).is_ok());
        assert!(validate_memory_limit(8193, 8192).is_err());
        assert!(validate_memory_limit(1024, 512).is_err());
        assert!(RobloxResourceLimits {
            cpu_percent: Some(0),
            memory_limit_mb: None,
        }
        .validate()
        .is_err());
        assert!(RobloxResourceLimits {
            cpu_percent: None,
            memory_limit_mb: Some(u64::MAX),
        }
        .validate()
        .is_err());
    }

    #[test]
    fn process_usage_normalizes_cpu_and_converts_memory_to_mib() {
        assert_eq!(normalize_cpu_usage(200.0, 4), 50);
        assert_eq!(normalize_cpu_usage(100.0, 8), 13);
        assert_eq!(normalize_cpu_usage(800.0, 4), 100);
        assert_eq!(normalize_cpu_usage(37.0, 0), 37);
        assert_eq!(process_memory_megabytes(1_048_575), 0);
        assert_eq!(process_memory_megabytes(1_048_576), 1);
        assert_eq!(process_memory_megabytes(2_500_000), 2);
    }

    #[test]
    fn process_query_failure_blocks_launch_safety_checks() {
        assert!(process_query_indicates_roblox_running(Err(
            CoreError::Process("synthetic process query failure".into(),)
        )));
        assert!(process_query_indicates_roblox_running(Ok([123]
            .into_iter()
            .collect())));
        assert!(!process_query_indicates_roblox_running(Ok(
            Default::default()
        )));
    }

    #[cfg(windows)]
    #[test]
    fn resource_monitor_refreshes_cached_and_current_pids_once() {
        use std::collections::HashSet;

        let cached = [sysinfo::Pid::from_u32(11), sysinfo::Pid::from_u32(12)];
        let pids = process_ids_to_refresh(cached, &[12, 13]);
        let refreshed = pids.into_iter().collect::<HashSet<_>>();
        let expected = [11, 12, 13]
            .into_iter()
            .map(sysinfo::Pid::from_u32)
            .collect::<HashSet<_>>();
        assert_eq!(refreshed, expected);

        let cached_only = process_ids_to_refresh([sysinfo::Pid::from_u32(11)], &[]);
        assert_eq!(cached_only, vec![sysinfo::Pid::from_u32(11)]);
    }

    #[cfg(windows)]
    #[test]
    fn cpu_throttle_process_access_includes_assignment_and_verification_rights() {
        use windows_sys::Win32::System::Threading::{
            PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE, PROCESS_VM_READ,
        };

        let access = cpu_throttle_process_access();
        for required in [
            PROCESS_QUERY_INFORMATION,
            PROCESS_SET_QUOTA,
            PROCESS_TERMINATE,
            PROCESS_VM_READ,
        ] {
            assert_eq!(access & required, required);
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_job_limits_are_applied_to_the_new_client_process() {
        let mut child = std::process::Command::new("cmd.exe")
            .args(["/C", "for /L %i in (1,1,2147483647) do @rem"])
            .spawn()
            .unwrap();
        let result = apply_job_limits(
            &child,
            RobloxResourceLimits {
                cpu_percent: Some(50),
                memory_limit_mb: Some(1024),
            },
        );
        if result.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        assert!(result.is_ok(), "Windows rejected the Roblox job limits");
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn player_resolution_accepts_install_directories_and_rejects_other_executables() {
        let directory = std::env::temp_dir().join(format!("rm-player-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let executable = directory.join(ROBLOX_PLAYER_EXE);
        crate::storage::atomic_write(&executable, b"synthetic").unwrap();
        assert_eq!(
            resolve_player_executable(Some(&directory)).unwrap(),
            executable
        );
        let other = directory.join("other.exe");
        crate::storage::atomic_write(&other, b"synthetic").unwrap();
        assert!(resolve_player_executable(Some(&other)).is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }

    // -----------------------------------------------------------------------
    // Attribution token
    // -----------------------------------------------------------------------

    /// The property the whole of `crate::instances` rests on. A bulk launch
    /// issues these back to back, well inside one millisecond, and two launches
    /// sharing a token would attribute one account's client to another with
    /// full confidence.
    #[test]
    fn launch_tokens_are_unique_and_increasing() {
        let tokens: Vec<i64> = (0..1_000).map(|_| next_launchtime()).collect();
        assert!(
            tokens.windows(2).all(|w| w[0] < w[1]),
            "tokens must strictly increase"
        );
        let mut deduped = tokens.clone();
        deduped.sort_unstable();
        deduped.dedup();
        assert_eq!(deduped.len(), tokens.len(), "duplicate token issued");
    }

    /// It is still a timestamp, not a counter from zero: the value has to be
    /// plausible as `launchtime` to Roblox and readable as a time by a human
    /// reading a log.
    #[test]
    fn a_launch_token_is_a_millisecond_timestamp() {
        let now = chrono::Utc::now().timestamp_millis();
        let token = next_launchtime();
        // Within a second either way of the wall clock. Other tests in this
        // module may have nudged the counter past `now` by a few units.
        assert!((token - now).abs() < 1_000, "token {token} vs now {now}");
    }

    #[test]
    fn roblox_singleton_names_include_legacy_and_current_objects() {
        let names = roblox_singleton_names();
        assert!(names.contains(&"ROBLOX_singletonEvent"));
        assert!(names.contains(&"ROBLOX_singletonMutex"));
    }

    // -----------------------------------------------------------------------
    // Launch URI
    // -----------------------------------------------------------------------

    /// A plain place launch is byte-for-byte the shape RM has always sent, and
    /// the only shape every captured RM launch used. Pinned so the job-ID work
    /// cannot quietly change it.
    #[test]
    fn a_plain_launch_still_uses_the_request_game_form() {
        let query = place_launcher_query(606, None, None, None, None);
        assert!(query.contains("assetgame.roblox.com"), "{query}");
        assert!(query.contains("%3Frequest%3DRequestGame%26"), "{query}");
        assert!(query.contains("%26placeId%3D606"), "{query}");
        assert!(query.contains("%26isPlayTogetherGame%3Dfalse"), "{query}");
        assert!(!query.contains("gameId"), "{query}");
        assert!(!query.contains("joinAttemptId"), "{query}");
    }

    #[test]
    fn bulk_launch_privacy_cleanup_skips_without_aborting_launch() {
        assert!(should_skip_privacy_cleanup(
            PrivacyCleanupOptions {
                cookies: true,
                local_storage: false,
                full_profile: false,
            },
            true,
        ));
        assert!(!should_skip_privacy_cleanup(
            PrivacyCleanupOptions {
                cookies: true,
                local_storage: false,
                full_profile: false,
            },
            false,
        ));
        assert!(!should_skip_privacy_cleanup(
            PrivacyCleanupOptions {
                cookies: false,
                local_storage: false,
                full_profile: false,
            },
            true,
        ));
    }

    /// Joining a specific server uses `RequestGameJob`, which is what the
    /// Roblox web client itself emits. The previous `RequestGame` + `gameId`
    /// form appears in no captured launch from any client, RM's included.
    #[test]
    fn a_job_launch_uses_the_request_game_job_form() {
        let job = "f196c5f0-f601-4244-a620-39dc62807f1c";
        let query = place_launcher_query(4_282_985_734, Some(job), None, None, None);

        assert!(query.contains("www.roblox.com"), "{query}");
        assert!(query.contains("%3Frequest%3DRequestGameJob%26"), "{query}");
        assert!(query.contains("%26placeId%3D4282985734"), "{query}");
        assert!(query.contains(&format!("%26gameId%3D{job}")), "{query}");
        assert!(query.contains("%26joinAttemptId%3D"), "{query}");
        // The job form does not carry this, and adding it would be inventing
        // a shape rather than copying an observed one.
        assert!(!query.contains("isPlayTogetherGame"), "{query}");
    }

    /// Every job launch gets its own attempt ID, the way a fresh page load
    /// would.
    #[test]
    fn each_job_launch_gets_a_fresh_join_attempt_id() {
        let job = Some("f196c5f0-f601-4244-a620-39dc62807f1c");
        assert_ne!(
            place_launcher_query(1, job, None, None, None),
            place_launcher_query(1, job, None, None, None)
        );
    }

    /// Private servers are unchanged, including the case where a job ID rides
    /// along with the link code.
    #[test]
    fn a_private_server_launch_is_unchanged() {
        let query = place_launcher_query(606, None, Some("LINK"), Some("ACCESS"), None);
        assert!(query.contains("assetgame.roblox.com"), "{query}");
        assert!(
            query.contains("%3Frequest%3DRequestPrivateGame%26"),
            "{query}"
        );
        assert!(query.contains("%26accessCode%3DACCESS"), "{query}");
        assert!(query.contains("%26linkCode%3DLINK"), "{query}");
        assert!(!query.contains("RequestGameJob"), "{query}");
    }

    #[test]
    fn a_private_server_falls_back_to_the_link_code_as_access_code() {
        let query = place_launcher_query(606, None, Some("LINK"), None, None);
        assert!(query.contains("%26accessCode%3DLINK"), "{query}");
    }

    /// A job ID alongside a link code must stay on the private-server request,
    /// not get promoted to the job form.
    #[test]
    fn a_private_server_with_a_job_id_stays_a_private_request() {
        let query = place_launcher_query(606, Some("JOB"), Some("LINK"), None, None);
        assert!(
            query.contains("%3Frequest%3DRequestPrivateGame%26"),
            "{query}"
        );
        assert!(query.contains("%26gameId%3DJOB"), "{query}");
    }

    #[test]
    fn launch_data_is_appended_once_and_accepts_a_leading_question_mark() {
        let query = place_launcher_query(606, None, None, None, Some("?vip=true"));
        assert_eq!(query.matches("%26data%3D").count(), 1, "{query}");
        assert!(query.contains("%26data%3Dvip=true"), "{query}");
    }

    #[test]
    fn launch_values_cannot_add_uri_fields() {
        let query = place_launcher_query(606, None, None, None, Some("a +b:c\t%20"));
        assert!(query.ends_with("%26data%3Da%20%2Bb:c%09%20"), "{query}");
        assert!(!query.contains('+'));

        assert!(validate_launch_identifiers(
            Some("00000000-0000-4000-8000-000000000001"),
            Some("synthetic_LINK-1"),
            None
        )
        .is_ok());
        for value in ["a+b", "a b", "a%26b", "a&b"] {
            for (job, link, access) in [
                (Some(value), None, None),
                (None, Some(value), None),
                (None, None, Some(value)),
            ] {
                let error = validate_launch_identifiers(job, link, access).unwrap_err();
                assert!(!error.to_string().contains(value));
            }
        }
    }

    // -----------------------------------------------------------------------
    // Attribution round trip
    // -----------------------------------------------------------------------

    /// The end-to-end property, minus the actual spawn: the token RM stamps
    /// into the URI is the token a reader pulls back out of the command line
    /// the URI becomes. If this breaks, every attribution silently degrades to
    /// the fallback.
    #[test]
    fn the_stamped_token_is_the_one_read_back() {
        let launchtime = next_launchtime();
        let query = place_launcher_query(606, None, None, None, None);
        let uri = format!(
            "roblox-player:1+launchmode:play\
             +gameinfo:A-TICKET\
             +launchtime:{launchtime}\
             +placelauncherurl:{query}"
        );
        // Roughly how Windows presents it on the client's command line.
        let cmdline = format!(r#""C:\Roblox\RobloxPlayerBeta.exe" {uri}"#);

        assert_eq!(
            crate::instances::parse_launchtime(&cmdline),
            Some(launchtime)
        );
        assert_eq!(
            crate::instances::classify_cmdline(Some(&cmdline)),
            crate::instances::LaunchToken::Found(launchtime)
        );
    }

    #[test]
    fn home_launch_uses_app_mode_without_a_game_destination_and_redacts_its_ticket() {
        let token = 1700000000000;
        let command = home_player_command(
            "SYNTHETIC-HOME-TICKET",
            token,
            std::path::Path::new("RobloxPlayerBeta.exe"),
            &["--fullscreen".into()],
        );
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "--app",
                "-a",
                "https://www.roblox.com/Login/Negotiate.ashx",
                "-t",
                "SYNTHETIC-HOME-TICKET",
                "--launchtime=1700000000000",
                "--fullscreen"
            ]
        );
        let line = args.join(" ");
        assert_eq!(crate::instances::parse_launchtime(&line), Some(token));
        let scrubbed = crate::redact::scrub(&line);
        assert!(!scrubbed.contains("SYNTHETIC-HOME-TICKET"));
        assert!(scrubbed.contains("-t <redacted>"));
    }

    #[test]
    fn extra_player_options_never_replace_the_game_launch_uri() {
        // the player only signs in and joins from the uri, so options must follow it
        let uri = "roblox-player:1+launchmode:play+gameinfo:SYNTHETIC-TICKET";
        let args = [
            "--globalBasicSettingsPath".to_string(),
            "synthetic settings.xml".to_string(),
        ];
        let command = player_command(uri, std::path::Path::new("RobloxPlayerBeta.exe"), &args);
        let passed: Vec<_> = command.get_args().collect();
        assert_eq!(passed, [uri, args[0].as_str(), args[1].as_str()]);
    }

    /// The launch URI carries a live authentication ticket, and it reaches the
    /// log through `debug!`. The scrubber has to catch it in the exact shape
    /// this module builds, not just in the shape its own tests use.
    #[test]
    fn the_ticket_is_scrubbed_out_of_the_uri_this_module_builds() {
        let query = place_launcher_query(606, None, None, None, None);
        let uri = format!(
            "roblox-player:1+launchmode:play+gameinfo:LIVE-TICKET-VALUE\
             +launchtime:1700000000000+placelauncherurl:{query}"
        );
        let scrubbed = crate::redact::scrub(&uri);
        assert!(!scrubbed.contains("LIVE-TICKET-VALUE"), "{scrubbed}");
        assert!(scrubbed.contains("gameinfo:<redacted>"), "{scrubbed}");
        // The rest still has to be readable or there is no point logging it.
        assert!(scrubbed.contains("launchtime:1700000000000"), "{scrubbed}");
        assert!(scrubbed.contains("placeId%3D606"), "{scrubbed}");
    }

    // -----------------------------------------------------------------------
    // Tiling calculations
    // -----------------------------------------------------------------------

    fn test_monitor(
        index: usize,
        is_primary: bool,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> MonitorGeometry {
        MonitorGeometry {
            index,
            name: format!("Monitor {index}"),
            is_primary,
            total_x: x,
            total_y: y,
            total_w: w,
            total_h: h,
            work_x: x,
            work_y: y,
            work_w: w,
            work_h: h - 40, // simulate 40px taskbar
        }
    }

    #[test]
    fn process_actions_require_the_exact_recorded_launch_token() {
        let command = "roblox-player:1+launchtime:1700000000000+placelauncherurl:https";
        assert!(matches_expected_launchtime(command, 1_700_000_000_000));
        assert!(!matches_expected_launchtime(command, 1_700_000_000_001));
        let home_command = "RobloxPlayerBeta.exe --launchtime=1700000000000";
        assert!(matches_expected_launchtime(home_command, 1_700_000_000_000));
        assert!(!matches_expected_launchtime(
            home_command,
            1_700_000_000_001
        ));
    }

    #[test]
    fn single_window_occupies_full_work_area() {
        let monitors = vec![test_monitor(0, true, 0, 0, 1920, 1080)];
        let opts = TilingOptions::default();
        let rects = calculate_tiling_rects(&monitors, 1, &opts);

        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].x, 0);
        assert_eq!(rects[0].y, 0);
        assert_eq!(rects[0].width, 1920);
        assert_eq!(rects[0].height, 1040);
    }

    #[test]
    fn two_windows_auto_split_side_by_side() {
        let monitors = vec![test_monitor(0, true, 0, 0, 1920, 1080)];
        let opts = TilingOptions::default();
        let rects = calculate_tiling_rects(&monitors, 2, &opts);

        assert_eq!(rects.len(), 2);
        assert_eq!(rects[0].width, 960);
        assert_eq!(rects[0].height, 1040);
        assert_eq!(rects[1].x, 960);
        assert_eq!(rects[1].width, 960);
    }

    #[test]
    fn three_windows_auto_centers_last_row() {
        let monitors = vec![test_monitor(0, true, 0, 0, 1920, 1080)];
        let opts = TilingOptions::default();
        let rects = calculate_tiling_rects(&monitors, 3, &opts);

        assert_eq!(rects.len(), 3);
        // Row 0: 2 windows of width 960
        assert_eq!(
            rects[0],
            WindowRect {
                x: 0,
                y: 0,
                width: 960,
                height: 520
            }
        );
        assert_eq!(
            rects[1],
            WindowRect {
                x: 960,
                y: 0,
                width: 960,
                height: 520
            }
        );
        // Row 1: 1 window centered (offset = (1920 - 960)/2 = 480)
        assert_eq!(
            rects[2],
            WindowRect {
                x: 480,
                y: 520,
                width: 960,
                height: 520
            }
        );
    }

    #[test]
    fn fixed_columns_layout() {
        let monitors = vec![test_monitor(0, true, 0, 0, 1920, 1080)];
        let opts = TilingOptions {
            target_monitor: MonitorTarget::Primary,
            layout_mode: TilingLayoutMode::FixedColumns(3),
            custom_cols: 3,
            custom_rows: 2,
            padding: 0,
        };
        let rects = calculate_tiling_rects(&monitors, 4, &opts);

        assert_eq!(rects.len(), 4);
        assert_eq!(rects[0].width, 640);
        assert_eq!(rects[0].height, 520);
        // 4th window on second row centered
        assert_eq!(rects[3].x, (1920 - 640) / 2);
        assert_eq!(rects[3].y, 520);
    }

    #[test]
    fn side_by_side_and_stacked_modes() {
        let monitors = vec![test_monitor(0, true, 0, 0, 1920, 1080)];
        let sbs_opts = TilingOptions {
            target_monitor: MonitorTarget::Primary,
            layout_mode: TilingLayoutMode::SideBySide,
            custom_cols: 2,
            custom_rows: 2,
            padding: 0,
        };
        let rects_sbs = calculate_tiling_rects(&monitors, 4, &sbs_opts);
        assert_eq!(rects_sbs.len(), 4);
        assert_eq!(rects_sbs[0].width, 480);
        assert_eq!(rects_sbs[0].height, 1040);

        let stack_opts = TilingOptions {
            target_monitor: MonitorTarget::Primary,
            layout_mode: TilingLayoutMode::Stacked,
            custom_cols: 2,
            custom_rows: 2,
            padding: 0,
        };
        let rects_stack = calculate_tiling_rects(&monitors, 4, &stack_opts);
        assert_eq!(rects_stack.len(), 4);
        assert_eq!(rects_stack[0].width, 1920);
        assert_eq!(rects_stack[0].height, 260);
    }

    #[test]
    fn multi_monitor_distribution_across_all() {
        let monitors = vec![
            test_monitor(0, true, 0, 0, 1920, 1080),
            test_monitor(1, false, 1920, 0, 2560, 1440),
        ];
        let opts = TilingOptions {
            target_monitor: MonitorTarget::All,
            layout_mode: TilingLayoutMode::Auto,
            custom_cols: 2,
            custom_rows: 2,
            padding: 0,
        };
        // 4 windows -> 2 on Mon 0, 2 on Mon 1
        let rects = calculate_tiling_rects(&monitors, 4, &opts);
        assert_eq!(rects.len(), 4);

        // First 2 on Monitor 0 (1920x1040 work area, side-by-side)
        assert_eq!(rects[0].x, 0);
        assert_eq!(rects[0].width, 960);
        assert_eq!(rects[1].x, 960);
        assert_eq!(rects[1].width, 960);

        // Next 2 on Monitor 1 (starts at x=1920, 2560x1400 work area, side-by-side)
        assert_eq!(rects[2].x, 1920);
        assert_eq!(rects[2].width, 1280);
        assert_eq!(rects[3].x, 1920 + 1280);
        assert_eq!(rects[3].width, 1280);
    }

    #[test]
    fn specific_secondary_monitor_selection() {
        let monitors = vec![
            test_monitor(0, true, 0, 0, 1920, 1080),
            test_monitor(1, false, 1920, 0, 1920, 1080),
        ];
        let opts = TilingOptions {
            target_monitor: MonitorTarget::Index(1),
            layout_mode: TilingLayoutMode::Auto,
            custom_cols: 2,
            custom_rows: 2,
            padding: 0,
        };
        let rects = calculate_tiling_rects(&monitors, 1, &opts);
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].x, 1920);
        assert_eq!(rects[0].y, 0);
        assert_eq!(rects[0].width, 1920);
        assert_eq!(rects[0].height, 1040);
    }

    #[test]
    fn padding_applies_correctly() {
        let monitors = vec![test_monitor(0, true, 0, 0, 1000, 1000)];
        let opts = TilingOptions {
            target_monitor: MonitorTarget::Primary,
            layout_mode: TilingLayoutMode::Auto,
            custom_cols: 2,
            custom_rows: 2,
            padding: 10,
        };
        let rects = calculate_tiling_rects(&monitors, 1, &opts);
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].x, 10);
        assert_eq!(rects[0].y, 10);
        assert_eq!(rects[0].width, 980);
        assert_eq!(rects[0].height, 940);
    }
}
