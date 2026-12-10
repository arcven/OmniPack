#![cfg(windows)]
use omnipack_platform::*;
use std::{
    fs::{self, OpenOptions},
    io,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

fn fixture() -> tempfile::TempDir {
    let root = std::env::var_os("OMNIPACK_TEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    tempfile::Builder::new()
        .prefix("omnipack-fixture-")
        .tempdir_in(root)
        .unwrap()
}

#[test]
fn discovers_volumes_and_reads_real_counters() {
    assert!(drives()
        .unwrap()
        .iter()
        .any(|d| d.kind == "fixed" && d.accessible));
    let first = telemetry().unwrap();
    std::thread::sleep(Duration::from_millis(150));
    let second = telemetry().unwrap();
    assert!(second.total_memory_bytes >= second.available_memory_bytes);
    assert!(second.logical_processors > 0);
    assert!((0.0..=100.0).contains(&second.cpu_percent_since(&first).unwrap()));
    assert!(first.cpu_percent_since(&first).is_none());
}

#[test]
fn inspects_unicode_and_hardlinks_without_opening_locked_files() -> io::Result<()> {
    let temp = fixture();
    let path = temp.path().join("分析-β.csv");
    let second = temp.path().join("alias.csv");
    fs::write(&path, vec![65; 32768])?;
    fs::hard_link(&path, &second)?;
    assert_eq!(inspect(&path)?.identity, inspect(&second)?.identity);
    assert_eq!(inspect(&path)?.links, 2);
    let open = open_read(temp.path(), &path)?;
    assert_eq!(file_facts(&open)?.logical_bytes, 32768);
    drop(open);
    let _locked = OpenOptions::new().write(true).share_mode(0).open(&path)?;
    assert!(open_read(temp.path(), &path).is_err());
    Ok(())
}

#[test]
fn rejects_escapes_and_ambiguous_paths() -> io::Result<()> {
    let temp = fixture();
    let allowed = temp.path().join("allowed");
    fs::create_dir(&allowed)?;
    let excluded_file = temp.path().join("outside.txt");
    fs::write(&excluded_file, b"fixture")?;
    assert!(open_read(&allowed, &excluded_file).is_err());
    assert!(excluded(&allowed.join("..").join("outside.txt")));
    for path in [
        "Windows/System32",
        ".ssh/private",
        "notes.txt:data",
        ".env",
        "keystore.pfx",
    ] {
        assert!(excluded(Path::new(path)));
    }
    let target = temp.path().join("other");
    fs::create_dir(&target)?;
    fs::write(target.join("entry.txt"), b"fixture")?;
    let alias = allowed.join("redirect");
    junction::create(&target, &alias)?;
    assert!(open_read(&allowed, &alias.join("entry.txt")).is_err());
    junction::delete(&alias)?;
    Ok(())
}

#[test]
#[cfg(feature = "experimental-ntfs")]
#[ignore = "requires writable NTFS and OMNIPACK_TEST_DIR under the current user's Documents"]
fn ntfs_round_trip_and_exclusions() -> io::Result<()> {
    let temp = fixture();
    let path = temp.path().join("精度-β.txt");
    let data = vec![b'x'; 2 * 1024 * 1024];
    fs::write(&path, &data)?;
    let journal_path = temp.path().join("operation.jsonl");
    let mut journal = OpenOptions::new()
        .read(true)
        .append(true)
        .create_new(true)
        .open(&journal_path)?;
    let before = inspect(&path)?;
    assert!(
        !before.compressed,
        "Fixture directory must start uncompressed"
    );
    let compressed = set_compression(temp.path(), &path, true, &before, &mut journal)?;
    assert!(compressed.after.allocated_bytes < before.allocated_bytes);
    assert_eq!(compressed.sha256, compressed.restored_sha256);
    assert_eq!(fs::read(&path)?, data);
    assert!(set_compression(temp.path(), &path, false, &before, &mut journal).is_err());
    let restored = set_compression(temp.path(), &path, false, &inspect(&path)?, &mut journal)?;
    assert!(!restored.after.compressed);
    assert_eq!(restored.sha256, compressed.sha256);
    assert_eq!(fs::read(&path)?, data);
    let hardlink = temp.path().join("alias.txt");
    fs::hard_link(&path, &hardlink)?;
    assert!(set_compression(temp.path(), &path, true, &inspect(&path)?, &mut journal).is_err());
    let journal_records: Vec<serde_json::Value> = fs::read_to_string(&journal_path)?
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    assert_eq!(journal_records.len(), 4);
    assert_eq!(journal_records[0]["event"], "prepared");
    assert_eq!(journal_records[1]["event"], "verified");
    println!(
        "Logical bytes {}; allocated bytes before {}, compressed {}, restored {}; SHA-256 {}",
        before.logical_bytes,
        before.allocated_bytes,
        compressed.after.allocated_bytes,
        restored.after.allocated_bytes,
        restored.sha256
    );
    Ok(())
}
