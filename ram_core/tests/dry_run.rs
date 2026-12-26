use ram_core::storage::{atomic_swap, atomic_write, backup_path, enable_dry_run};

// its own test binary, because dry run is process-wide and cannot be undone
#[test]
fn dry_run_leaves_files_and_backups_untouched() {
    let directory = std::env::temp_dir().join(format!("ram_dry_run_{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("state.bin");
    atomic_write(&path, b"original").unwrap();

    enable_dry_run();
    atomic_write(&path, b"changed").unwrap();
    atomic_swap(&path, b"changed").unwrap();
    atomic_write(&directory.join("new.bin"), b"new").unwrap();

    assert_eq!(std::fs::read(&path).unwrap(), b"original");
    assert!(!backup_path(&path).exists());
    assert!(!directory.join("new.bin").exists());
    std::fs::remove_dir_all(directory).unwrap();
}
