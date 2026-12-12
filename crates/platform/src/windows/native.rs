use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Seek, SeekFrom, Write},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::System::{Ioctl::FSCTL_SET_COMPRESSION, IO::DeviceIoControl};

fn digest(file: &mut File) -> io::Result<String> {
    file.rewind()?;
    let mut sha = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        sha.update(&buf[..read]);
    }
    Ok(format!("{:x}", sha.finalize()))
}

fn append(journal: &mut File, event: Value) -> io::Result<()> {
    let mut record = serde_json::to_vec(&event)?;
    record.push(b'\n');
    journal.seek(SeekFrom::End(0))?;
    journal.write_all(&record)?;
    journal.sync_all()
}

fn modification_scope(path: &Path) -> io::Result<()> {
    let profile =
        std::env::var_os("USERPROFILE").ok_or_else(|| denied("User profile unavailable"))?;
    let profile = local_path(Path::new(&profile))?;
    let in_user_folder = [
        "Documents",
        "Downloads",
        "Desktop",
        "Pictures",
        "Videos",
        "Music",
    ]
    .iter()
    .any(|name| path.starts_with(profile.join(name)));
    let ext = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    if !in_user_folder
        || !matches!(
            ext.as_str(),
            "txt" | "csv" | "tsv" | "json" | "xml" | "md" | "log"
        )
    {
        return Err(denied(
            "Experimental native changes are limited to ordinary text data in user folders",
        ));
    }
    Ok(())
}

pub fn review_native(path: &Path) -> io::Result<FileFacts> {
    let path = local_path(path)?;
    modification_scope(&path)?;
    let file = open_checked(&path, &path, Mode::Read)?;
    validate_volume(&file, &path)?;
    let facts = file_facts(&file)?;
    if facts.links != 1
        || facts.attributes
            & (FILE_ATTRIBUTE_ENCRYPTED
                | FILE_ATTRIBUTE_SPARSE_FILE
                | FILE_ATTRIBUTE_READONLY
                | FILE_ATTRIBUTE_HIDDEN)
            != 0
    {
        return Err(denied("File is ineligible for an in-place NTFS change"));
    }
    Ok(facts)
}

pub fn review_native_sha(path: &Path) -> io::Result<(FileFacts, String)> {
    let expected = review_native(path)?;
    let mut file = open_checked(path, path, Mode::Read)?;
    if file_facts(&file)? != expected {
        return Err(denied("File changed during review"));
    }
    Ok((expected, digest(&mut file)?))
}

fn validate_volume(file: &File, path: &Path) -> io::Result<()> {
    let mut fs = [0u16; 261];
    let mut flags = 0;
    checked(unsafe {
        GetVolumeInformationByHandleW(
            file.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            &mut flags,
            fs.as_mut_ptr(),
            fs.len() as u32,
        )
    })?;
    if from_wide_z(&fs) != "NTFS" || flags & 0x10 == 0 || flags & 0x80000 != 0 {
        return Err(denied(
            "A writable NTFS volume with per-file compression is required",
        ));
    }
    let root = wide(
        path.ancestors()
            .last()
            .ok_or_else(|| denied("Missing volume root"))?
            .as_os_str(),
    );
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
        return Err(denied("Only fixed local volumes are eligible"));
    }
    Ok(())
}

#[cfg(test)]
thread_local! {
    static FAIL_AFTER_CHANGE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn set_and_check(
    file: &mut File,
    enabled: bool,
    before: &FileFacts,
    original: &str,
) -> io::Result<Change> {
    let format: u16 = if enabled {
        COMPRESSION_FORMAT_DEFAULT
    } else {
        COMPRESSION_FORMAT_NONE
    };
    let mut returned = 0;
    checked(unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            FSCTL_SET_COMPRESSION,
            (&format as *const u16).cast(),
            size_of::<u16>() as u32,
            null_mut(),
            0,
            &mut returned,
            null_mut(),
        )
    })?;
    file.sync_all()?;
    #[cfg(test)]
    if FAIL_AFTER_CHANGE.with(|flag| flag.replace(false)) {
        return Err(io::Error::other(
            "Simulated post-change verification failure",
        ));
    }
    let after = file_facts(file)?;
    let restored_sha256 = digest(file)?;
    if after.compressed != enabled
        || after.identity != before.identity
        || after.logical_bytes != before.logical_bytes
        || restored_sha256 != original
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Native state or content verification failed; inspect journal and original",
        ));
    }
    Ok(Change {
        before: before.clone(),
        after,
        sha256: original.to_owned(),
        restored_sha256,
    })
}

