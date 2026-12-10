use crate::{
    archive::{self, Codec},
    checkpoint, paths, Progress,
};
use anyhow::{ensure, Context, Result};
use omnipack_platform::FileFacts;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const MAX_ENTRIES: usize = 50_000;
const MAX_VISITS: usize = 250_000;
const MAX_PATH_BYTES: usize = 32 << 20;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub path: PathBuf,
    pub category: String,
    pub facts: FileFacts,
    pub eligible: bool,
    pub cleanup_review: bool,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Scan {
    pub roots: Vec<PathBuf>,
    pub entries: Vec<Entry>,
    pub categories: BTreeMap<String, u64>,
    pub logical_bytes: u64,
    pub allocated_bytes: u64,
    pub skipped_protected: u64,
    pub skipped_links: u64,
    pub inaccessible: u64,
    pub errors: Vec<String>,
    pub truncated: bool,
    pub visited: usize,
}

pub fn category(p: &Path) -> &'static str {
    match p
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
        .as_str()
    {
        "safetensors" | "gguf" | "onnx" | "pt" | "pth" => "AI models",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "tif" | "tiff" => "Photographs",
        "mp4" | "mov" | "mkv" | "webm" | "avi" => "Video",
        "wav" | "flac" | "mp3" | "m4a" => "Audio",
        "lz4" | "zst" | "xz" | "gz" | "zip" | "tar" | "7z" | "rar" | "omni" => "Archives",
        "rs" | "py" | "js" | "ts" | "c" | "cpp" | "h" | "html" | "css" => "Developer files",
        "json" | "jsonl" | "csv" | "tsv" | "xml" | "log" | "pdf" | "txt" | "md" | "xlsx"
        | "docx" | "pptx" => "Documents",
        "tmp" | "part" | "crdownload" => "Temporary data",
        "exe" | "dll" | "msi" => "Applications",
        "pak" | "vpk" => "Games",
        "sys" | "reg" => "System data",
        _ => "Other",
    }
}
impl Scan {
    pub(crate) fn error(&mut self, path: &Path, e: impl std::fmt::Display) {
        self.inaccessible += 1;
        if self.errors.len() < 32 {
            self.errors.push(format!("{}: {e}", path.display()));
        }
    }
}
struct Walk<'a> {
    result: Scan,
    seen: HashSet<(u32, u64)>,
    directories: HashSet<PathBuf>,
    path_bytes: usize,
    stop: &'a AtomicBool,
    progress: Progress<'a>,
}
impl Walk<'_> {
    fn dir(&mut self, path: &Path, depth: usize) -> Result<()> {
        checkpoint(self.stop)?;
        if depth > 96 {
            self.result.error(path, "Depth limit reached");
            return Ok(());
        }
        if omnipack_platform::excluded(path) {
            self.result.skipped_protected += 1;
            return Ok(());
        }
        let _pin = match paths::Directory::open(path) {
            Ok(v) => v,
            Err(e) => {
                self.result.error(path, e);
                return Ok(());
            }
        };
        let dirs = match fs::read_dir(path) {
            Ok(v) => v,
            Err(e) => {
                self.result.error(path, e);
                return Ok(());
            }
        };
        for item in dirs {
            checkpoint(self.stop)?;
            if self.result.entries.len() >= MAX_ENTRIES
                || self.result.visited >= MAX_VISITS
                || self.path_bytes >= MAX_PATH_BYTES
            {
                self.result.truncated = true;
                break;
            }
            self.result.visited += 1;
            let item = match item {
                Ok(v) => v,
                Err(e) => {
                    self.result.error(path, e);
                    continue;
                }
            };
            let p = item.path();
            if omnipack_platform::excluded(&p) {
                self.result.skipped_protected += 1;
                continue;
            }
            let md = match fs::symlink_metadata(&p) {
                Ok(v) => v,
                Err(e) => {
                    self.result.error(&p, e);
                    continue;
                }
            };
            if paths::special(&md) {
                self.result.skipped_protected += 1;
                continue;
            }
            if md.is_dir() {
                self.dir(&p, depth + 1)?;
                continue;
            }
            if !md.is_file() {
                continue;
            }
            let facts = match omnipack_platform::inspect(&p) {
                Ok(f) => f,
                Err(e) => {
                    self.result.error(&p, e);
                    continue;
                }
            };
            if !self
                .seen
                .insert((facts.identity.volume_serial, facts.identity.file_index))
            {
                self.result.skipped_links += 1;
                continue;
            }
            let cat = category(&p);
            let stale = md
                .modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|d| d.as_secs() >= 30 * 86400);
            let cleanup_review =
                stale && p.extension().is_some_and(|s| s.eq_ignore_ascii_case("tmp"));
            let sparse_or_encrypted = facts.attributes & (0x200 | 0x4000) != 0;
            let eligible = paths::content_allowed(&p)
                && facts.links == 1
                && !sparse_or_encrypted
                && !cleanup_review;
            self.result.logical_bytes += facts.logical_bytes;
            self.result.allocated_bytes += facts.allocated_bytes;
            *self.result.categories.entry(cat.to_string()).or_default() += facts.logical_bytes;
            self.path_bytes += p.as_os_str().len() * 2;
            self.result.entries.push(Entry {
                path: p,
                category: cat.to_string(),
                facts,
                eligible,
                cleanup_review,
            });
            (self.progress)("Files indexed", self.result.entries.len() as u64);
        }
        Ok(())
    }
}
pub fn scan(roots: &[PathBuf], stop: &AtomicBool, progress: Progress<'_>) -> Result<Scan> {
    ensure!(
        !roots.is_empty() && roots.len() <= 32,
        "Select between one and 32 local scopes"
    );
    let mut scopes = Vec::new();
    for path in roots {
        let d = paths::Directory::open(path)?;
        if !scopes.contains(&d.path) {
            scopes.push(d.path);
        }
    }
    scopes.sort();
    let mut w = Walk {
        seen: HashSet::new(),
        directories: HashSet::new(),
        path_bytes: 0,
        stop,
        progress,
        result: Scan {
            roots: scopes.clone(),
            entries: vec![],
            categories: BTreeMap::new(),
            logical_bytes: 0,
            allocated_bytes: 0,
            skipped_protected: 0,
            skipped_links: 0,
            inaccessible: 0,
            errors: vec![],
            truncated: false,
            visited: 0,
        },
    };
    for scope in scopes {
        if !w.directories.iter().any(|prev| scope.starts_with(prev)) {
            w.dir(&scope, 0)?;
            w.directories.insert(scope);
        }
    }
    Ok(w.result)
}

