use super::*;
use std::{
    ffi::{OsStr, OsString},
    fs::{File, OpenOptions},
    io,
    mem::size_of,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{PathBuf, Prefix},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{FILETIME, HANDLE},
    Storage::FileSystem::*,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

const UNAVAILABLE: u32 = FILE_ATTRIBUTE_OFFLINE
    | FILE_ATTRIBUTE_RECALL_ON_OPEN
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
    | FILE_ATTRIBUTE_REPARSE_POINT
    | FILE_ATTRIBUTE_SYSTEM;

fn denied(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

fn checked(success: i32) -> io::Result<()> {
    if success == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn from_wide_z(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())])
}

fn ticks(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

fn pair(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low)
}

fn drive_kind(value: u32) -> &'static str {
    match value {
        2 => "removable",
        3 => "fixed",
        4 => "network",
        5 => "optical",
        6 => "ram",
        _ => "unknown",
    }
}

fn internal_device(root: &str) -> io::Result<bool> {
    use windows_sys::Win32::System::{Ioctl::*, IO::DeviceIoControl};
    // Access mode zero queries device metadata without read/write access to its contents.
    let device = format!(r"\\.\{}", root.trim_end_matches('\\'));
    let file = OpenOptions::new()
        .access_mode(0)
        .share_mode(7)
        .open(device)?;
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let mut descriptor = STORAGE_DEVICE_DESCRIPTOR::default();
    let mut bytes = 0;
    checked(unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&query as *const STORAGE_PROPERTY_QUERY).cast(),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            (&mut descriptor as *mut STORAGE_DEVICE_DESCRIPTOR).cast(),
            size_of::<STORAGE_DEVICE_DESCRIPTOR>() as u32,
            &mut bytes,
            null_mut(),
        )
    })?;
    if bytes < 32
        || descriptor.RemovableMedia
        || ![BusTypeAta, BusTypeSata, BusTypeNvme, BusTypeSas].contains(&descriptor.BusType)
    {
        return Ok(false);
    }
    let mut plug = STORAGE_HOTPLUG_INFO::default();
    checked(unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            IOCTL_STORAGE_GET_HOTPLUG_INFO,
            std::ptr::null(),
            0,
            (&mut plug as *mut STORAGE_HOTPLUG_INFO).cast(),
            size_of::<STORAGE_HOTPLUG_INFO>() as u32,
            &mut bytes,
            null_mut(),
        )
    })?;
    Ok(bytes >= size_of::<STORAGE_HOTPLUG_INFO>() as u32
        && !plug.MediaRemovable
        && !plug.MediaHotplug
        && !plug.DeviceHotplug)
}
fn volume(root: String) -> Drive {
    let path = wide(OsStr::new(&root));
    let kind = drive_kind(unsafe { GetDriveTypeW(path.as_ptr()) });
    let mut result = Drive {
        root,
        label: None,
        filesystem: None,
        kind: kind.into(),
        total_bytes: None,
        available_bytes: None,
        compression_supported: None,
        read_only: None,
        accessible: false,
        auto_select: false,
    };
    // Do not trigger remote mounts, empty media prompts or network I/O during discovery.
    if !matches!(kind, "fixed" | "ram") {
        return result;
    }
    if kind == "fixed" {
        result.auto_select = internal_device(&result.root).unwrap_or(false);
    }
    let mut label = [0u16; 261];
    let mut fs = [0u16; 261];
    let mut flags = 0;
    if unsafe {
        GetVolumeInformationW(
            path.as_ptr(),
            label.as_mut_ptr(),
            label.len() as u32,
            null_mut(),
            null_mut(),
            &mut flags,
            fs.as_mut_ptr(),
            fs.len() as u32,
        )
    } != 0
    {
        result.label = Some(from_wide_z(&label));
        result.filesystem = Some(from_wide_z(&fs));
        result.compression_supported = Some(flags & 0x10 != 0); // FILE_FILE_COMPRESSION
        result.read_only = Some(flags & 0x80000 != 0); // FILE_READ_ONLY_VOLUME
    }
    let mut free = 0;
    let mut total = 0;
    if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, null_mut()) } != 0 {
        result.available_bytes = Some(free);
        result.total_bytes = Some(total);
        result.accessible = true;
    }
    result
}

