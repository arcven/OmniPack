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

const MAX_PATH_BYTES: usize = 16 << 20;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub path: PathBuf,
    pub category: String,
    pub facts: FileFacts,
    pub eligible: bool,
    pub cleanup_review: bool,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Coverage {
    pub path: PathBuf,
    pub state: String,
    pub files: usize,
    pub logical: u64,
    pub allocated: u64,
    pub errors: u64,
    pub excluded: u64,
    pub repeated: u64,
    pub seconds: f64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Scan {
    pub roots: Vec<PathBuf>,
    pub entries: Vec<Entry>,
    pub files: usize,
    pub cleanup: usize,
    pub coverage: Vec<Coverage>,
    #[serde(skip)]
    pub index: Option<crate::index::Index>,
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
        "tmp" | "temp" | "part" | "crdownload" => "Temporary data",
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
    saved: Option<crate::scan_state::State>,
    result: Scan,
    db: rusqlite::Connection,
    directories: HashSet<PathBuf>,
    preview_bytes: usize,
    preview_limit: usize,
    stop: &'a AtomicBool,
    progress: Progress<'a>,
}
impl Walk<'_> {
    fn dir(&mut self, path: &Path, depth: usize) -> Result<()> {
        if self.stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(());
        }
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
        let before = (
            self.result.logical_bytes,
            self.result.allocated_bytes,
            self.result.files,
        );
        for item in dirs {
            crate::control::wait(self.stop);
            if self.stop.load(std::sync::atomic::Ordering::Relaxed) {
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
            let cat = category(&p);
            let stale = md
                .modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|d| d.as_secs() >= 30 * 86400);
            let cleanup_review = stale
                && facts.links == 1
                && facts.attributes & (0x1 | 0x2 | 0x200 | 0x4000) == 0
                && omnipack_platform::temporary_kind(&p).is_some();
            let sparse_or_encrypted = facts.attributes & (0x200 | 0x4000) != 0;
            let eligible = paths::content_allowed(&p)
                && facts.links == 1
                && !sparse_or_encrypted
                && !cleanup_review;
            if p.to_str().is_none() {
                self.result
                    .error(&p, "Path cannot be represented as Unicode");
                continue;
            }
            let entry = Entry {
                path: p,
                category: cat.to_owned(),
                facts,
                eligible,
                cleanup_review,
            };
            if !crate::index::Index::add(&self.db, &entry)? {
                self.result.skipped_links += 1;
                continue;
            }
            self.result.logical_bytes += entry.facts.logical_bytes;
            self.result.allocated_bytes += entry.facts.allocated_bytes;
            self.result.files += 1;
            self.result.cleanup += usize::from(cleanup_review);
            *self.result.categories.entry(cat.to_owned()).or_default() += entry.facts.logical_bytes;
            if self.result.entries.len() < self.preview_limit && self.preview_bytes < MAX_PATH_BYTES
            {
                self.preview_bytes +=
                    entry.path.as_os_str().len() * 2 + std::mem::size_of::<Entry>();
                self.result.entries.push(entry);
            }
            let count = self.result.files as u64;
            let estimate = if count % 64 == 0 {
                self.saved.as_ref().and_then(|s| s.estimate(count))
            } else {
                None
            };
            (self.progress)(estimate.as_deref().unwrap_or("Files indexed"), count);
        }
        let parent = if depth == 0 {
            None
        } else {
            path.parent().and_then(Path::to_str)
        };
        self.db.execute(
            "INSERT INTO folder VALUES(?,?,?,?,?)",
            rusqlite::params![
                path.to_str(),
                parent,
                self.result.logical_bytes - before.0,
                self.result.allocated_bytes - before.1,
                self.result.files - before.2
            ],
        )?;
        Ok(())
    }
}
pub fn scan(roots: &[PathBuf], stop: &AtomicBool, progress: Progress<'_>) -> Result<Scan> {
    indexed_scan(roots, stop, progress, MAX_ENTRIES)
}
pub fn indexed_scan(
    roots: &[PathBuf],
    stop: &AtomicBool,
    progress: Progress<'_>,
    preview: usize,
) -> Result<Scan> {
    walk(roots, stop, progress, preview, None)
}
pub fn resumable_scan(
    roots: &[PathBuf],
    stop: &AtomicBool,
    progress: Progress<'_>,
    checkpoint: &Path,
    resume: bool,
) -> Result<Scan> {
    walk(roots, stop, progress, 0, Some((checkpoint, resume)))
}
fn walk(
    roots: &[PathBuf],
    stop: &AtomicBool,
    progress: Progress<'_>,
    preview: usize,
    saved: Option<(&Path, bool)>,
) -> Result<Scan> {
    ensure!(
        !roots.is_empty() && roots.len() <= 32,
        "Select between one and 32 local scopes"
    );
    let mut scopes = roots
        .iter()
        .map(|p| paths::absolute(p))
        .collect::<Result<Vec<_>>>()?;
    scopes.sort();
    scopes.dedup();
    let (index, db) = crate::index::Index::create()?;
    let mut w = Walk {
        saved: None,
        db,
        directories: HashSet::new(),
        preview_bytes: 0,
        preview_limit: preview.min(MAX_ENTRIES),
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
            files: 0,
            cleanup: 0,
            coverage: vec![],
            index: None,
        },
    };
    if let Some((path, resume)) = saved {
        w.saved = Some(crate::scan_state::State::open(
            &w.db,
            path,
            resume,
            &mut w.result,
        )?);
        for c in &w.result.coverage {
            if c.state.ends_with("Complete") || c.state.contains("Partial") {
                w.directories.insert(c.path.clone());
            }
        }
    }
    for scope in scopes.into_iter().skip(w.result.coverage.len()) {
        let start = Instant::now();
        let before = (
            w.result.files,
            w.result.logical_bytes,
            w.result.allocated_bytes,
            w.result.inaccessible,
            w.result.skipped_protected,
            w.result.skipped_links,
        );
        let state = if stop.load(std::sync::atomic::Ordering::Relaxed) {
            "Not started after cancellation"
        } else if w.directories.iter().any(|prev| scope.starts_with(prev)) {
            "Included in parent scope"
        } else if omnipack_platform::excluded(&scope) {
            w.result.skipped_protected += 1;
            "Excluded"
        } else {
            (w.progress)(
                &format!("Scanning {}", scope.display()),
                w.result.files as u64,
            );
            w.dir(&scope, 0)?;
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                "Cancelled"
            } else if w.result.inaccessible > before.3 {
                w.directories.insert(scope.clone());
                "Partial: access or traversal errors"
            } else {
                w.directories.insert(scope.clone());
                "Complete"
            }
        };
        w.result.truncated |= state.starts_with("Partial") || state.contains("ancel");
        w.result.coverage.push(Coverage {
            path: scope,
            state: state.to_owned(),
            files: w.result.files - before.0,
            logical: w.result.logical_bytes - before.1,
            allocated: w.result.allocated_bytes - before.2,
            errors: w.result.inaccessible - before.3,
            excluded: w.result.skipped_protected - before.4,
            repeated: w.result.skipped_links - before.5,
            seconds: start.elapsed().as_secs_f64(),
        });
        if let Some(ref state_store) = w.saved {
            if !state.contains("ancel") {
                state_store.checkpoint(&w.db, &w.result)?;
            }
        }
    }
    if let Some(ref state) = w.saved {
        state.finish(&w.db, &w.result)?;
    }
    crate::index::Index::finish(w.db, &w.result)?;
    w.result.index = Some(index);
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
    let db = scan
        .index
        .as_ref()
        .context("Missing scan catalog")?
        .open()?;
    db.execute_batch("PRAGMA temp_store=FILE; PRAGMA cache_size=-2048; CREATE TEMP TABLE hashes(size INTEGER, hash TEXT, path TEXT); BEGIN")?;
    let mut errors = Vec::new();
    let mut failed = 0;
    {
        let mut query=db.prepare("SELECT detail FROM file_entry WHERE archive_eligible AND logical_bytes IN
            (SELECT logical_bytes FROM file_entry WHERE archive_eligible AND logical_bytes>0 GROUP BY logical_bytes HAVING COUNT(*)>1)")?;
        let mut rows = query.query([])?;
        let mut save = db.prepare("INSERT INTO hashes VALUES(?,?,?)")?;
        while let Some(row) = rows.next()? {
            checkpoint(stop)?;
            let entry: Entry = serde_json::from_str(&row.get::<_, String>(0)?)?;
            let size = entry.facts.logical_bytes;
            let hash = (|| -> Result<String> {
                let mut f = current(&entry, scope_for(&scan.roots, &entry.path)?)?;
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
                Ok(h) => {
                    save.execute(rusqlite::params![size, h, entry.path.to_str()])?;
                }
                Err(e) => {
                    failed += 1;
                    if errors.len() < 32 {
                        errors.push(format!("{}: {e}", entry.path.display()));
                    }
                }
            }
        }
    }
    db.execute_batch("CREATE INDEX temp.hash_groups ON hashes(size,hash); COMMIT;")?;
    let mut stmt=db.prepare("SELECT size,hash,path FROM hashes JOIN (SELECT size,hash FROM hashes GROUP BY size,hash HAVING count(*)>1) USING(size,hash) ORDER BY size,hash,path")?;
    let mut rows = stmt.query([])?;
    let mut groups: Vec<DuplicateGroup> = Vec::new();
    let mut memory = 0usize;
    while let Some(row) = rows.next()? {
        checkpoint(stop)?;
        let size: u64 = row.get(0)?;
        let hash: String = row.get(1)?;
        let path: String = row.get(2)?;
        memory += path.len() * 2 + 256;
        ensure!(
            memory <= MAX_PATH_BYTES,
            "Duplicate review exceeds the memory budget. Select a smaller folder."
        );
        if groups
            .last()
            .is_none_or(|g| g.sha256 != hash || g.logical_bytes_each != size)
        {
            groups.push(DuplicateGroup {
                sha256: hash,
                logical_bytes_each: size,
                paths: vec![],
            });
        }
        groups.last_mut().unwrap().paths.push(path.into());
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
    if !e.eligible || size < 1024 || e.facts.compressed {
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
        let est = archive::HEADER.saturating_add(
            (encoded.len() as f64 * size as f64 / bytes.len() as f64).ceil() as u64,
        );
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
        cleanup_review: vec![],
        scanned: scan.files,
        skipped: 0,
        errors: vec![],
        truncated: scan.truncated,
        estimated_archive_reduction: 0,
        estimated_seconds: 0.,
        actual_reclaimed_bytes: 0,
    };
    let mut budget = 0usize;
    scan.index
        .as_ref()
        .context("Missing scan catalog")?
        .each(|entry| {
            checkpoint(stop)?;
            if budget > MAX_PATH_BYTES || p.candidates.len() >= MAX_ENTRIES {
                p.truncated = true;
                p.skipped += 1;
                return Ok(());
            }
            if entry.cleanup_review {
                budget += entry.path.as_os_str().len() * 2 + 64;
                p.cleanup_review.push(entry.path.clone());
            }
            if duplicate_paths.contains(&entry.path) {
                p.skipped += 1;
                return Ok(());
            }
            match estimate(&entry, scope_for(&p.roots, &entry.path)?, stop, progress) {
                Ok(Some(c)) => {
                    p.estimated_archive_reduction +=
                        entry.facts.logical_bytes - c.estimated_archive_bytes;
                    p.estimated_seconds += c.estimated_seconds;
                    budget +=
                        entry.path.as_os_str().len() * 2 + std::mem::size_of::<Candidate>() + 256;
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
            Ok(())
        })?;
    checkpoint(stop)?;
    Ok(p)
}
