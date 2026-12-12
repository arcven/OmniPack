//! Optional ClamAV binary discovery and updates. Never execute a tool from PATH.
use super::security::{scanner_path, windows_directory};
use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

pub(crate) fn command(path: &Path) -> Result<Command> {
    let mut c = Command::new(path);
    c.stdin(Stdio::null())
        .current_dir(path.parent().context("Missing scanner directory")?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    Ok(c)
}

fn home() -> Result<PathBuf> {
    let base =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Missing local app data folder")?);
    ensure!(base.is_absolute(), "Invalid local data directory");
    Ok(base.join("OmniPack").join("ClamAV-1.5.5"))
}
pub fn managed() -> bool {
    home().is_ok_and(|p| p.join("clamscan.exe").is_file())
}
pub fn signatures() -> bool {
    home().is_ok_and(|p| {
        ["main", "daily", "bytecode"].iter().all(|name| {
            ["cvd", "cld"]
                .iter()
                .any(|ext| p.join("database").join(format!("{name}.{ext}")).is_file())
        })
    })
}

fn verified(name: &str) -> Result<Command> {
    let dir = home()?;
    let pins = include_str!("clam-pins.txt");
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        ensure!(
            !entry.file_type()?.is_symlink(),
            "Unexpected link in the scanner folder"
        );
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("dll"))
        {
            ensure!(
                pins.lines()
                    .any(|l| l[66..].eq_ignore_ascii_case(&entry.file_name().to_string_lossy())),
                "Unexpected library in ClamAV folder"
            );
        }
    }
    for line in pins.lines() {
        let (expected, rel) = line.split_once("  ").context("Invalid ClamAV manifest")?;
        let path = dir.join(rel);
        let mut hash = Sha256::new();
        let mut source =
            fs::File::open(&path).with_context(|| format!("Missing ClamAV component {rel}"))?;
        io::copy(&mut source, &mut hash)?;
        ensure!(
            hex::encode(hash.finalize()) == expected,
            "ClamAV component verification failed for {rel}"
        );
    }
    let mut c = command(&dir.join(name))?;
    c.env("PATH", windows_directory()?.join("System32"))
        .arg(format!("--cvdcertsdir={}", dir.join("certs").display()));
    Ok(c)
}

pub(crate) fn scanner() -> Result<Command> {
    if managed() {
        let mut c = verified("clamscan.exe")?;
        c.arg(format!("--database={}", home()?.join("database").display()));
        return Ok(c);
    }
    let file = scanner_path("clamav")?;
    ensure!(
        file.is_file(),
        "ClamAV is missing. Use Set up ClamAV in Security."
    );
    command(&file)
}

pub(crate) fn run(
    c: &mut Command,
    stage: &str,
    progress: crate::Progress<'_>,
) -> Result<Option<i32>> {
    let start = Instant::now();
    let mut child = c.stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    loop {
        if let Some(rc) = child.try_wait()? {
            return Ok(rc.code());
        }
        progress(stage, start.elapsed().as_secs());
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}

pub fn refresh(install: bool, progress: crate::Progress<'_>) -> Result<serde_json::Value> {
    if !managed() {
        ensure!(install, "Select Set up ClamAV first");
        let ps = windows_directory()?.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let mut c = command(&ps)?;
        c.env("PSModulePath", ps.parent().unwrap().join("Modules"));
        c.args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../../../scripts/setup-clam.ps1"),
        ]);
        ensure!(
            run(
                &mut c,
                "Downloading and verifying ClamAV · seconds",
                progress
            )? == Some(0),
            "ClamAV setup failed. Check the network, free space and the existing engine folder."
        );
    }
    let mut c = verified("freshclam.exe")?;
    let mut config = tempfile::NamedTempFile::new()?;
    config.write_all(b"DatabaseMirror database.clamav.net\nMaxAttempts 2\nConnectTimeout 30\nReceiveTimeout 90\n")?;
    config.flush()?;
    c.arg(format!("--config-file={}", config.path().display()))
        .arg(format!("--datadir={}", home()?.join("database").display()));
    let rc = run(
        &mut c,
        "Checking official ClamAV definitions · seconds",
        progress,
    )?;
    ensure!(
        matches!(rc, Some(0 | 1)) && signatures(),
        "FreshClam returned {rc:?}. Check network access and try again later."
    );
    super::security::clam_diagnostics()
}