pub fn drives() -> io::Result<Vec<Drive>> {
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((0..26)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| volume(format!("{}:\\", char::from(b'A' + i))))
        .collect())
}

fn disk_counters() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::Performance::*;
    unsafe {
        let mut query = null_mut();
        if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
            return None;
        }
        let read = wide(OsStr::new(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec"));
        let write = wide(OsStr::new(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec"));
        let mut counters = [null_mut(); 2];
        let result = (|| {
            for (counter, name) in counters.iter_mut().zip([read, write]) {
                if PdhAddEnglishCounterW(query, name.as_ptr(), 0, counter) != 0 {
                    return None;
                }
            }
            if PdhCollectQueryData(query) != 0 {
                return None;
            }
            let mut totals = [0; 2];
            for (out, counter) in totals.iter_mut().zip(counters) {
                let mut raw: PDH_RAW_COUNTER = std::mem::zeroed();
                if PdhGetRawCounterValue(counter, null_mut(), &mut raw) != 0 || raw.CStatus > 1 {
                    return None;
                }
                *out = u64::try_from(raw.FirstValue).ok()?;
            }
            Some((totals[0], totals[1]))
        })();
        PdhCloseQuery(query);
        result
    }
}
pub fn telemetry() -> io::Result<Telemetry> {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    checked(unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) })?;
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    checked(unsafe { GlobalMemoryStatusEx(&mut memory) })?;
    static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let epoch = EPOCH.get_or_init(std::time::Instant::now);
    let disk = disk_counters();
    Ok(Telemetry {
        sample_ms: epoch.elapsed().as_secs_f64() * 1000.,
        disk_read_bytes: disk.map(|v| v.0),
        disk_write_bytes: disk.map(|v| v.1),
        idle_100ns: ticks(idle),
        kernel_100ns: ticks(kernel),
        user_100ns: ticks(user),
        total_memory_bytes: memory.ullTotalPhys,
        available_memory_bytes: memory.ullAvailPhys,
        logical_processors: std::thread::available_parallelism()?.get(),
    })
}

/// Accept drive-letter paths, including the verbatim form used by Rust canonicalize.
/// Retain the path's exact case so per-directory NTFS case sensitivity cannot cross scope.
fn local_path(path: &Path) -> io::Result<PathBuf> {
    if excluded(path) {
        return Err(denied("Protected or ambiguous path"));
    }
    let absolute = std::path::absolute(path)?;
    let mut parts = absolute.components();
    let letter = match parts.next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::Disk(c) | Prefix::VerbatimDisk(c) => c.to_ascii_uppercase(),
            _ => return Err(denied("Only drive-letter paths are supported")),
        },
        _ => return Err(denied("Expected a local drive path")),
    };
    if parts.next() != Some(Component::RootDir) {
        return Err(denied("Expected an absolute drive path"));
    }
    let mut plain = PathBuf::from(format!("{}:\\", char::from(letter)));
    for part in parts {
        match part {
            Component::Normal(name) => {
                let lower = name.to_string_lossy().to_ascii_lowercase();
                let base = lower.split('.').next().unwrap_or("");
                if matches!(base, "nul" | "con" | "prn" | "aux" | "conin$" | "conout$")
                    || ((base.starts_with("com") || base.starts_with("lpt"))
                        && matches!(
                            &base[3..],
                            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                        ))
                {
                    return Err(denied("DOS devices are excluded"));
                }
                plain.push(name);
            }
            _ => return Err(denied("Expected normal filesystem components")),
        }
    }
    if excluded(&plain) {
        return Err(denied("Protected or ambiguous path"));
    }
    Ok(plain)
}

fn validate_chain(path: &Path) -> io::Result<()> {
    let mut chain: Vec<_> = path.ancestors().collect();
    chain.reverse();
    let root = wide(chain[0].as_os_str());
    if !matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3 | 6) {
        return Err(denied("An authorized local volume is required"));
    }
    // The root of a Windows volume itself often carries the system attribute.
    for component in chain.iter().skip(1) {
        if std::fs::symlink_metadata(component)?.file_attributes() & UNAVAILABLE != 0 {
            return Err(denied(
                "System, offline, placeholder and reparse items are excluded",
            ));
        }
    }
    Ok(())
}

