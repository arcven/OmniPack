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
    selected_folder: Option<(FolderUse, PathBuf)>,
    scan: Option<Arc<Scan>>,
    plan: Option<Arc<Plan>>,
    report: Option<Arc<Value>>,
    last_export: Option<PathBuf>,
    quarantined: Vec<PathBuf>,
    #[cfg(feature = "experimental-ntfs")]
    native: Option<(PathBuf, omnipack_platform::FileFacts, String)>,
}
#[derive(Default)]
struct Session {
    data: Mutex<Data>,
    busy: AtomicBool,
    stop: AtomicBool,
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
        roots: Vec<String>,
    },
    Duplicates,
    Plan,
    ExportPlan,
    ExportCatalog,
    Apply {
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
    DefenderStatus,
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
fn perform(app: &tauri::AppHandle, s: &Session, action: Action) -> Result<Value> {
    let cancel = &s.stop;
    let mut last = Instant::now();
    let mut tick = |stage: &str, count: u64| {
        if last.elapsed() >= Duration::from_millis(150) {
            let _ = app.emit("work-progress", json!({"stage":stage,"count":count}));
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
            let roots = match action {
                Action::Folder { approved } => vec![confirmed(s, FolderUse::Folder, &approved)?],
                Action::Drives { roots } => {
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
            let v = catalog::scan(&roots, cancel, &mut tick)?;
            let summary = json!({"roots":v.roots,"files":v.entries.len(),"logical":v.logical_bytes,"allocated":v.allocated_bytes,"categories":v.categories,"protected":v.skipped_protected,"hardlinks":v.skipped_links,"inaccessible":v.inaccessible,"truncated":v.truncated,"errors":v.errors,"cleanup":v.entries.iter().filter(|e|e.cleanup_review).count()});
            let mut d = s.data()?;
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
            let id = jobs::plan_id(&p)?;
            let v = json!({"fingerprint":id,"roots":p.roots,"count":p.candidates.len(),
                "estimated_archive_reduction":p.estimated_archive_reduction,"estimated_seconds":p.estimated_seconds,
                "duplicate_groups":p.duplicate_review.groups.len(),"cleanup_files":p.cleanup_review.len(),
                "truncated":p.truncated,"skipped":p.skipped,"errors":p.errors,
                "examples":p.candidates.iter().take(20).map(|c|json!({"path":c.entry.path,"codec":c.codec,"estimated_bytes":c.estimated_archive_bytes})).collect::<Vec<_>>()});
            s.data()?.plan = Some(Arc::new(p));
            v
        }
        Action::Apply {
            fingerprint,
            approved,
        } => {
            let p = s.data()?.plan.clone().context("Create a plan first")?;
            for root in &p.roots {
                check_scope(root)?;
            }
            let out = confirmed(s, FolderUse::Apply, &approved)?;
            json!(jobs::execute(
                &p,
                &fingerprint,
                &p.roots,
                &out,
                cancel,
                &mut tick
            )?)
        }
        Action::Pack => {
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
                archive::Codec::Zstd,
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
            let facts = omnipack_platform::review_native(&p)?;
            let review = json!({"path":p,"before":facts,"requested_compressed":!facts.compressed});
            let id = jobs::fingerprint(&review)?;
            s.data()?.native = Some((p, facts, id.clone()));
            json!({"review":review,"fingerprint":id})
        }
        #[cfg(feature = "experimental-ntfs")]
        Action::NativeApply { fingerprint } => {
            let (p, facts, id) = s.data()?.native.take().context("Review a file first")?;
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
            let changed = omnipack_platform::set_compression(
                p.parent().context("Missing parent")?,
                &p,
                !facts.compressed,
                &facts,
                &mut journal,
            )?;
            let mut d = s.data()?;
            d.plan = None;
            d.scan = None;
            json!({"change":changed,"journal":j,"allocation_delta_bytes":i128::from(changed.before.allocated_bytes)-i128::from(changed.after.allocated_bytes)})
        }
        Action::DefenderStatus => security::defender_details()?,
        Action::SecurityScan { engine, approved } => {
            let p = confirmed(s, FolderUse::SecurityScan, &approved)?;
            let report = security::scan(&engine, &p)?;
            if report["exit_code"].as_i64() != Some(0) {
                let mut d = s.data()?;
                d.quarantined.push(p);
                d.plan = None;
            }
            report
        }
        Action::History => {
            use std::io::{BufRead, BufReader};
            let file = picked(
                rfd::FileDialog::new()
                    .add_filter("Batch journal", &["jsonl"])
                    .pick_file(),
            )?;
            let handle =
                omnipack_platform::open_read(file.parent().context("Choose a journal")?, &file)?;
            ensure!(
                handle.metadata()?.len() <= 8 << 20,
                "Journal exceeds the 8 MiB viewer limit"
            );
            let mut rows = vec![];
            for line in BufReader::new(handle).lines() {
                rows.push(serde_json::from_str::<Value>(&line?)?);
            }
            json!({"events":rows.len(),"recent":rows.into_iter().rev().take(50).collect::<Vec<_>>()})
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
            return Ok(json!({"saved":path,"files":scan.entries.len()}));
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
        drop(_job);
        struct Release<'a>(&'a AtomicBool);
        impl Drop for Release<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release);
            }
        }
        let _guard = Release(&s.busy);
        perform(&app, &s, action).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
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
fn telemetry() -> Api<Value> {
    omnipack_platform::telemetry()
        .map(|t| json!(t))
        .map_err(|e| e.to_string())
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
    let mut selected = scan
        .entries
        .iter()
        .filter(|e| {
            (category.is_empty() || e.category == category) && (!cleanup || e.cleanup_review)
        })
        .collect::<Vec<_>>();
    selected.sort_unstable_by_key(|e| std::cmp::Reverse(e.facts.logical_bytes));
    Ok(
        json!({"total":selected.len(),"entries":selected.into_iter().skip(offset).take(100).collect::<Vec<_>>()}),
    )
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
            cancel,
            drives,
            scanners,
            telemetry,
            rows,
            native_available
        ])
        .run(tauri::generate_context!())
        .expect("OmniPack desktop runtime");
}