/// Apply one reviewed file change. The caller owns a dedicated local append-only
/// journal opened for this job. No worker, UI or timer may call this implicitly.
pub fn set_compression(
    root: &Path,
    path: &Path,
    enabled: bool,
    expected: &FileFacts,
    journal: &mut File,
) -> io::Result<Change> {
    set_compression_verified(root, path, enabled, expected, None, journal)
}
pub fn set_compression_verified(
    root: &Path,
    path: &Path,
    enabled: bool,
    expected: &FileFacts,
    expected_sha: Option<&str>,
    journal: &mut File,
) -> io::Result<Change> {
    let path = local_path(path)?;
    modification_scope(&path)?;
    let mut file = open_checked(root, &path, Mode::Write)?;
    validate_volume(&file, &path)?;
    let before = file_facts(&file)?;
    if expected != &before {
        return Err(denied(
            "File changed since review; rescan and obtain fresh approval",
        ));
    }
    if before.compressed == enabled {
        return Err(denied("File is already in the requested compression state"));
    }
    if before.links != 1
        || before.attributes
            & (FILE_ATTRIBUTE_ENCRYPTED
                | FILE_ATTRIBUTE_SPARSE_FILE
                | FILE_ATTRIBUTE_READONLY
                | FILE_ATTRIBUTE_HIDDEN)
            != 0
    {
        return Err(denied(
            "Hard-linked, encrypted, sparse, read-only or hidden file",
        ));
    }
    let parent = path
        .parent()
        .ok_or_else(|| denied("Missing file directory"))?;
    let mut free = 0;
    checked(unsafe {
        GetDiskFreeSpaceExW(
            wide(parent.as_os_str()).as_ptr(),
            &mut free,
            null_mut(),
            null_mut(),
        )
    })?;
    // Keep expansion headroom even during compression so the reverse operation is possible now.
    if free < before.logical_bytes.saturating_add(1024 * 1024) {
        return Err(io::Error::other(
            "Insufficient free space to reserve one logical file plus 1 MiB",
        ));
    }
    let original = digest(&mut file)?;
    if expected_sha.is_some_and(|v| v != original) {
        return Err(denied("Content changed since review"));
    }
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let op = format!(
        "{:x}-{:x}-{:x}",
        before.identity.volume_serial, before.identity.file_index, at
    );
    append(
        journal,
        json!({"version":1,"operation":op,"event":"prepared","unix_ns":at.to_string(),
        "path":path,"requested_compressed":enabled,"before":before,"sha256":original}),
    )?;
    let outcome = set_and_check(&mut file, enabled, &before, &original);
    let event = match &outcome {
        Ok(change) => json!({"version":1,"operation":op,"event":"verified","change":change}),
        Err(error) => {
            let rollback = match file_facts(&file) {
                Ok(current)
                    if current.identity == before.identity
                        && current.compressed != before.compressed
                        && digest(&mut file).is_ok_and(|s| s == original) =>
                {
                    set_and_check(&mut file, before.compressed, &before, &original)
                        .map(|_| "Restored previous attribute")
                        .unwrap_or("Rollback failed")
                }
                _ => "No verified attribute change to reverse",
            };
            json!({"version":1,"operation":op,"event":"failed","error":error.to_string(),"rollback":rollback})
        }
    };
    append(journal, event).map_err(|error| {
        io::Error::other(format!(
            "Operation attempted; journal finalization failed: {error}"
        ))
    })?;
    outcome
}

