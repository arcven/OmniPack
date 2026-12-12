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
// MSFT_MpThreatDetection.ThreatStatusID describes a vendor event. It cannot
// establish the present location of a file or authorize remediation.
fn describe_history(mut records: Value) -> Result<Value> {
    let rows = records
        .as_array_mut()
        .context("Defender history returned an unexpected format")?;
    let (mut quarantined, mut attention) = (0, 0);
    for row in rows.iter_mut() {
        ensure!(row.is_object(), "Invalid vendor event");
        let code = row["ThreatStatusID"].as_u64();
        let status = match code {
            Some(1) => "Detected",
            Some(2) => "Cleaned",
            Some(3) => "Quarantined",
            Some(4) => "Removed",
            Some(5) => "Allowed",
            Some(6) => "Blocked",
            Some(102) => "Quarantine failed",
            Some(103) => "Removal failed",
            Some(104) => "Allow action failed",
            _ => "Unknown status",
        };
        let problem = row["ActionSuccess"] != true
            || !matches!(code, Some(2..=6))
            || row["ThreatStatusErrorCode"]
                .as_i64()
                .is_some_and(|n| n != 0);
        if code == Some(3) && !problem {
            quarantined += 1
        }
        attention += usize::from(problem);
        row["status_label"] = json!(status);
        row["needs_review"] = json!(problem);
    }
    Ok(
        json!({"records":records,"quarantine_events":quarantined,"needs_review":attention,"review":"windowsdefender://threat/"}),
    )
}
pub fn detection_history() -> Result<Value> {
    let entries=defender_query("$ErrorActionPreference='Stop'; $x=@(Get-MpThreatDetection | Sort-Object InitialDetectionTime -Descending | Select-Object -First 100 DetectionID,ThreatID,ThreatStatusID,ThreatStatusErrorCode,CleaningActionID,ActionSuccess,@{n='Time';e={$_.InitialDetectionTime.ToString('o')}}); ConvertTo-Json -InputObject $x -Compress")?;
    describe_history(entries)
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
fn scan_stamp(mode: &str) -> Option<u64> {
    let stamps=defender_query("$ErrorActionPreference='Stop'; $s=Get-MpComputerStatus; @{quick=[long]$s.QuickScanEndTime.Ticks;full=[long]$s.FullScanEndTime.Ticks} | ConvertTo-Json -Compress").ok()?;
    stamps.get(mode)?.as_u64()
}
fn scan_request(mode: &str, approved: bool) -> Result<[&'static str; 3]> {
    ensure!(
        approved,
        "Confirm the scanner's existing remediation policy before starting"
    );
    Ok([
        "-Scan",
        "-ScanType",
        match mode {
            "quick" => "1",
            "full" => "2",
            _ => bail!("Unsupported Defender scan type"),
        },
    ])
}
fn system_result(
    mode: &str,
    code: Option<i32>,
    seconds: f64,
    before: Option<u64>,
    after: Option<u64>,
) -> Value {
    let confirmed = matches!((before,after),(Some(a),Some(b)) if b>a) && code == Some(0);
    let status = if confirmed {
        "Defender recorded a new scan completion. Review Windows Security for findings."
    } else if code == Some(0) {
        "Defender returned 0. Completion could not be independently confirmed. Check Windows Security."
    } else {
        scan_outcome("defender", code)
    };
    json!({"engine":"defender","mode":mode,"review_required":!confirmed,"completion_confirmed":confirmed,
        "exit_code":code,"status":status,"elapsed_seconds":seconds})
}
pub fn system_scan(mode: &str, approved: bool, progress: crate::Progress<'_>) -> Result<Value> {
    let args = scan_request(mode, approved)?;
    let mut cmd = antivirus::command(&scanner_path("defender")?)?;
    cmd.args(args);
    let before = scan_stamp(mode);
    let start = Instant::now();
    let code = antivirus::run(
        &mut cmd,
        &format!("Defender {mode} scan · elapsed seconds"),
        progress,
    )?;
    let seconds = start.elapsed().as_secs_f64();
    let mut after = scan_stamp(mode);
    if code == Some(0) && after == before {
        std::thread::sleep(std::time::Duration::from_millis(800));
        after = scan_stamp(mode);
    }
    Ok(system_result(mode, code, seconds, before, after))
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
    use super::*;
    #[test]
    fn system_requests_and_vendor_completion_are_separate() {
        for (mode, n) in [("quick", "1"), ("full", "2")] {
            assert!(scan_request(mode, false).is_err());
            assert_eq!(scan_request(mode, true).unwrap(), ["-Scan", "-ScanType", n]);
            assert_eq!(
                system_result(mode, Some(0), 1., Some(100), Some(101))["completion_confirmed"],
                true
            );
            for (code, stamp) in [
                (Some(2), Some(102)),
                (Some(0), None),
                (Some(0), Some(100)),
                (None, Some(101)),
            ] {
                assert_eq!(
                    system_result(mode, code, 1., Some(100), stamp)["review_required"],
                    true
                );
            }
        }
        assert!(scan_request("custom", true).is_err());
    }
    #[test]
    fn successful_and_failed_quarantine_events_are_distinct() {
        let report = describe_history(json!([
            {"ThreatStatusID":3,"ActionSuccess":true,"ThreatStatusErrorCode":0},
            {"ThreatStatusID":102,"ActionSuccess":false},
            {"ThreatStatusID":3,"ActionSuccess":false},
            {"ThreatStatusID":4,"ActionSuccess":true},
            {"ThreatStatusID":999}
        ]))
        .unwrap();
        assert_eq!(report["quarantine_events"], 1);
        assert_eq!(report["needs_review"], 3);
        assert_eq!(report["records"][1]["status_label"], "Quarantine failed");
        assert_eq!(report["records"][4]["status_label"], "Unknown status");
        assert_eq!(describe_history(json!([])).unwrap()["quarantine_events"], 0);
        assert!(describe_history(json!([null])).is_err());
    }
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
