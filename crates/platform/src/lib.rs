//! Windows file and volume measurements. Native writes require an explicit build feature.
use serde::{Deserialize, Serialize};
use std::path::{Component, Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Drive {
    pub root: String,
    pub label: Option<String>,
    pub filesystem: Option<String>,
    pub kind: String,
    pub total_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
    pub compression_supported: Option<bool>,
    pub read_only: Option<bool>,
    pub accessible: bool,
    pub auto_select: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Telemetry {
    pub sample_ms: f64,
    pub disk_read_bytes: Option<u64>,
    pub disk_write_bytes: Option<u64>,
    pub idle_100ns: u64,
    pub kernel_100ns: u64,
    pub user_100ns: u64,
    pub total_memory_bytes: u64,
    pub available_memory_bytes: u64,
    pub logical_processors: usize,
}

impl Telemetry {
    pub fn disk_rates_since(&self, earlier: &Self) -> Option<(f64, f64)> {
        let seconds = (self.sample_ms - earlier.sample_ms) / 1000.;
        if seconds <= 0. {
            return None;
        }
        Some((
            self.disk_read_bytes?
                .checked_sub(earlier.disk_read_bytes?)? as f64
                / seconds,
            self.disk_write_bytes?
                .checked_sub(earlier.disk_write_bytes?)? as f64
                / seconds,
        ))
    }
    /// Kernel time includes idle time. Two distinct samples are required.
    pub fn cpu_percent_since(&self, earlier: &Self) -> Option<f64> {
        let idle = self.idle_100ns.checked_sub(earlier.idle_100ns)?;
        let total = self
            .kernel_100ns
            .checked_sub(earlier.kernel_100ns)?
            .checked_add(self.user_100ns.checked_sub(earlier.user_100ns)?)?;
        let busy = total.checked_sub(idle)?;
        (total > 0).then(|| 100.0 * busy as f64 / total as f64)
    }
}

#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub volume_serial: u32,
    pub file_index: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFacts {
    pub identity: Identity,
    pub logical_bytes: u64,
    pub allocated_bytes: u64,
    pub attributes: u32,
    pub links: u32,
    pub modified_100ns: u64,
    pub compressed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Change {
    pub before: FileFacts,
    pub after: FileFacts,
    pub sha256: String,
    pub restored_sha256: String,
}

/// Conservative directory and file exclusions applied throughout each path.
pub fn excluded(path: &Path) -> bool {
    path.components().any(|part| match part {
        Component::ParentDir => true,
        Component::Normal(name) => {
            let name = name.to_string_lossy().to_ascii_lowercase();
            name.contains(':')
                || name.contains('\0')
                || name.ends_with(['.', ' '])
                || matches!(
                    name.as_str(),
                    "windows"
                        | "windows.old"
                        | "program files"
                        | "program files (x86)"
                        | "programdata"
                        | "system volume information"
                        | "recovery"
                        | "$recycle.bin"
                        | "efi"
                        | "boot"
                        | "appdata"
                        | "msocache"
                        | "windowsapps"
                        | "system32"
                        | "winsxs"
                        | "pagefile.sys"
                        | "swapfile.sys"
                        | "hiberfil.sys"
                        | "ntuser.dat"
                        | "easyanticheat"
                        | "easyanticheat_eos"
                        | "battleye"
                        | "riot vanguard"
                        | "faceit ac"
                        | ".ssh"
                        | ".gnupg"
                        | ".aws"
                        | ".azure"
                        | ".kube"
                        | ".codex"
                        | ".git"
                        | "credentials"
                        | "login data"
                        | "local state"
                        | "wallet.dat"
                        | "web data"
                        | "cookies"
                        | "logins.json"
                        | "key4.db"
                        | "places.sqlite"
                        | "bcd"
                        | ".env"
                )
                || name.starts_with(".env.")
                || matches!(
                    name.rsplit('.').next(),
                    Some(
                        "exe"
                            | "dll"
                            | "sys"
                            | "reg"
                            | "hiv"
                            | "db"
                            | "sqlite"
                            | "sqlite3"
                            | "edb"
                            | "db-wal"
                            | "db-shm"
                            | "pem"
                            | "pfx"
                            | "key"
                            | "kdbx"
                    )
                )
        }
        _ => false,
    })
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod unavailable {
    use super::*;
    use std::{fs::File, io};
    fn unsupported<T>() -> io::Result<T> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Windows storage API unavailable",
        ))
    }
    pub fn drives() -> io::Result<Vec<Drive>> {
        unsupported()
    }
    pub fn telemetry() -> io::Result<Telemetry> {
        unsupported()
    }
    pub fn inspect(_: &Path) -> io::Result<FileFacts> {
        unsupported()
    }
    #[cfg(feature = "experimental-ntfs")]
    pub fn review_native(_: &Path) -> io::Result<FileFacts> {
        unsupported()
    }
    #[cfg(feature = "experimental-ntfs")]
    pub fn review_native_sha(_: &Path) -> io::Result<(FileFacts, String)> {
        unsupported()
    }
    #[cfg(feature = "experimental-ntfs")]
    pub fn set_compression_verified(
        _: &Path,
        _: &Path,
        _: bool,
        _: &FileFacts,
        _: Option<&str>,
        _: &mut File,
    ) -> io::Result<Change> {
        unsupported()
    }
    pub fn validate_directory(_: &Path) -> io::Result<()> {
        unsupported()
    }
    pub fn facts(_: &File) -> io::Result<FileFacts> {
        unsupported()
    }
    pub use facts as file_facts;
    pub fn open_read(_: &Path, _: &Path) -> io::Result<File> {
        unsupported()
    }
    pub fn set_compression(
        _: &Path,
        _: &Path,
        _: bool,
        _: &FileFacts,
        _: &mut File,
    ) -> io::Result<Change> {
        unsupported()
    }
}
#[cfg(not(windows))]
pub use unavailable::*;

/// Recognize unfinished browser transfers only in the user's Downloads tree.
pub fn temporary_kind(path: &std::path::Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "tmp" | "temp" => Some("Temporary file"),
        "crdownload" | "part"
            if std::env::var_os("USERPROFILE").is_some_and(|p| {
                path.starts_with(std::path::PathBuf::from(p).join("Downloads"))
            }) =>
        {
            Some("Unfinished download")
        }
        _ => None,
    }
}

