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

#[cfg(windows)]
#[test]
fn kernel_bounds_an_isolated_worker() {
    use std::{
        io::{Read, Write},
        process::{Command, Stdio},
    };
    const CHILD: &str = "OMNIPACK_QA_MEMORY_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let mut start = [0u8];
        std::io::stdin().read_exact(&mut start).unwrap();
        assert_eq!(start, [1]);
        // The child has already joined a job capped at 64 MiB of commit.
        // No pages are touched. Even a failing test releases the allocation.
        extern "system" {
            fn VirtualAlloc(
                address: *mut std::ffi::c_void,
                size: usize,
                allocation: u32,
                protection: u32,
            ) -> *mut std::ffi::c_void;
            fn VirtualFree(address: *mut std::ffi::c_void, size: usize, kind: u32) -> i32;
        }
        let memory = unsafe { VirtualAlloc(std::ptr::null_mut(), 96 << 20, 0x3000, 4) };
        if !memory.is_null() {
            unsafe {
                VirtualFree(memory, 0, 0x8000);
            }
            panic!("Kernel admitted a commit above the process limit");
        }
        println!("Windows denied the over-budget commit");
        return;
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "kernel_bounds_an_isolated_worker", "--nocapture"])
        .env(CHILD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _job = omnipack_platform::bound_worker(&child, 64 << 20, 3500).unwrap();
    child.stdin.take().unwrap().write_all(&[1]).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stdout).contains("Windows denied the over-budget commit")
    );
}