fn final_path(handle: HANDLE) -> io::Result<PathBuf> {
    let size = unsafe { GetFinalPathNameByHandleW(handle, null_mut(), 0, 0) };
    if size == 0 {
        return Err(io::Error::last_os_error());
    }
    if size > 32768 {
        return Err(denied("Final name exceeds the Windows path bound"));
    }
    let mut name = vec![0u16; size as usize];
    let used = unsafe { GetFinalPathNameByHandleW(handle, name.as_mut_ptr(), size, 0) };
    if used == 0 {
        return Err(io::Error::last_os_error());
    }
    if used >= size {
        return Err(denied("File name changed during inspection"));
    }
    local_path(Path::new(&OsString::from_wide(&name[..used as usize])))
}

pub fn validate_directory(path: &Path) -> io::Result<()> {
    validate_chain(&local_path(path)?)
}

fn open_checked(root: &Path, path: &Path, mode: Mode) -> io::Result<File> {
    let root = local_path(root)?;
    let path = local_path(path)?;
    if !path.starts_with(&root) {
        return Err(denied("File lies outside approved scope"));
    }
    validate_chain(&path)?;
    let mut options = OpenOptions::new();
    match mode {
        Mode::Attributes => {
            options
                .access_mode(FILE_READ_ATTRIBUTES)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE);
        }
        Mode::Recycle => {
            options
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE);
        }
        Mode::Read => {
            options.read(true).share_mode(FILE_SHARE_READ);
        }
        #[cfg(feature = "experimental-ntfs")]
        Mode::Write => {
            options.read(true).write(true).share_mode(0);
        }
    }
    let file = options
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL)
        .open(&path)?;
    let handle = file.as_raw_handle();
    if unsafe { GetFileType(handle) } != FILE_TYPE_DISK
        || file.metadata()?.file_attributes() & (UNAVAILABLE | FILE_ATTRIBUTE_DIRECTORY) != 0
        || final_path(handle)? != path
    {
        return Err(denied(
            "Unsupported file, changed path or redirected target",
        ));
    }
    Ok(file)
}

enum Mode {
    Recycle,
    Attributes,
    Read,
    #[cfg(feature = "experimental-ntfs")]
    Write,
}

pub fn open_read(root: &Path, path: &Path) -> io::Result<File> {
    open_checked(root, path, Mode::Read)
}

pub fn inspect(path: &Path) -> io::Result<FileFacts> {
    file_facts(&open_checked(path, path, Mode::Attributes)?)
}

pub fn file_facts(file: &File) -> io::Result<FileFacts> {
    let handle = file.as_raw_handle();
    let mut basic = BY_HANDLE_FILE_INFORMATION::default();
    checked(unsafe { GetFileInformationByHandle(handle, &mut basic) })?;
    let attributes = basic.dwFileAttributes;
    let compressed = attributes & FILE_ATTRIBUTE_COMPRESSED != 0;
    let allocated: i64 = if compressed || attributes & FILE_ATTRIBUTE_SPARSE_FILE != 0 {
        let mut info = FILE_COMPRESSION_INFO::default();
        checked(unsafe {
            GetFileInformationByHandleEx(
                handle,
                FileCompressionInfo,
                (&mut info as *mut FILE_COMPRESSION_INFO).cast(),
                size_of::<FILE_COMPRESSION_INFO>() as u32,
            )
        })?;
        info.CompressedFileSize
    } else {
        let mut info = FILE_STANDARD_INFO::default();
        checked(unsafe {
            GetFileInformationByHandleEx(
                handle,
                FileStandardInfo,
                (&mut info as *mut FILE_STANDARD_INFO).cast(),
                size_of::<FILE_STANDARD_INFO>() as u32,
            )
        })?;
        info.AllocationSize
    };
    let allocated_bytes =
        u64::try_from(allocated).map_err(|_| denied("Invalid allocated byte count"))?;
    Ok(FileFacts {
        identity: Identity {
            volume_serial: basic.dwVolumeSerialNumber,
            file_index: pair(basic.nFileIndexHigh, basic.nFileIndexLow),
        },
        logical_bytes: pair(basic.nFileSizeHigh, basic.nFileSizeLow),
        allocated_bytes,
        attributes,
        links: basic.nNumberOfLinks,
        modified_100ns: ticks(basic.ftLastWriteTime),
        compressed,
    })
}

pub use file_facts as facts;

