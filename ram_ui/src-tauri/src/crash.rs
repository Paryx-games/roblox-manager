//! the last app failure, kept for bug reports. only the time, kind, version and a
//! source file and line are recorded: never panic messages, paths or account details.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const FILE: &str = "last-crash.json";
const MAX_BYTES: u64 = 1024;

static FOLDER: OnceLock<PathBuf> = OnceLock::new();
static STARTED: OnceLock<Instant> = OnceLock::new();
static INTERFACE_FAILURES: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CrashKind {
    App,
    Interface,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashRecord {
    /// seconds since the unix epoch
    pub at: u64,
    pub kind: CrashKind,
    pub version: String,
    pub location: Option<String>,
}

pub fn install(folder: PathBuf) {
    STARTED.get_or_init(Instant::now);
    let _ = FOLDER.set(folder);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .and_then(|at| safe_location(at.file(), at.line()));
        record(CrashKind::App, location);
        previous(info);
    }));
}

pub fn record_interface_failure() {
    INTERFACE_FAILURES.fetch_add(1, Ordering::Relaxed);
    record(CrashKind::Interface, None);
}

pub fn interface_failures() -> usize {
    INTERFACE_FAILURES.load(Ordering::Relaxed)
}

pub fn uptime_seconds() -> u64 {
    STARTED
        .get()
        .map_or(0, |started| started.elapsed().as_secs())
}

pub fn last() -> Option<CrashRecord> {
    read(FOLDER.get()?)
}

fn record(kind: CrashKind, location: Option<String>) {
    let Some(folder) = FOLDER.get() else { return };
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    write(
        folder,
        &CrashRecord {
            at,
            kind,
            version: env!("CARGO_PKG_VERSION").into(),
            location,
        },
    );
}

fn write(folder: &Path, record: &CrashRecord) {
    // deliberately not atomic_write: a panic raised while its lock is held would
    // deadlock here. a torn file only reads back as no record.
    if let Ok(bytes) = serde_json::to_vec(record) {
        let _ = std::fs::write(folder.join(FILE), bytes);
    }
}

fn read(folder: &Path) -> Option<CrashRecord> {
    let path = folder.join(FILE);
    if std::fs::metadata(&path).ok()?.len() > MAX_BYTES {
        return None;
    }
    let record: CrashRecord = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let is_safe = |value: &str| {
        value.len() <= 96
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+/:".contains(&b))
    };
    (is_safe(&record.version) && record.location.as_deref().is_none_or(is_safe)).then_some(record)
}

/// build paths can name whoever compiled a dependency, so only the part after the
/// last `src` folder is kept, plus the crate folder when it is recognisably one.
fn safe_location(file: &str, line: u32) -> Option<String> {
    let parts: Vec<&str> = file.split(['/', '\\']).collect();
    let source = parts.iter().rposition(|part| *part == "src");
    let crate_name = source
        .and_then(|index| index.checked_sub(1))
        .map(|index| parts[index])
        .filter(|name| *name == "ram_core" || is_versioned_crate(name));
    let tail = match source {
        Some(index) => parts[index + 1..].join("/"),
        None => (*parts.last()?).to_string(),
    };
    let path = crate_name.map_or(tail.clone(), |name| format!("{name}/{tail}"));
    (!tail.is_empty()
        && path.len() <= 80
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-+/".contains(&b)))
    .then(|| format!("{path}:{line}"))
}

fn is_versioned_crate(name: &str) -> bool {
    name.rsplit_once('-').is_some_and(|(_, version)| {
        version.split('.').count() >= 3 && version.starts_with(|c: char| c.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locations_never_keep_build_machine_paths() {
        let registry = r"C:\Users\synthetic\.cargo\registry\src\index.crates.io-0a1b\tokio-1.2.3\src\task\mod.rs";
        assert_eq!(
            safe_location(registry, 7).as_deref(),
            Some("tokio-1.2.3/task/mod.rs:7")
        );
        assert_eq!(
            safe_location(r"C:\Users\synthetic\src\main.rs", 3).as_deref(),
            Some("main.rs:3")
        );
        assert_eq!(
            safe_location(r"ram_core\src\storage.rs", 9).as_deref(),
            Some("ram_core/storage.rs:9")
        );
        assert_eq!(
            safe_location(r"C:\synthetic folder\private name.rs", 1),
            None
        );
    }

    #[test]
    fn records_round_trip_and_unexpected_content_is_ignored() {
        let folder = std::env::temp_dir().join(format!("rm-crash-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(read(&folder), None);
        let record = CrashRecord {
            at: 1,
            kind: CrashKind::App,
            version: "9.9.9".into(),
            location: Some("main.rs:3".into()),
        };
        write(&folder, &record);
        assert_eq!(read(&folder), Some(record.clone()));
        write(
            &folder,
            &CrashRecord {
                location: Some("synthetic secret text".into()),
                ..record
            },
        );
        assert_eq!(read(&folder), None);
        std::fs::write(folder.join(FILE), b"{torn").unwrap();
        assert_eq!(read(&folder), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
