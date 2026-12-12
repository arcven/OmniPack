use anyhow::{anyhow, ensure, Context, Result};
use omnipack_core::{
    archive,
    catalog::{self, Plan, Scan},
    jobs, security,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager};
type Api<T> = std::result::Result<T, String>;
#[derive(Default)]
struct Data {
    cleanup: Option<(PathBuf, String)>,
    selected_folder: Option<(FolderUse, PathBuf)>,
    scan: Option<Arc<Scan>>,
    plan: Option<Arc<Plan>>,
    report: Option<Arc<Value>>,
    last_export: Option<PathBuf>,
    quarantined: Vec<PathBuf>,
    scanner_blocked: bool,
    #[cfg(feature = "experimental-ntfs")]
    native: Option<(PathBuf, omnipack_platform::FileFacts, String, String)>,
}
#[derive(Default)]
struct Session {
    data: Mutex<Data>,
    busy: AtomicBool,
    stop: AtomicBool,
    pause: Arc<AtomicBool>,
}
impl Session {
    fn data(&self) -> Result<MutexGuard<'_, Data>> {
        self.data
            .lock()
            .map_err(|_| anyhow!("Session interrupted; reopen OmniPack"))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FolderUse {
    Folder,
    Apply,
    SecurityScan,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    SelectFolder {
        purpose: FolderUse,
    },
    Folder {
        approved: PathBuf,
    },
    Drives {
        #[serde(default)]
        resume: bool,
        roots: Vec<String>,
    },
    Duplicates,
    Plan,
    ExportPlan,
    LoadPlan,
    Vault {
        offset: usize,
    },
    VaultFiles {
        id: i64,
        offset: usize,
    },
    VaultRestore {
        id: i64,
        index: usize,
    },
    ExportCatalog,
    Apply {
        #[serde(default)]
        resume: bool,
        #[serde(default)]
        profile: omnipack_core::control::Profile,
        fingerprint: String,
        approved: PathBuf,
    },
    Verify,
    Restore,
    Benchmark,
    Pack,
    Export,
    SecurityScan {
        engine: String,
        approved: PathBuf,
    },
    #[cfg(all(windows, feature = "experimental-ntfs"))]
    WofCopy,
    ExactJpeg,
    ExactFlac,
    #[cfg(windows)]
    CleanupReview {
        path: PathBuf,
    },
    #[cfg(windows)]
    CleanupApply {
        fingerprint: String,
    },
    InspectModel,
    PackModel,
    SecurityFile {
        engine: String,
    },
    ClamUpdate {
        install: bool,
    },
    DefenderStatus,
    DefenderScan {
        mode: String,
        consent: bool,
    },
    DefenderHistory,
    ClamDiagnostics,
    SecurityReview,
    #[cfg(feature = "experimental-ntfs")]
    NativeReview,
    #[cfg(feature = "experimental-ntfs")]
    NativeApply {
        fingerprint: String,
    },
    History,
}
fn picked(p: Option<PathBuf>) -> Result<PathBuf> {
    p.context("Selection cancelled")
}
fn confirmed(s: &Session, purpose: FolderUse, approved: &PathBuf) -> Result<PathBuf> {
    let (selected, path) = s
        .data()?
        .selected_folder
        .take()
        .context("Choose the folder first")?;
    ensure!(
        selected == purpose && path == *approved,
        "The selected folder differs from the confirmation"
    );
    Ok(path)
}
fn archive_file() -> Result<PathBuf> {
    picked(
        rfd::FileDialog::new()
            .add_filter("OmniPack archive", &["omni"])
            .pick_file(),
    )
}
fn ledger(app: &tauri::AppHandle) -> Result<PathBuf> {
    let folder = match std::env::var_os("OMNIPACK_TEST_PROFILE") {
        Some(path)
            if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER")
                .is_some_and(|v| PathBuf::from(v) == PathBuf::from(&path).join("webview")) =>
        {
            omnipack_core::paths::Directory::open(&PathBuf::from(path))?.path
        }
        _ => app.path().app_local_data_dir()?,
    };
    std::fs::create_dir_all(&folder)?;
    Ok(folder.join("operations.sqlite3"))
}
fn present_plan(s: &Session, p: Plan) -> Result<Value> {
    let id = jobs::plan_id(&p)?;
    use omnipack_core::control::Profile;
    let v = json!({"fingerprint":id,"roots":p.roots,
                "estimates":{"quiet":jobs::estimate_for_profile(&p,Profile::Quiet),"balanced":jobs::estimate_for_profile(&p,Profile::Balanced),"maximum":jobs::estimate_for_profile(&p,Profile::Maximum)},"count":p.candidates.len(),
                "estimated_archive_reduction":p.estimated_archive_reduction,"estimated_seconds":p.estimated_seconds,
                "duplicate_groups":p.duplicate_review.groups.len(),"cleanup_files":p.cleanup_review.len(),
                "truncated":p.truncated,"skipped":p.skipped,"errors":p.errors,
                "examples":p.candidates.iter().take(20).map(|c|json!({"path":c.entry.path,"codec":c.codec,"estimated_bytes":c.estimated_archive_bytes})).collect::<Vec<_>>()});
    s.data()?.plan = Some(Arc::new(p));
    Ok(v)
}
fn perform(app: &tauri::AppHandle, s: &Session, action: Action) -> Result<Value> {
    let cancel = &s.stop;
    let started = Instant::now();
    let mut last = started;
    let mut tick = |stage: &str, count: u64| {
        if last.elapsed() >= Duration::from_millis(150)
            || stage.starts_with("Batch ")
            || stage.starts_with("Scanning ")
        {
            let _ = app.emit(
                "work-progress",
                json!({"stage":stage,"count":count,"elapsed":started.elapsed().as_secs_f64()}),
            );
            last = Instant::now();
        }
    };
    let scanned = || {
        s.data()?
            .scan
            .clone()
            .context("Scan a folder or drive first")
    };
    let check_scope = |p: &std::path::Path| -> Result<()> {
        ensure!(
            !s.data()?.scanner_blocked,
            "Review the unfinished system scan in Windows Security"
        );
        ensure!(!s.data()?.quarantined.iter().any(|q|p.starts_with(q)||q.starts_with(p)),"This scope has a scanner finding or an incomplete scan. Review it in your security software.");
        Ok(())
    };
    let result = match action {
        Action::SelectFolder { purpose } => {
            let title = match purpose {
                FolderUse::Folder => "Choose a folder to analyze",
                FolderUse::Apply => "Choose the archive destination",
                FolderUse::SecurityScan => "Choose a folder for the security scan",
            };
            let path = picked(rfd::FileDialog::new().set_title(title).pick_folder())?;
            s.data()?.selected_folder = Some((purpose, path.clone()));
            return Ok(json!(path));
        }
        Action::Folder { .. } | Action::Drives { .. } => {
            let again = matches!(&action, Action::Drives { resume: true, .. });
            let drives_job = matches!(&action, Action::Drives { .. });
            let roots = match action {
                Action::Folder { approved } => vec![confirmed(s, FolderUse::Folder, &approved)?],
                Action::Drives { roots, .. } => {
                    let drives = omnipack_platform::drives()?;
                    ensure!(!roots.is_empty() && roots.len() <= 32, "Select drives");
                    for root in &roots {
                        ensure!(
                            drives.iter().any(|d| &d.root == root
                                && d.accessible
                                && (d.kind == "fixed" || d.kind == "removable")),
                            "Unsupported drive"
                        );
                    }
                    roots.into_iter().map(PathBuf::from).collect()
                }
                _ => unreachable!(),
            };
            let v = if drives_job {
                let checkpoint = ledger(app)?.with_file_name("scan-resume.sqlite3");
                catalog::resumable_scan(&roots, cancel, &mut tick, &checkpoint, again)?
            } else {
                catalog::indexed_scan(&roots, cancel, &mut tick, 0)?
            };
            let summary = json!({"roots":v.roots,"files":v.files,"coverage":v.coverage,"logical":v.logical_bytes,"allocated":v.allocated_bytes,"categories":v.categories,"protected":v.skipped_protected,"hardlinks":v.skipped_links,"inaccessible":v.inaccessible,"truncated":v.truncated,"errors":v.errors,"cleanup":v.cleanup});
            let mut d = s.data()?;
            d.cleanup = None;
            d.scan = Some(Arc::new(v));
            d.plan = None;
            summary
        }
        Action::Duplicates => json!(catalog::duplicates(&*scanned()?, cancel, &mut tick)?),
        Action::Plan => {
            let scan = scanned()?;
            for root in &scan.roots {
                check_scope(root)?;
            }
            let p = catalog::plan(&scan, cancel, &mut tick)?;
            present_plan(s, p)?
        }
        Action::Apply {
            resume,
            profile,
            fingerprint,
            approved,
        } => {
            let p = s.data()?.plan.clone().context("Create a plan first")?;
            for root in &p.roots {
                check_scope(root)?;
            }
            let out = confirmed(s, FolderUse::Apply, &approved)?;
            omnipack_core::worker::apply(
                &p,
                &fingerprint,
                &p.roots,
                &out,
                resume,
                profile,
                cancel,
                &s.pause,
                &mut tick,
            )?
        }
        Action::Pack | Action::PackModel => {
            let model = matches!(action, Action::PackModel);
            let p = picked(
                rfd::FileDialog::new()
                    .set_title("Choose a data file to archive")
                    .pick_file(),
            )?;
            check_scope(&p)?;
            let dest = picked(
                rfd::FileDialog::new()
                    .set_title("Save a new verified archive")
                    .set_file_name(format!(
                        "{}.omni",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    ))
                    .save_file(),
            )?;
            let proof = archive::pack(
                p.parent().context("Missing parent")?,
                &p,
                &dest,
                if model {
                    archive::Codec::Weights
                } else {
                    archive::Codec::Zstd
                },
                None,
                cancel,
                &mut tick,
            )?;
            json!({"source":p,"output":dest,"proof":proof})
        }
        Action::Verify => {
            let source = archive_file()?;
            let proof = archive::recover(&source, None, cancel, &mut tick)?;
            json!({"source":source,"proof":proof})
        }
        Action::VaultFiles { id, offset } => {
            omnipack_core::history::archives(&ledger(app)?, id, offset)?
        }
        Action::VaultRestore { id, index } => {
            let page = omnipack_core::history::archives(&ledger(app)?, id, index)?;
            let entry = &page["entries"][0];
            let src = PathBuf::from(entry["output"].as_str().context("Missing stored archive")?);
            let hash = entry["sha256"].as_str().context("No expected digest")?;
            check_scope(&src)?;
            let original = PathBuf::from(entry["source"].as_str().context("Missing source name")?);
            let name = original
                .file_name()
                .context("Missing filename")?
                .to_string_lossy();
            let out = picked(
                rfd::FileDialog::new()
                    .set_title("Restore verified bytes to a new file")
                    .set_file_name(format!("recovered-{name}"))
                    .save_file(),
            )?;
            let proof = archive::recover_checked(&src, Some(&out), Some(hash), cancel, &mut tick)?;
            json!({"source":src,"output":out,"proof":proof})
        }
        Action::Restore => {
            let a = archive_file()?;
            let suggested = a
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let out = picked(
                rfd::FileDialog::new()
                    .set_title("Choose a new file for recovered content")
                    .set_file_name(suggested)
                    .save_file(),
            )?;
            let proof = archive::recover(&a, Some(&out), cancel, &mut tick)?;
            json!({"source":a,"output":out,"proof":proof})
        }
        Action::Benchmark => json!(jobs::benchmark(
            &picked(
                rfd::FileDialog::new()
                    .set_title("Choose a benchmark source")
                    .pick_file()
            )?,
            cancel
        )?),
        #[cfg(feature = "experimental-ntfs")]
        Action::NativeReview => {
            let p = picked(
                rfd::FileDialog::new()
                    .set_title("Review a text file for an in-place NTFS change")
                    .add_filter(
                        "Text data",
                        &["txt", "csv", "tsv", "json", "xml", "md", "log"],
                    )
                    .pick_file(),
            )?;
            check_scope(&p)?;
            let (facts, sha256) = omnipack_platform::review_native_sha(&p)?;
            let review = json!({"path":p,"before":facts,"sha256":sha256,"requested_compressed":!facts.compressed});
            let id = jobs::fingerprint(&review)?;
            s.data()?.native = Some((p, facts, id.clone(), sha256));
            json!({"review":review,"fingerprint":id})
        }
        #[cfg(feature = "experimental-ntfs")]
        Action::NativeApply { fingerprint } => {
            let (p, facts, id, sha256) = s.data()?.native.take().context("Review a file first")?;
            ensure!(id == fingerprint, "Native approval differs from review");
            check_scope(&p)?;
            let j = picked(
                rfd::FileDialog::new()
                    .set_title("Choose a new audit journal for this in-place operation")
                    .set_file_name("native-operation.jsonl")
                    .save_file(),
            )?;
            let (_pin, j) = omnipack_core::paths::new_output(&j)?;
            let mut journal = std::fs::OpenOptions::new()
                .append(true)
                .create_new(true)
                .open(&j)?;
            let changed = omnipack_platform::set_compression_verified(
                p.parent().context("Missing parent")?,
                &p,
                !facts.compressed,
                &facts,
                Some(&sha256),
                &mut journal,
            )?;
            let mut d = s.data()?;
            d.plan = None;
            d.scan = None;
            json!({"change":changed,"source":p,"journal":j,"sha256":sha256,"reversal":"Review the same file to reverse its NTFS compression state","allocation_delta_bytes":i128::from(changed.before.allocated_bytes)-i128::from(changed.after.allocated_bytes)})
        }
        #[cfg(all(windows, feature = "experimental-ntfs"))]
        Action::WofCopy => {
            let source = picked(
                rfd::FileDialog::new()
                    .set_title("Choose read-mostly text data")
                    .pick_file(),
            )?;
            check_scope(&source)?;
            let dest = picked(
                rfd::FileDialog::new()
                    .set_title("Save a new WOF-compressed copy with the same extension")
                    .save_file(),
            )?;
            jobs::wof_copy(&source, &dest, cancel, &mut tick)?
        }
        Action::ExactFlac => {
            let source = picked(
                rfd::FileDialog::new()
                    .set_title("Choose a PCM WAV recording")
                    .add_filter("Wave", &["wav"])
                    .pick_file(),
            )?;
            check_scope(&source)?;
            let tools = picked(
                rfd::FileDialog::new()
                    .set_title("Choose the Xiph FLAC 1.5.0 Win64 folder")
                    .pick_folder(),
            )?;
            let dest = picked(
                rfd::FileDialog::new()
                    .set_title("Save a new verified FLAC")
                    .set_file_name("recording.flac")
                    .save_file(),
            )?;
            omnipack_core::media::exact(
                omnipack_core::media::Format::Wave,
                &source,
                &dest,
                &tools,
                cancel,
                &mut tick,
            )?
        }
        Action::ExactJpeg => {
            let source = picked(
                rfd::FileDialog::new()
                    .set_title("Choose an original JPEG")
                    .add_filter("JPEG", &["jpg", "jpeg"])
                    .pick_file(),
            )?;
            check_scope(&source)?;
            let tools = picked(
                rfd::FileDialog::new()
                    .set_title("Choose the upstream libjxl 0.13.0 x64 static bin folder")
                    .pick_folder(),
            )?;
            let dest = picked(
                rfd::FileDialog::new()
                    .set_title("Save a new exact JPEG XL archive")
                    .set_file_name("photo.jxl")
                    .save_file(),
            )?;
            omnipack_core::media::exact(
                omnipack_core::media::Format::Jpeg,
                &source,
                &dest,
                &tools,
                cancel,
                &mut tick,
            )?
        }
        #[cfg(windows)]
        Action::CleanupReview { path } => {
            let scan = scanned()?;
            catalog::scope_for(&scan.roots, &path)?;
            check_scope(&path)?;
            let v = omnipack_core::cleanup::review(&path, cancel, &mut tick)?;
            s.data()?.cleanup = Some((
                path,
                v["fingerprint"]
                    .as_str()
                    .context("No review fingerprint")?
                    .to_owned(),
            ));
            v
        }
        #[cfg(windows)]
        Action::CleanupApply { fingerprint } => {
            let (p, id) = s
                .data()?
                .cleanup
                .take()
                .context("Review a temporary file first")?;
            ensure!(fingerprint == id, "Approval changed");
            check_scope(&p)?;
            let backup = picked(
                rfd::FileDialog::new()
                    .set_title("Save a verified recovery archive before recycling")
                    .set_file_name("cleanup-backup.omni")
                    .save_file(),
            )?;
            let v = omnipack_core::cleanup::recycle(&p, &id, &backup, cancel, &mut tick)?;
            let mut d = s.data()?;
            d.scan = None;
            d.plan = None;
            v
        }
        Action::InspectModel => {
            let p = picked(
                rfd::FileDialog::new()
                    .add_filter("Model headers", &["safetensors", "gguf"])
                    .pick_file(),
            )?;
            omnipack_core::models::inspect(&p)?
        }
        Action::DefenderScan { mode, consent } => {
            let report = security::system_scan(&mode, consent, &mut tick)?;
            {
                let mut d = s.data()?;
                d.plan = None;
                if report["review_required"] == true {
                    d.scanner_blocked = true
                } else if mode == "full" {
                    d.scanner_blocked = false
                }
            }
            report
        }
        Action::SecurityReview => {
            security::security_review()?;
            return Ok(Value::Null);
        }
        Action::DefenderHistory => security::detection_history()?,
        Action::ClamDiagnostics => security::clam_diagnostics()?,
        Action::DefenderStatus => security::defender_details()?,
        Action::ClamUpdate { install } => omnipack_core::antivirus::refresh(install, &mut tick)?,
        Action::SecurityScan { .. } | Action::SecurityFile { .. } => {
            let (engine, p) = match action {
                Action::SecurityScan { engine, approved } => {
                    (engine, confirmed(s, FolderUse::SecurityScan, &approved)?)
                }
                Action::SecurityFile { engine } => (
                    engine,
                    picked(
                        rfd::FileDialog::new()
                            .set_title("Choose one file to scan with this antivirus")
                            .pick_file(),
                    )?,
                ),
                _ => unreachable!(),
            };
            let report = security::scan(&engine, &p, &mut tick)?;
            if report["review_required"] == true {
                let mut d = s.data()?;
                d.quarantined.push(p);
                d.plan = None;
            } else {
                s.data()?.quarantined.retain(|q| q != &p);
            }
            report
        }
        Action::History => {
            use std::io::{BufRead, BufReader, Read};
            let file = picked(
                rfd::FileDialog::new()
                    .add_filter("Batch journal", &["jsonl"])
                    .pick_file(),
            )?;
            let handle =
                omnipack_platform::open_read(file.parent().context("Choose a journal")?, &file)?;
            let mut rows = std::collections::VecDeque::new();
            let mut events = 0;
            let mut input = BufReader::new(handle);
            let mut incomplete = false;
            loop {
                omnipack_core::checkpoint(cancel)?;
                let mut line = String::new();
                let n = (&mut input).take(256 * 1024).read_line(&mut line)?;
                if n == 0 {
                    break;
                }
                ensure!(n < 256 * 1024, "Journal line exceeds 256 KiB");
                if !line.ends_with('\n') {
                    incomplete = true;
                    break;
                }
                if rows.len() == 50 {
                    rows.pop_front();
                }
                rows.push_back(serde_json::from_str::<Value>(&line)?);
                events += 1;
            }
            json!({"events":events,"incomplete":incomplete,"journal":file,"recent":rows.into_iter().rev().collect::<Vec<_>>()})
        }
        Action::ExportCatalog => {
            let scan = scanned()?;
            let path = picked(
                rfd::FileDialog::new()
                    .set_title("Save this private SQLite catalog")
                    .set_file_name("scan.omnicatalog")
                    .save_file(),
            )?;
            omnipack_core::catalog_db::save(&scan, &path, cancel)?;
            s.data()?.last_export = Some(path.clone());
            return Ok(json!({"saved":path,"files":scan.files}));
        }
        Action::Vault { offset } => omnipack_core::history::page(&ledger(app)?, offset)?,
        Action::LoadPlan => {
            let path = picked(
                rfd::FileDialog::new()
                    .set_title("Choose the saved approved-plan.json from the batch directory")
                    .add_filter("Archive plan", &["json"])
                    .pick_file(),
            )?;
            let p = jobs::load_plan(&path)?;
            ensure!(
                p.version == 1
                    && !p.roots.is_empty()
                    && p.roots.len() <= 32
                    && !p.candidates.is_empty()
                    && p.candidates.len() <= 50_000,
                "Unsupported archive plan"
            );
            for root in &p.roots {
                check_scope(root)?;
            }
            let expected = path
                .parent()
                .context("Choose a batch plan")?
                .file_name()
                .context("Choose a batch folder")?
                .to_string_lossy();
            ensure!(
                expected == format!("omnipack-{}", &jobs::plan_id(&p)?[..16]),
                "Choose the approved plan stored in its original batch folder"
            );
            present_plan(s, p)?
        }
        Action::ExportPlan => {
            let plan = s.data()?.plan.clone().context("Build a plan first")?;
            let path = picked(
                rfd::FileDialog::new()
                    .set_title("Save the full plan")
                    .set_file_name("omnipack-plan.json")
                    .save_file(),
            )?;
            jobs::save_json(&path, &*plan)?;
            s.data()?.last_export = Some(path.clone());
            return Ok(json!({"saved":path}));
        }
        Action::Export => {
            let d = s.data()?;
            let report = d.report.clone().context("Run an operation first")?;
            drop(d);
            let p = picked(
                rfd::FileDialog::new()
                    .set_title("Export report to a new JSON file")
                    .set_file_name("omnipack-report.json")
                    .save_file(),
            )?;
            jobs::save_json(&p, &*report)?;
            s.data()?.last_export = Some(p.clone());
            return Ok(json!({"saved":p}));
        }
    };
    s.data()?.report = Some(Arc::new(result.clone()));
    Ok(result)
}
#[tauri::command]
async fn work(app: tauri::AppHandle, action: Action) -> Api<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let s = app.state::<Session>();
        let _job = s
            .data
            .lock()
            .map_err(|_| "Session unavailable".to_string())?;
        if s.busy.swap(true, Ordering::AcqRel) {
            return Err("An operation is in progress".into());
        }
        s.stop.store(false, Ordering::Release);
        s.pause.store(false, Ordering::Release);
        drop(_job);
        struct Release<'a>(&'a AtomicBool);
        impl Drop for Release<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release);
            }
        }
        let _guard = Release(&s.busy);
        let tracked = match &action {
            Action::Apply {
                fingerprint,
                approved,
                ..
            } if fingerprint.len() == 64 && fingerprint.bytes().all(|c| c.is_ascii_hexdigit()) => {
                let dir = approved.join(format!("omnipack-{}", &fingerprint[..16]));
                Some((
                    "archive batch",
                    json!({"directory":dir,"journal":dir.join("journal.jsonl"),"fingerprint":fingerprint}),
                ))
            }
            Action::Pack | Action::PackModel => Some(("archive copy", json!({}))),
            Action::SecurityScan{engine,..} | Action::SecurityFile{engine} =>Some(("antivirus check",json!({"engine":engine}))),
            Action::DefenderScan{mode,..}=>Some(("Defender scan",json!({"mode":mode}))),
            Action::Restore | Action::VaultRestore{..} => Some(("restore", json!({}))),
            Action::ExactFlac => Some(("exact WAV", json!({}))),
            Action::ExactJpeg => Some(("exact JPEG", json!({}))),
            #[cfg(windows)]
            Action::CleanupApply { .. } => Some(("recycle", json!({}))),
            #[cfg(all(windows, feature = "experimental-ntfs"))]
            Action::WofCopy => Some(("WOF copy", json!({}))),
            #[cfg(feature = "experimental-ntfs")]
            Action::NativeApply { .. } => Some(("NTFS change", json!({}))),
            _ => None,
        };
        let record = if let Some((kind, initial)) = tracked {
            let path = ledger(&app).map_err(|e| e.to_string())?;
            let id =
                omnipack_core::history::begin(&path, kind, &initial).map_err(|e| e.to_string())?;
            Some((path, id, kind, initial))
        } else {
            None
        };
        let result = omnipack_core::control::run(
            omnipack_core::control::Profile::Maximum,
            s.pause.clone(),
            || perform(&app, &s, action),
        );
        if let Some((path, id, kind, mut details)) = record {
            let state = match &result {
                Ok(v) => {
                    for key in [
                        "source",
                        "output",
                        "directory",
                        "journal",
                        "sha256",
                        "worker_limits",
                        "actual_reclaimed_bytes", "exit_code","status","elapsed_seconds","review_required",
                        "reversal",
                        "verified",
                        "failed",
                        "engine_seconds",
                    ] {
                        if let Some(value) = v.get(key) {
                            details[key] = value.clone();
                        }
                    }
                    if let Some(hash) = v
                        .pointer("/proof/original_sha256")
                        .or(v.pointer("/change/sha256"))
                    {
                        details["sha256"] = hash.clone();
                    }
                    if details["reversal"].is_null() {
                        details["reversal"] = match kind {
                            "archive batch" => json!("Open the batch journal to match output names, then restore a verified archive to a new file."),
                            "archive copy" => json!("Use Recovery to restore this archive to a new file."),
                            "WOF copy" | "restore" => json!("A separate file was created. The source was preserved."),
                            "exact JPEG" | "exact WAV" => v["recovery"].clone(),
                            _ => Value::Null,
                        };
                    }
                    if v["review_required"]==true || v["exit_code"].as_i64().is_some_and(|rc|rc!=0){"review required"}else if v["cancelled"] == true {
                        "cancelled"
                    } else if v["failed"].as_u64().unwrap_or(0) > 0 {
                        "partial"
                    } else {
                        "completed"
                    }
                }
                Err(e) => {
                    details["error"] = json!(e.to_string());
                    "incomplete"
                }
            };
            omnipack_core::history::finish(&path, id, state, &details)
                .map_err(|e| format!("Operation ended; local history update failed: {e}"))?;
        }
        result.map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn set_paused(s: tauri::State<'_, Session>, paused: bool) {
    s.pause.store(paused, Ordering::Release);
}
#[tauri::command]
fn cancel(s: tauri::State<'_, Session>) {
    s.stop.store(true, Ordering::Release);
}
#[tauri::command]
fn show_output_folder(s: tauri::State<'_, Session>, path: PathBuf) -> Api<()> {
    fn show(s: &Session, path: PathBuf) -> Result<()> {
        let data = s.data()?;
        let report = data.report.as_deref();
        let from_report = ["output", "directory", "journal"].iter().any(|key| {
            report
                .and_then(|r| r.get(*key))
                .and_then(Value::as_str)
                .is_some_and(|p| std::path::Path::new(p) == path)
        });
        ensure!(
            from_report || data.last_export.as_ref() == Some(&path),
            "Choose a current operation output"
        );
        drop(data);
        let parent = if path.is_dir() {
            path.as_path()
        } else {
            path.parent().context("Output folder unavailable")?
        };
        let folder = omnipack_core::paths::Directory::open(parent)?;
        let windows = std::env::var_os("SystemRoot").context("Windows folder unavailable")?;
        std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
            .arg(&folder.path)
            .spawn()?;
        Ok(())
    }
    show(&s, path).map_err(|e| format!("{e:#}"))
}
#[tauri::command]
fn drives() -> Api<Value> {
    omnipack_platform::drives()
        .map(|d| json!(d))
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn scanners() -> Value {
    security::status()
}
#[tauri::command]
async fn telemetry() -> Api<Value> {
    tauri::async_runtime::spawn_blocking(|| {
        omnipack_platform::telemetry()
            .map(|t| json!(t))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn rows(
    s: tauri::State<'_, Session>,
    offset: usize,
    category: String,
    cleanup: bool,
) -> Api<Value> {
    let d = s.data().map_err(|e| e.to_string())?;
    let scan = d.scan.as_ref().ok_or("Scan a folder or drive first")?;
    let (total, entries) = scan
        .index
        .as_ref()
        .ok_or("No catalog")?
        .page(offset, 100, &category, cleanup)
        .map_err(|e| e.to_string())?;
    Ok(json!({"total":total,"entries":entries}))
}
#[tauri::command]
fn folders(s: tauri::State<'_, Session>, parent: Option<String>, offset: usize) -> Api<Value> {
    let d = s.data().map_err(|e| e.to_string())?;
    let scan = d.scan.as_ref().ok_or("Scan a folder or drive first")?;
    scan.index
        .as_ref()
        .ok_or("No catalog")?
        .folders(parent.as_deref(), offset)
        .map(|v| json!(v))
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn native_available() -> bool {
    cfg!(feature = "experimental-ntfs")
}
pub fn run() {
    tauri::Builder::default()
        .manage(Session::default())
        .invoke_handler(tauri::generate_handler![
            work,
            show_output_folder,
            set_paused,
            cancel,
            drives,
            scanners,
            telemetry,
            rows,
            folders,
            native_available
        ])
        .run(tauri::generate_context!())
        .expect("OmniPack desktop runtime");
}