#[cfg(not(feature = "experimental-ntfs"))]
pub fn set_compression(
    _: &Path,
    _: &Path,
    _: bool,
    _: &FileFacts,
    _: &mut File,
) -> io::Result<Change> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Native changes require the experimental-ntfs build feature",
    ))
}

#[cfg(feature = "experimental-ntfs")]
mod native;
#[cfg(feature = "experimental-ntfs")]
pub use native::{
    compress_wof_copy, review_native, review_native_sha, set_compression, set_compression_verified,
};

pub fn cleanup_handle(path: &Path) -> io::Result<File> {
    let p = local_path(path)?;
    let profile =
        std::env::var_os("USERPROFILE").ok_or_else(|| denied("User profile unavailable"))?;
    let base = local_path(Path::new(&profile))?;
    if !["Documents", "Downloads", "Desktop"]
        .iter()
        .any(|n| p.starts_with(base.join(n)))
        || crate::temporary_kind(&p).is_none()
    {
        return Err(denied(
            "Only reviewed temporary files or incomplete downloads in Documents, Downloads or Desktop can be recycled",
        ));
    }
    let root = wide(
        p.ancestors()
            .last()
            .ok_or_else(|| denied("No volume"))?
            .as_os_str(),
    );
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3
    /* DRIVE_FIXED */
    {
        return Err(denied("Only a fixed local volume is supported"));
    }
    let file = open_checked(&p, &p, Mode::Recycle)?;
    let facts = file_facts(&file)?;
    if facts.links != 1
        || facts.attributes
            & (FILE_ATTRIBUTE_READONLY
                | FILE_ATTRIBUTE_HIDDEN
                | FILE_ATTRIBUTE_ENCRYPTED
                | FILE_ATTRIBUTE_SPARSE_FILE)
            != 0
        || !file
            .metadata()?
            .modified()?
            .elapsed()
            .is_ok_and(|v| v.as_secs() >= 30 * 86400)
    {
        return Err(denied("Temporary file is no longer eligible"));
    }
    Ok(file)
}
pub fn recycle_guarded(file: &File, path: &Path) -> io::Result<()> {
    extern "C" {
        fn omni_recycle(path: *const u16, file: HANDLE) -> i32;
    }
    let name = wide(path.as_os_str());
    // COM apartment and shell operation run together on a fresh worker.
    let duplicate = file.try_clone()?;
    let code = std::thread::spawn(move || unsafe {
        omni_recycle(name.as_ptr(), duplicate.as_raw_handle())
    })
    .join()
    .map_err(|_| io::Error::other("Recycle worker interrupted"))?;
    // The Shell may report COPYENGINE_S_DONT_PROCESS_CHILDREN for a successfully
    // recycled file. Verify the pinned file's new location, even on S_OK.
    if code < 0 {
        return Err(io::Error::other(format!(
            "Recycle Bin operation unavailable or skipped (HRESULT {code:#010x})"
        )));
    }
    let mut new_path = vec![0; 32768];
    let used = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            new_path.as_mut_ptr(),
            new_path.len() as u32,
            0,
        )
    };
    if used == 0 || used as usize >= new_path.len() {
        return Err(io::Error::other("Review the verified backup and Recycle Bin. Windows could not confirm the resulting location"));
    }
    let moved = PathBuf::from(OsString::from_wide(&new_path[..used as usize]));
    if !moved
        .components()
        .nth(2)
        .is_some_and(|c| c.as_os_str().eq_ignore_ascii_case("$Recycle.Bin"))
        || path.try_exists()?
    {
        return Err(io::Error::other(
            "Review the verified backup and Recycle Bin. Windows could not confirm recycling",
        ));
    }
    Ok(())
}

pub fn bound_worker(
    child: &std::process::Child,
    bytes: usize,
    cpu_rate: u32,
) -> std::io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
    extern "C" {
        fn omni_bound_worker(
            process: RawHandle,
            bytes: usize,
            cpu: u32,
            out: *mut RawHandle,
        ) -> u32;
    }
    let mut job = std::ptr::null_mut();
    // The child remains alive through assignment. A successful call transfers one owned handle.
    let error = unsafe { omni_bound_worker(child.as_raw_handle(), bytes, cpu_rate, &mut job) };
    if error != 0 {
        return Err(std::io::Error::from_raw_os_error(error as i32));
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(job) })
}