/// The caller supplies a fresh, unpublished copy in a pinned destination directory.
pub fn compress_wof_copy(file: &mut File, path: &Path) -> io::Result<(u64, u64)> {
    validate_volume(file, path)?;
    let before = file_facts(file)?;
    if before.links != 1
        || before.attributes
            & (UNAVAILABLE
                | FILE_ATTRIBUTE_ENCRYPTED
                | FILE_ATTRIBUTE_SPARSE_FILE
                | FILE_ATTRIBUTE_COMPRESSED)
            != 0
    {
        return Err(denied(
            "WOF requires a new ordinary file on a writable local NTFS volume",
        ));
    }
    let info = WOF_FILE_COMPRESSION_INFO_V1 {
        Algorithm: FILE_PROVIDER_COMPRESSION_LZX,
        Flags: 0,
    };
    let rc = unsafe {
        WofSetFileDataLocation(
            file.as_raw_handle(),
            WOF_PROVIDER_FILE,
            (&info as *const WOF_FILE_COMPRESSION_INFO_V1).cast(),
            size_of::<WOF_FILE_COMPRESSION_INFO_V1>() as u32,
        )
    };
    if rc < 0 {
        return Err(io::Error::other(format!(
            "WOF file provider unavailable: HRESULT {rc:#010x}"
        )));
    }
    let (mut external, mut provider) = (0, 0);
    let rc = unsafe {
        WofIsExternalFile(
            wide(path.as_os_str()).as_ptr(),
            &mut external,
            &mut provider,
            null_mut(),
            null_mut(),
        )
    };
    if rc < 0 || provider != WOF_PROVIDER_FILE || external == 0 {
        return Err(io::Error::other("WOF provider verification failed"));
    }
    // WOF stores compressed data in an alternate stream. Include its allocation.
    let mut buffer = vec![0u64; 8192];
    checked(unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileStreamInfo,
            buffer.as_mut_ptr().cast(),
            (buffer.len() * 8) as u32,
        )
    })?;
    let mut offset = 0usize;
    let mut allocated = 0u64;
    let capacity = buffer.len() * 8;
    loop {
        if offset + 24 > capacity {
            return Err(io::Error::other("Invalid stream information"));
        }
        let ptr = unsafe { buffer.as_ptr().cast::<u8>().add(offset) };
        let next = unsafe { ptr.cast::<u32>().read_unaligned() } as usize;
        let allocation = unsafe { ptr.add(16).cast::<i64>().read_unaligned() };
        allocated = allocated
            .checked_add(u64::try_from(allocation).map_err(io::Error::other)?)
            .ok_or_else(|| io::Error::other("Allocation overflow"))?;
        if next == 0 {
            break;
        }
        if next < 24 {
            return Err(io::Error::other("Invalid stream record"));
        }
        offset += next;
    }
    Ok((before.allocated_bytes, allocated))
}

#[cfg(test)]
#[test]
#[ignore = "Changes the NTFS compression attribute of one disposable text fixture"]
fn rolls_back_after_driver_success_and_verification_error() {
    let base = std::env::var_os("OMNIPACK_TEST_DIR").expect("Set a disposable NTFS test directory");
    let dir = tempfile::tempdir_in(base).unwrap();
    let file = dir.path().join("rollback.txt");
    std::fs::write(&file, vec![b'A'; 2 << 20]).unwrap();
    let (before, sha) = review_native_sha(&file).unwrap();
    assert!(!before.compressed);
    let log = dir.path().join("change.jsonl");
    let mut journal = File::create_new(&log).unwrap();
    FAIL_AFTER_CHANGE.with(|flag| flag.set(true));
    let error =
        set_compression_verified(dir.path(), &file, true, &before, Some(&sha), &mut journal)
            .unwrap_err();
    assert!(error.to_string().contains("Simulated post-change"));
    drop(journal);
    let (after, check) = review_native_sha(&file).unwrap();
    assert_eq!(sha, check);
    assert_eq!(before.identity, after.identity);
    assert_eq!(before.compressed, after.compressed);
    let events = std::fs::read_to_string(log).unwrap();
    let last: Value = serde_json::from_str(events.lines().last().unwrap()).unwrap();
    assert_eq!(last["event"], "failed");
    assert_eq!(last["rollback"], "Restored previous attribute");
}