pub fn scope_for<'a>(roots: &'a [PathBuf], p: &Path) -> Result<&'a Path> {
    roots
        .iter()
        .find(|r| p.starts_with(r) && p != r.as_path())
        .map(|p| p.as_path())
        .context("File outside approved scope")
}

pub(crate) fn current(entry: &Entry, root: &Path) -> Result<fs::File> {
    let file = omnipack_platform::open_read(root, &entry.path)?;
    ensure!(
        omnipack_platform::file_facts(&file)? == entry.facts,
        "File changed since scan"
    );
    Ok(file)
}
pub fn duplicates(
    scan: &Scan,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<DuplicateReport> {
    let mut sizes: BTreeMap<u64, Vec<&Entry>> = BTreeMap::new();
    for e in &scan.entries {
        if e.eligible && e.facts.logical_bytes > 0 {
            sizes.entry(e.facts.logical_bytes).or_default().push(e);
        }
    }
    let mut groups = vec![];
    let mut errors = vec![];
    let mut failed = 0;
    for (size, entries) in sizes.into_iter().filter(|(_, e)| e.len() > 1) {
        let mut hashes: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for e in entries {
            checkpoint(stop)?;
            let hash = (|| -> Result<String> {
                let mut f = current(e, scope_for(&scan.roots, &e.path)?)?;
                let (n, h) = archive::transfer(
                    &mut f,
                    &mut io::sink(),
                    size,
                    stop,
                    "Hashing duplicate candidates",
                    progress,
                )?;
                ensure!(n == size, "Size changed");
                Ok(hex::encode(h))
            })();
            match hash {
                Ok(h) => hashes.entry(h).or_default().push(e.path.clone()),
                Err(err) => {
                    failed += 1;
                    if errors.len() < 32 {
                        errors.push(format!("{}: {err}", e.path.display()));
                    }
                }
            }
        }
        groups.extend(
            hashes
                .into_iter()
                .filter(|(_, p)| p.len() > 1)
                .map(|(sha256, paths)| DuplicateGroup {
                    sha256,
                    logical_bytes_each: size,
                    paths,
                }),
        );
    }
    checkpoint(stop)?;
    Ok(DuplicateReport {
        groups,
        errors,
        failed,
    })
}
#[derive(Debug, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub sha256: String,
    pub logical_bytes_each: u64,
    pub paths: Vec<PathBuf>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct DuplicateReport {
    pub groups: Vec<DuplicateGroup>,
    pub errors: Vec<String>,
    pub failed: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub entry: Entry,
    pub codec: Codec,
    pub sha256: String,
    pub sample_bytes: u64,
    pub estimated_archive_bytes: u64,
    pub estimated_seconds: f64,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub version: u32,
    pub created_unix: u64,
    pub roots: Vec<PathBuf>,
    pub candidates: Vec<Candidate>,
    pub duplicate_review: DuplicateReport,
    pub cleanup_review: Vec<PathBuf>,
    pub scanned: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
    pub truncated: bool,
    pub estimated_archive_reduction: u64,
    pub estimated_seconds: f64,
    pub actual_reclaimed_bytes: u64,
}

pub fn sample(f: &mut fs::File, size: u64) -> Result<Vec<u8>> {
    const WINDOW: u64 = 32 * 1024;
    let mut buf = Vec::new();
    if size <= WINDOW * 3 {
        f.rewind()?;
        f.take(size).read_to_end(&mut buf)?;
    } else {
        for offset in [0, (size - WINDOW) / 2, size - WINDOW] {
            f.seek(SeekFrom::Start(offset))?;
            f.take(WINDOW).read_to_end(&mut buf)?;
        }
    }
    Ok(buf)
}
fn estimate(
    e: &Entry,
    root: &Path,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Option<Candidate>> {
    let size = e.facts.logical_bytes;
    if !e.eligible || !(1024..=archive::MAX_SIZE).contains(&size) || e.facts.compressed {
        return Ok(None);
    }
    let mut f = current(e, root)?;
    let bytes = sample(&mut f, size)?;
    ensure!(!bytes.is_empty(), "Empty sample");
    let mut best: Option<(f64, Codec, u64, f64)> = None;
    // Fast and balanced archive candidates. XZ remains an explicit slower choice.
    for codec in [Codec::Lz4, Codec::Zstd] {
        let t = Instant::now();
        let mut encoded = Vec::new();
        let (_, h) = archive::encode(
            codec,
            &mut &bytes[..],
            &mut encoded,
            bytes.len() as u64,
            stop,
            &mut |_, _| {},
        )?;
        let (_, decoded) = archive::decode(
            codec,
            &encoded[..],
            &mut io::sink(),
            bytes.len() as u64,
            stop,
            &mut |_, _| {},
        )?;
        ensure!(h == decoded, "Sample failed to verify");
        let seconds = t.elapsed().as_secs_f64() * size as f64 / bytes.len() as f64;
        let est = archive::HEADER
            + (encoded.len() as f64 * size as f64 / bytes.len() as f64).ceil() as u64;
        let gain = size.saturating_sub(est);
        let score = gain as f64 - seconds * 1024. * 1024.;
        if gain >= size / 20 && score > 0. && best.is_none_or(|b| score > b.0) {
            best = Some((score, codec, est, seconds));
        }
    }
    let Some((_, codec, est, seconds)) = best else {
        return Ok(None);
    };
    f.rewind()?;
    let start = Instant::now();
    let (n, hash) = archive::transfer(
        &mut f,
        &mut io::sink(),
        size,
        stop,
        "Fingerprinting plan",
        progress,
    )?;
    ensure!(n == size, "Size changed");
    Ok(Some(Candidate {
        entry: e.clone(),
        codec,
        sha256: hex::encode(hash),
        sample_bytes: bytes.len() as u64,
        estimated_archive_bytes: est,
        estimated_seconds: seconds + 3. * start.elapsed().as_secs_f64(),
    }))
}
pub fn plan(scan: &Scan, stop: &AtomicBool, progress: Progress<'_>) -> Result<Plan> {
    let duplicate_review = duplicates(scan, stop, progress)?;
    let duplicate_paths: HashSet<PathBuf> = duplicate_review
        .groups
        .iter()
        .flat_map(|group| group.paths.iter().cloned())
        .collect();
    let mut p = Plan {
        version: 1,
        created_unix: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        roots: scan.roots.clone(),
        candidates: vec![],
        duplicate_review,
        cleanup_review: scan
            .entries
            .iter()
            .filter(|e| e.cleanup_review)
            .map(|e| e.path.clone())
            .collect(),
        scanned: scan.entries.len(),
        skipped: 0,
        errors: vec![],
        truncated: scan.truncated,
        estimated_archive_reduction: 0,
        estimated_seconds: 0.,
        actual_reclaimed_bytes: 0,
    };
    for entry in &scan.entries {
        checkpoint(stop)?;
        if duplicate_paths.contains(&entry.path) {
            p.skipped += 1;
            continue;
        }
        match estimate(entry, scope_for(&p.roots, &entry.path)?, stop, progress) {
            Ok(Some(c)) => {
                p.estimated_archive_reduction +=
                    entry.facts.logical_bytes - c.estimated_archive_bytes;
                p.estimated_seconds += c.estimated_seconds;
                p.candidates.push(c);
            }
            Ok(None) => p.skipped += 1,
            Err(err) => {
                p.skipped += 1;
                if p.errors.len() < 32 {
                    p.errors.push(format!("{}: {err}", entry.path.display()));
                }
            }
        }
    }
    checkpoint(stop)?;
    Ok(p)
}
