//! Optional reversible media codecs. Pin each upstream x64 tool before running it.
use crate::{archive, paths, Progress};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    fs::{File, OpenOptions},
    io::{self, Seek},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::AtomicBool,
};

fn tool(
    dir: &Path,
    scratch: &Path,
    name: &str,
    expected: &str,
    stop: &AtomicBool,
) -> Result<PathBuf> {
    let mut src = File::open(dir.join(name))
        .with_context(|| format!("Select the upstream x64 tools folder containing {name}"))?;
    let path = scratch.join(name);
    let mut dst = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    let (_, hash) = archive::transfer(
        &mut src,
        &mut dst,
        64 << 20,
        stop,
        "Checking tool",
        &mut |_, _| {},
    )?;
    ensure!(
        hex::encode(hash) == expected,
        "Unsupported {name} build. Select the version listed for this adapter."
    );
    Ok(path)
}
fn run(path: &Path, args: &[&Path], stop: &AtomicBool) -> Result<()> {
    let mut cmd = Command::new(path);
    cmd.args(args)
        .current_dir(path.parent().unwrap())
        .env_remove("PATH")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.spawn()?;
    loop {
        if let Err(e) = crate::checkpoint(stop) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        if let Some(status) = child.try_wait()? {
            ensure!(status.success(), "Media tool failed with {status}");
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}
#[derive(Clone, Copy)]
pub enum Format {
    Jpeg,
    Wave,
}
pub fn exact(
    kind: Format,
    source: &Path,
    destination: &Path,
    tools: &Path,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Value> {
    let src = paths::absolute(source)?;
    let ext = src
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (encoded, decoded, recovery) = match kind {
        Format::Jpeg => {
            ensure!(
                matches!(ext.as_str(), "jpeg" | "jpg"),
                "Choose an original JPEG"
            );
            ("jxl", "jpg", "djxl archive.jxl new-file.jpg")
        }
        Format::Wave => {
            ensure!(ext == "wav", "Choose a PCM WAV recording");
            (
                "flac",
                "wav",
                "flac -d --keep-foreign-metadata archive.flac -o new-file.wav",
            )
        }
    };
    ensure!(
        destination
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case(encoded)),
        "Choose a new .{encoded} output"
    );
    let (_dir, dest) = paths::new_output(destination)?;
    let mut original =
        omnipack_platform::open_read(src.parent().context("Choose a media file")?, &src)?;
    let size = original.metadata()?.len();
    let scratch = tempfile::tempdir()?;
    let packed = scratch.path().join(format!("candidate.{encoded}"));
    let check = scratch.path().join(format!("restored.{decoded}"));
    let hash = archive::transfer(
        &mut original,
        &mut io::sink(),
        size,
        stop,
        "Hashing original media",
        progress,
    )?;
    match kind {
        Format::Jpeg => {
            let cjxl = tool(
                tools,
                scratch.path(),
                "cjxl.exe",
                "20b49ec4a017e0ad02f44606aed488dc5f98a996ff3cbbd23ab8032fae748d97",
                stop,
            )?;
            let djxl = tool(
                tools,
                scratch.path(),
                "djxl.exe",
                "81795e834bad0c17db5d707fde1f72520834b36788ea46b54269f3469bc85a5c",
                stop,
            )?;
            run(
                &cjxl,
                &[
                    &src,
                    &packed,
                    Path::new("--lossless_jpeg=1"),
                    Path::new("--num_threads=1"),
                ],
                stop,
            )?;
            run(
                &djxl,
                &[&packed, &check, Path::new("--num_threads=1")],
                stop,
            )?;
        }
        Format::Wave => {
            let flac = tool(
                tools,
                scratch.path(),
                "flac.exe",
                "ff23d9cbc11d18c02f262c3ee455830ea13fbe8d9876249f0bdf101e3ad66709",
                stop,
            )?;
            tool(
                tools,
                scratch.path(),
                "libFLAC.dll",
                "f93499172875fc2c0df80b57086f32e3f39e835283952ee2a59a3d4ffb097644",
                stop,
            )?;
            let metadata = Path::new("--keep-foreign-metadata");
            let out = Path::new("-o");
            run(
                &flac,
                &[Path::new("-V"), metadata, out, &packed, &src],
                stop,
            )?;
            run(
                &flac,
                &[Path::new("-d"), metadata, out, &check, &packed],
                stop,
            )?;
        }
    }
    let recovered = archive::transfer(
        &mut File::open(check)?,
        &mut io::sink(),
        size,
        stop,
        "Verifying media reconstruction",
        progress,
    )?;
    original.rewind()?;
    ensure!(
        hash == recovered
            && hash
                == archive::transfer(
                    &mut original,
                    &mut io::sink(),
                    size,
                    stop,
                    "Rechecking media",
                    progress
                )?,
        "Reconstruction differs. Choose an exact .omni archive for this file."
    );
    let mut staging = tempfile::NamedTempFile::new_in(dest.parent().unwrap())?;
    let bytes = std::fs::metadata(&packed)?.len();
    let copied = archive::transfer(
        &mut File::open(&packed)?,
        &mut staging,
        bytes,
        stop,
        "Saving verified media",
        progress,
    )?;
    staging.as_file().sync_all()?;
    staging.as_file_mut().rewind()?;
    ensure!(
        archive::transfer(
            staging.as_file_mut(),
            &mut io::sink(),
            bytes,
            stop,
            "Rechecking saved copy",
            progress
        )? == copied
            && copied.0 == bytes,
        "Saved copy differs"
    );
    crate::checkpoint(stop)?;
    staging.persist_noclobber(&dest)?;
    Ok(
        json!({"source":src,"output":dest,"original_bytes":size,"packed_bytes":bytes,"sha256":hex::encode(hash.1),"preservation":"Exact file including metadata","recovery":recovery,"actual_reclaimed_bytes":0}),
    )
}
