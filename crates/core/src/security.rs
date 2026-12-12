use crate::{antivirus, paths};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

pub(crate) fn windows_directory() -> Result<PathBuf> {
    #[cfg(windows)]
    {
        // Only fixed system installation paths are candidates. Never search PATH or run user input.
        use std::os::windows::ffi::OsStringExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemWindowsDirectoryW(buf: *mut u16, size: u32) -> u32;
        }
        let mut w = [0u16; 32768];
        let n = unsafe { GetSystemWindowsDirectoryW(w.as_mut_ptr(), w.len() as u32) } as usize;
        ensure!(n > 0 && n < w.len(), "Windows directory unavailable");
        Ok(PathBuf::from(std::ffi::OsString::from_wide(&w[..n])))
    }
    #[cfg(not(windows))]
    {
        bail!("Scanner adapter requires Windows")
    }
}
pub(crate) fn scanner_path(engine: &str) -> Result<PathBuf> {
    let system = windows_directory()?;
    let root = system
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Windows drive unavailable"))?;
    if engine == "defender" {
        let versions = root.join(r"ProgramData\Microsoft\Windows Defender\Platform");
        if let Ok(entries) = std::fs::read_dir(versions) {
            let mut candidates: Vec<_> = entries
                .flatten()
                .filter(|e| {
                    let name = e.file_name();
                    let name = name.to_string_lossy();
                    name.starts_with("4.")
                        && name
                            .bytes()
                            .all(|b| b.is_ascii_digit() || b == b'.' || b == b'-')
                        && e.file_type().is_ok_and(|t| t.is_dir())
                        && e.path().join("MpCmdRun.exe").is_file()
                })
                .collect();
            candidates.sort_by_key(|e| {
                e.file_name()
                    .to_string_lossy()
                    .split(['.', '-'])
                    .map(|p| p.parse::<u64>().unwrap_or(0))
                    .collect::<Vec<_>>()
            });
            if let Some(d) = candidates.last() {
                return Ok(d.path().join("MpCmdRun.exe"));
            }
        }
    }
    Ok(match engine {
        "defender" => root.join(r"Program Files\Windows Defender\MpCmdRun.exe"),
        "clamav" => root.join(r"Program Files\ClamAV\clamscan.exe"),
        _ => bail!("Unknown scanner"),
    })
}
fn defender_query(query: &str) -> Result<Value> {
    let system = windows_directory()?;
    let powershell = system.join(r"System32\WindowsPowerShell\v1.0");
    // Constant read-only command. Only system modules are on the module search path.
    let mut command = Command::new(powershell.join("powershell.exe"));
    command
        .env("PSModulePath", powershell.join("Modules"))
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-NoLogo",
            "-Command",
            query,
        ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command.stdin(Stdio::null()).output()?;
    ensure!(
        output.status.success(),
        "Defender status unavailable under the current Windows policy"
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}
pub fn defender_details() -> Result<Value> {
    defender_query("$ErrorActionPreference='Stop'; Get-MpComputerStatus | Select-Object AMServiceEnabled,AntivirusEnabled,RealTimeProtectionEnabled,AntivirusSignatureVersion,AntivirusSignatureAge,DefenderSignaturesOutOfDate,QuickScanAge,FullScanAge | ConvertTo-Json -Compress")
}
pub fn detection_history() -> Result<Value> {
    let entries=defender_query("$ErrorActionPreference='Stop'; $x=@(Get-MpThreatDetection | Sort-Object InitialDetectionTime -Descending | Select-Object -First 100 DetectionID,ThreatID,ThreatStatusID,ActionSuccess,@{n='Time';e={$_.InitialDetectionTime.ToString('o')}}); ConvertTo-Json -InputObject $x -Compress")?;
    Ok(json!({"records":entries,"review":"windowsdefender://threat/"}))
}
pub fn security_review() -> Result<()> {
    Command::new(windows_directory()?.join("explorer.exe"))
        .arg("windowsdefender://threat/")
        .spawn()?;
    Ok(())
}
pub fn clam_diagnostics() -> Result<Value> {
    let scanner = scanner_path("clamav")?;
    if !antivirus::managed() && !scanner.is_file() {
        return Ok(
            json!({"available":false,"status":"ClamAV is unavailable at its supported installation path"}),
        );
    }
    let output = antivirus::scanner()?
        .arg("--version")
        .stdin(Stdio::null())
        .output()?;
    Ok(
        json!({"available":true,"managed":antivirus::managed(),"signatures_present":output.status.success() && output.stdout.contains(&b'/'),"version_and_signatures":String::from_utf8_lossy(&output.stdout).trim(),"exit_code":output.status.code()}),
    )
}
pub fn system_scan(mode: &str, approved: bool, progress: crate::Progress<'_>) -> Result<Value> {
    ensure!(
        approved,
        "Confirm the scanner's existing remediation policy before starting"
    );
    let kind = match mode {
        "quick" => "1",
        "full" => "2",
        _ => bail!("Unsupported Defender scan type"),
    };
    let mut cmd = antivirus::command(&scanner_path("defender")?)?;
    cmd.args(["-Scan", "-ScanType", kind]);
    let start = Instant::now();
    let code = antivirus::run(&mut cmd, "Defender running · elapsed seconds", progress)?;
    Ok(
        json!({"engine":"defender","mode":mode,"review_required":code!=Some(0),"exit_code":code,"status":scan_outcome("defender",code),"elapsed_seconds":start.elapsed().as_secs_f64()}),
    )
}
pub fn status() -> Value {
    let managed = antivirus::managed();
    json!(["defender", "clamav"].map(|engine| {
        let local = engine == "clamav" && managed;
        let present = local || scanner_path(engine).is_ok_and(|p| p.is_file());
        json!({"engine":engine,"executable_present":present,"managed":local,
            "ready":present && (!local || antivirus::signatures()),
            "definition_status":if local && antivirus::signatures(){"Installed"}else{"Unknown"}})
    }))
}

fn summarize(text: &str) -> Value {
    let mut detected = Vec::new();
    let mut summary = json!({});
    for line in text.lines() {
        if detected.len() < 50 && line.ends_with(" FOUND") {
            detected.push(line.chars().take(2048).collect::<String>());
        }
        if let Some((key, value)) = line.split_once(": ") {
            if let Ok(n) = value.trim().parse::<u64>() {
                match key {
                    "Known viruses" => summary["signatures"] = json!(n),
                    "Scanned files" => summary["files"] = json!(n),
                    "Infected files" => summary["findings"] = json!(n),
                    "Total errors" => summary["errors"] = json!(n),
                    _ => (),
                }
            }
        }
    }
    summary["detections"] = json!(detected);
    summary
}
pub fn scan(engine: &str, scope: &Path, progress: crate::Progress<'_>) -> Result<Value> {
    use std::io::{Read, Seek, SeekFrom};
    ensure!(matches!(engine, "clamav" | "defender"), "Unknown scanner");
    let p = paths::absolute(scope)?;
    let is_file = std::fs::symlink_metadata(&p)?.is_file();
    let _pin = paths::Directory::open(if is_file {
        p.parent().context("Invalid path")?
    } else {
        &p
    })?;
    if is_file {
        omnipack_platform::inspect(&p)?;
    }
    let start = Instant::now();
    let mut cmd = if engine == "clamav" {
        antivirus::scanner()?
    } else {
        antivirus::command(&scanner_path(engine)?)?
    };
    let mut summary = json!({});
    let code = if engine == "defender" {
        cmd.args(["-Scan", "-ScanType", "3", "-DisableRemediation", "-File"])
            .arg(&p);
        antivirus::run(&mut cmd, "Defender scanning · elapsed seconds", progress)?
    } else {
        ensure!(
            !antivirus::managed() || antivirus::signatures(),
            "Update ClamAV definitions before scanning"
        );
        cmd.args([
            "--stdout",
            "--official-db-only=yes",
            "--recursive",
            "--infected",
            "--follow-dir-symlinks=0",
            "--follow-file-symlinks=0",
            "--cross-fs=no",
        ])
        .arg(&p);
        let mut log = tempfile::tempfile()?;
        let mut child = cmd.stdout(log.try_clone()?).stderr(Stdio::null()).spawn()?;
        let code = loop {
            if let Some(rc) = child.try_wait()? {
                break rc.code();
            }
            progress(
                "ClamAV loading definitions and scanning · elapsed seconds",
                start.elapsed().as_secs(),
            );
            std::thread::sleep(std::time::Duration::from_millis(300));
        };
        let size = log.metadata()?.len();
        log.seek(SeekFrom::Start(size.saturating_sub(256 * 1024)))?;
        let mut buf = vec![];
        log.take(256 * 1024).read_to_end(&mut buf)?;
        summary = summarize(&String::from_utf8_lossy(&buf));
        code
    };
    let mut status = scan_outcome(engine, code);
    let incomplete = engine == "clamav"
        && code == Some(0)
        && (summary["files"].as_u64().unwrap_or_default() == 0
            || summary["errors"].as_u64().unwrap_or_default() > 0);
    if incomplete {
        status = "Scan coverage incomplete. Check permissions, definitions and file limits."
    }
    Ok(
        json!({"engine":engine,"source":p,"exit_code":code,"status":status,"summary":summary,"elapsed_seconds":start.elapsed().as_secs_f64(),"review_required":incomplete || code!=Some(0)}),
    )
}
fn scan_outcome(engine: &str, rc: Option<i32>) -> &'static str {
    match (engine, rc) {
        ("clamav", Some(0)) => "No detection reported",
        ("clamav", Some(1)) => "Detection reported",
        ("defender", Some(0)) => "Defender completed; review Windows Security protection history",
        ("defender", Some(2)) => {
            "Detection or incomplete scan; review Windows Security protection history"
        }
        _ => "Scan failed or incomplete",
    }
}

#[cfg(test)]
mod tests {
    use super::scan_outcome;
    #[test]
    fn parses_vendor_summary() {
        let v = super::summarize(
            "fixture: benign.test FOUND\nKnown viruses: 25\nScanned files: 2\nInfected files: 1\n",
        );
        assert_eq!(v["files"], 2);
        assert_eq!(v["findings"], 1);
        assert_eq!(v["detections"][0], "fixture: benign.test FOUND");
    }
    #[test]
    fn preserves_vendor_result_uncertainty() {
        assert_eq!(scan_outcome("clamav", Some(1)), "Detection reported");
        assert_eq!(scan_outcome("clamav", Some(2)), "Scan failed or incomplete");
        assert!(scan_outcome("defender", Some(2)).contains("incomplete"));
        assert!(scan_outcome("defender", Some(0)).contains("history"));
        assert_eq!(scan_outcome("clamav", None), "Scan failed or incomplete");
    }
}
