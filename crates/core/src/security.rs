use crate::paths;
use anyhow::{bail, ensure, Result};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

fn windows_directory() -> Result<PathBuf> {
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
fn scanner_path(engine: &str) -> Result<PathBuf> {
    let system = windows_directory()?;
    let root = system
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Windows drive unavailable"))?;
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
    defender_query("$ErrorActionPreference='Stop'; Get-MpComputerStatus | Select-Object AMServiceEnabled,AntivirusEnabled,RealTimeProtectionEnabled,AntivirusSignatureVersion,AntivirusSignatureAge,DefenderSignaturesOutOfDate | ConvertTo-Json -Compress")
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
    if !scanner.is_file() {
        return Ok(
            json!({"available":false,"status":"ClamAV is unavailable at its supported installation path"}),
        );
    }
    let output = Command::new(scanner)
        .arg("--version")
        .stdin(Stdio::null())
        .output()?;
    Ok(
        json!({"available":true,"version_and_signatures":String::from_utf8_lossy(&output.stdout).trim(),"exit_code":output.status.code()}),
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
    let mut cmd = Command::new(scanner_path("defender")?);
    cmd.args(["-Scan", "-ScanType", kind]);
    let start = Instant::now();
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        progress(
            "Defender running · elapsed seconds",
            start.elapsed().as_secs(),
        );
        std::thread::sleep(std::time::Duration::from_millis(300));
    };
    Ok(
        json!({"engine":"defender","mode":mode,"exit_code":status.code(),"status":scan_outcome("defender",status.code()),"elapsed_seconds":start.elapsed().as_secs_f64()}),
    )
}
pub fn status() -> Value {
    json!(["defender","clamav"].map(|engine|json!({"engine":engine,"executable_present":scanner_path(engine).is_ok_and(|p|p.is_file()),"definition_status":"Unknown"})))
}
pub fn scan(engine: &str, scope: &Path) -> Result<Value> {
    let scope = paths::Directory::open(scope)?;
    let exe = scanner_path(engine)?;
    ensure!(
        exe.is_file(),
        "Scanner unavailable at the supported installation path"
    );
    let mut cmd = Command::new(exe);
    if engine == "defender" {
        cmd.args(["-Scan", "-ScanType", "3", "-DisableRemediation", "-File"])
            .arg(&scope.path);
    } else {
        cmd.args(["--recursive", "--infected", "--no-summary"])
            .arg(&scope.path);
    }
    let t = Instant::now();
    let rc = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?
        .code();
    let outcome = scan_outcome(engine, rc);
    Ok(
        json!({"engine":engine,"exit_code":rc,"status":outcome,"elapsed_seconds":t.elapsed().as_secs_f64()}),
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
    fn preserves_vendor_result_uncertainty() {
        assert_eq!(scan_outcome("clamav", Some(1)), "Detection reported");
        assert_eq!(scan_outcome("clamav", Some(2)), "Scan failed or incomplete");
        assert!(scan_outcome("defender", Some(2)).contains("incomplete"));
        assert!(scan_outcome("defender", Some(0)).contains("history"));
        assert_eq!(scan_outcome("clamav", None), "Scan failed or incomplete");
    }
}