#[derive(Default, Clone, Copy, Serialize)]
pub struct WorkerUsage {
    pub private_bytes: u64,
    pub io_bytes: u64,
    pub cpu_100ns: u64,
}
#[cfg(not(windows))]
pub fn worker_usage() -> Option<WorkerUsage> {
    None
}
#[cfg(windows)]
pub fn worker_usage() -> Option<WorkerUsage> {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::{ProcessStatus::*, Threading::*},
    };
    let mut mem = PROCESS_MEMORY_COUNTERS_EX::default();
    let mut io = IO_COUNTERS::default();
    let [mut created, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
    let size = std::mem::size_of_val(&mem) as u32;
    mem.cb = size;
    // All structures are live, caller-owned output buffers for the current process/thread.
    unsafe {
        let process = GetCurrentProcess();
        if K32GetProcessMemoryInfo(
            process,
            (&mut mem as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            size,
        ) == 0
            || GetProcessIoCounters(process, &mut io) == 0
            || GetThreadTimes(
                GetCurrentThread(),
                &mut created,
                &mut ended,
                &mut kernel,
                &mut user,
            ) == 0
        {
            return None;
        }
    }
    let value = |f: FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
    Some(WorkerUsage {
        private_bytes: mem.PrivateUsage as u64,
        io_bytes: io.ReadTransferCount.saturating_add(io.WriteTransferCount),
        cpu_100ns: value(kernel) + value(user),
    })
}
