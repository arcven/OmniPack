use anyhow::{bail, ensure, Context, Result};
use std::fs::{self, File, OpenOptions};
use std::path::{Component, Path, PathBuf};

pub fn absolute(path: &Path) -> Result<PathBuf> {
    ensure!(!path.as_os_str().is_empty(), "Choose a path");
    ensure!(
        !path.components().any(|p| matches!(p, Component::ParentDir)),
        "Parent traversal is unsupported"
    );
    let path = std::path::absolute(path)?;
    #[cfg(windows)]
    {
        use std::path::Prefix;
        ensure!(
            matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_))),
            "Choose a local drive-letter path"
        );
    }
    for part in path.components() {
        match part {
            Component::ParentDir => bail!("Parent traversal is unsupported"),
            Component::Normal(s) => {
                let name = s.to_str().context("Unsupported filename encoding")?;
                ensure!(
                    !name.contains(':') && !name.ends_with([' ', '.']),
                    "Unsupported path component"
                );
                let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
                ensure!(
                    !matches!(
                        stem.as_str(),
                        "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
                    ) && !(stem.len() == 4
                        && (stem.starts_with("COM") || stem.starts_with("LPT"))
                        && stem.chars().last().is_some_and(|c| c.is_numeric())),
                    "Reserved device name"
                );
            }
            _ => {}
        }
    }
    Ok(path)
}

pub fn special(md: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        md.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000 | 0x4) != 0
    }
    #[cfg(not(windows))]
    {
        md.file_type().is_symlink()
    }
}

/// Keep every ancestor from being renamed or substituted for the lifetime of a write.
pub struct Directory {
    pub path: PathBuf,
    _pins: Vec<File>,
}

impl Directory {
    pub fn open(path: &Path) -> Result<Self> {
        let path = absolute(path)?;
        ensure!(!omnipack_platform::excluded(&path), "Protected directory");
        omnipack_platform::validate_directory(&path)?;
        let mut pins = Vec::new();
        let mut ancestors: Vec<_> = path.ancestors().collect();
        ancestors.reverse();
        for ancestor in ancestors {
            let mut opts = OpenOptions::new();
            opts.read(true);
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                opts.share_mode(3).custom_flags(0x02000000 | 0x00200000);
            }
            let handle = opts
                .open(ancestor)
                .with_context(|| format!("Cannot pin directory {}", ancestor.display()))?;
            let md = handle.metadata()?;
            ensure!(
                md.is_dir() && (ancestor.parent().is_none() || !special(&md)),
                "Unsupported directory or cloud placeholder"
            );
            pins.push(handle);
        }
        Ok(Self { path, _pins: pins })
    }
}

pub fn content_allowed(path: &Path) -> bool {
    if omnipack_platform::excluded(path) {
        return false;
    }
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "txt"
            | "md"
            | "csv"
            | "tsv"
            | "json"
            | "jsonl"
            | "xml"
            | "html"
            | "css"
            | "rs"
            | "c"
            | "cpp"
            | "h"
            | "py"
            | "js"
            | "ts"
            | "log"
            | "pdf"
            | "docx"
            | "xlsx"
            | "pptx"
            | "jpg"
            | "jpeg"
            | "png"
            | "tif"
            | "tiff"
            | "gif"
            | "webp"
            | "bmp"
            | "mp3"
            | "wav"
            | "flac"
            | "m4a"
            | "mp4"
            | "mkv"
            | "mov"
            | "webm"
            | "zip"
            | "gz"
            | "xz"
            | "zst"
            | "lz4"
            | "7z"
            | "tar"
            | "safetensors"
            | "gguf"
            | "bin"
            | "dat"
            | "tmp"
            | "temp"
            | "part"
            | "crdownload"
    )
}

pub fn new_output(path: &Path) -> Result<(Directory, PathBuf)> {
    let path = absolute(path)?;
    ensure!(!omnipack_platform::excluded(&path), "Protected destination");
    let parent = Directory::open(path.parent().context("Select a file destination")?)?;
    match fs::symlink_metadata(&path) {
        Ok(_) => bail!("Destination already exists"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok((parent, path))
}
