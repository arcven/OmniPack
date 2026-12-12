use anyhow::{ensure, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use omnipack_core::{archive, catalog, jobs, paths, security};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

#[derive(Parser)]
#[command(
    version,
    about = "Local storage analysis and verified compression. Commands print JSON; progress goes to stderr."
)]
struct Cli {
    #[arg(long, global = true, help = "Save a new JSON report")]
    output: Option<PathBuf>,
    #[arg(long, global = true, help = "Suppress progress on stderr")]
    quiet: bool,
    #[command(subcommand)]
    command: Cmd,
}
#[derive(clap::Args)]
struct Scope {
    #[arg(
        value_name = "FOLDER",
        required_unless_present = "all_fixed",
        conflicts_with = "all_fixed"
    )]
    roots: Vec<PathBuf>,
    #[arg(
        long,
        help = "Read accessible eligible files on all detected fixed local drives"
    )]
    all_fixed: bool,
}
impl Scope {
    fn get(self) -> Result<Vec<PathBuf>> {
        if self.all_fixed {
            let roots = omnipack_platform::drives()?
                .into_iter()
                .filter(|v| v.auto_select && v.accessible)
                .map(|v| PathBuf::from(v.root))
                .collect::<Vec<_>>();
            ensure!(!roots.is_empty(), "No accessible fixed drives");
            Ok(roots)
        } else {
            self.roots.iter().map(|p| paths::absolute(p)).collect()
        }
    }
}
#[derive(ValueEnum, Clone)]
enum Method {
    Store,
    Lz4,
    Zstd,
    Xz,
    Weights,
}
impl From<Method> for archive::Codec {
    fn from(m: Method) -> Self {
        match m {
            Method::Store => Self::Store,
            Method::Lz4 => Self::Lz4,
            Method::Zstd => Self::Zstd,
            Method::Xz => Self::Xz,
            Method::Weights => Self::Weights,
        }
    }
}
#[derive(Subcommand)]
enum Cmd {
    Drives,
    Telemetry,
    #[cfg(feature = "experimental-ntfs")]
    #[command(
        about = "Review or approve one in-place NTFS attribute change for an eligible text file"
    )]
    Native {
        source: PathBuf,
        #[arg(value_parser=["compress","expand"])]
        action: String,
        #[arg(long, requires = "journal")]
        approve: Option<String>,
        #[arg(long, requires = "approve")]
        journal: Option<PathBuf>,
    },
    #[command(alias = "analyze")]
    Scan {
        #[command(flatten)]
        scope: Scope,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long,default_value_t=1000,value_parser=clap::value_parser!(u32).range(1..=10000))]
        limit: u32,
    },
    #[command(about = "Save a new, queryable SQLite snapshot of selected folders")]
    Snapshot {
        #[command(flatten)]
        scope: Scope,
        #[arg(long)]
        destination: PathBuf,
    },
    Duplicates(Scope),
    CleanupPreview(Scope),
    #[cfg(windows)]
    Cleanup {
        source: PathBuf,
        #[arg(long, requires = "backup")]
        approve: Option<String>,
        #[arg(long, requires = "approve")]
        backup: Option<PathBuf>,
    },
    #[command(
        alias = "estimate",
        about = "Create a read-only sampled archive-copy plan; use --output to save"
    )]
    Plan(Scope),
    #[command(about = "Execute a reviewed plan by fingerprint into a new batch folder")]
    Apply {
        #[arg(
            long,
            help = "Continue this exact journal and verify existing archives"
        )]
        resume: bool,
        #[arg(long,default_value="balanced",value_parser=["quiet","balanced","maximum"])]
        profile: String,
        plan: PathBuf,
        destination: PathBuf,
        #[arg(long, required = true)]
        approve: String,
        #[arg(long = "root", required = true)]
        roots: Vec<PathBuf>,
    },
    Compress {
        source: PathBuf,
        destination: PathBuf,
        #[arg(long, value_enum, default_value = "zstd")]
        codec: Method,
    },
    Decompress {
        archive: PathBuf,
        new_file: PathBuf,
    },
    Verify {
        archive: PathBuf,
    },
    Benchmark {
        source: PathBuf,
    },
    #[cfg(all(windows, feature = "experimental-ntfs"))]
    WofCopy {
        source: PathBuf,
        destination: PathBuf,
    },
    ExactFlac {
        source: PathBuf,
        destination: PathBuf,
        #[arg(long)]
        tools: PathBuf,
    },
    ExactJpeg {
        source: PathBuf,
        destination: PathBuf,
        #[arg(long)]
        tools: PathBuf,
    },
    InspectModel {
        source: PathBuf,
    },
    SecurityStatus,
    DefenderStatus,
    DefenderHistory,
    ClamDiagnostics,
    ClamUpdate {
        #[arg(long)]
        install: bool,
    },
    DefenderScan {
        #[arg(value_parser=["quick","full"])]
        mode: String,
        #[arg(long)]
        allow_vendor_remediation: bool,
    },
    #[command(about = "Request a custom scan. Defender may use its existing cloud settings.")]
    SecurityScan {
        #[arg(value_parser=["defender","clamav"])]
        engine: String,
        scope: PathBuf,
    },
}
fn run() -> Result<()> {
    let cli = Cli::parse();
    let stop = Arc::new(AtomicBool::new(false));
    let signal = stop.clone();
    ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed))?;
    let mut last = Instant::now();
    let mut progress = |s: &str, n: u64| {
        if !cli.quiet && last.elapsed() >= Duration::from_millis(300) {
            eprintln!("{s}: {n}");
            last = Instant::now();
        }
    };
    let value: Value = match cli.command {
        #[cfg(feature = "experimental-ntfs")]
        Cmd::Native {
            source,
            action,
            approve,
            journal,
        } => {
            let p = paths::absolute(&source)?;
            let (facts, sha256) = omnipack_platform::review_native_sha(&p)?;
            ensure!(
                facts.compressed != (action == "compress"),
                "File is already in the requested state"
            );
            let review = json!({"action":action,"source":p,"identity":facts,"sha256":sha256,"effects":"Change NTFS compression in place and verify the default data stream"});
            let fingerprint = jobs::fingerprint(&review)?;
            if let Some(id) = approve {
                ensure!(
                    id == fingerprint,
                    "Reviewed native file or requested action changed"
                );
                let (pin, j) = paths::new_output(&journal.context("Choose a new journal")?)?;
                let mut f = std::fs::OpenOptions::new()
                    .append(true)
                    .create_new(true)
                    .open(j)?;
                let result = omnipack_platform::set_compression_verified(
                    p.parent().context("Missing parent")?,
                    &p,
                    action == "compress",
                    &facts,
                    Some(&sha256),
                    &mut f,
                )?;
                drop(pin);
                json!(result)
            } else {
                json!({"review":review,"fingerprint":fingerprint})
            }
        }
        Cmd::Drives => json!(omnipack_platform::drives()?),
        Cmd::Telemetry => {
            let a = omnipack_platform::telemetry()?;
            std::thread::sleep(Duration::from_millis(250));
            let b = omnipack_platform::telemetry()?;
            let rates = b.disk_rates_since(&a);
            json!({"cpu_percent":b.cpu_percent_since(&a),"disk_read_bytes_per_second":rates.map(|r|r.0),"disk_write_bytes_per_second":rates.map(|r|r.1),"sample":b})
        }
        Cmd::Scan {
            scope,
            offset,
            limit,
        } => {
            let mut scan = catalog::indexed_scan(&scope.get()?, &stop, &mut progress, 0)?;
            scan.entries = scan
                .index
                .as_ref()
                .context("Missing scan index")?
                .page(offset, limit as usize, "", false)?
                .1;
            let mut report = json!(scan);
            report["offset"] = json!(offset);
            report["page_size"] = json!(limit);
            report
        }
        Cmd::Snapshot { scope, destination } => {
            let scan = catalog::indexed_scan(&scope.get()?, &stop, &mut progress, 0)?;
            omnipack_core::catalog_db::save(&scan, &destination, &stop)?;
            json!({"catalog":destination,"files":scan.files,"partial":scan.truncated,"coverage":scan.coverage})
        }
        Cmd::Duplicates(s) => {
            let v = catalog::indexed_scan(&s.get()?, &stop, &mut progress, 0)?;
            json!(catalog::duplicates(&v, &stop, &mut progress)?)
        }
        #[cfg(windows)]
        Cmd::Cleanup {
            source,
            approve,
            backup,
        } => match approve {
            Some(id) => omnipack_core::cleanup::recycle(
                &source,
                &id,
                &backup.context("Choose a recovery destination")?,
                &stop,
                &mut progress,
            )?,
            None => omnipack_core::cleanup::review(&source, &stop, &mut progress)?,
        },
        Cmd::CleanupPreview(s) => {
            let v = catalog::indexed_scan(&s.get()?, &stop, &mut progress, 0)?;
            let (total, candidates) = v
                .index
                .as_ref()
                .context("Missing catalog")?
                .page(0, 1000, "", true)?;
            json!({"review_only":true,"scope_truncated":v.truncated,"total":total,"page_size":1000,"inaccessible":v.inaccessible,"rule":"Temporary-file extension and last modification at least 30 days ago","candidates":candidates})
        }
        Cmd::Plan(s) => {
            let v = catalog::indexed_scan(&s.get()?, &stop, &mut progress, 0)?;
            let p = catalog::plan(&v, &stop, &mut progress)?;
            eprintln!("Approval fingerprint: {}", jobs::plan_id(&p)?);
            json!(p)
        }
        Cmd::Apply {
            resume,
            profile,
            plan,
            destination,
            approve,
            roots,
        } => {
            let profile = serde_json::from_value(json!(profile))?;
            let batch =
                omnipack_core::control::run(profile, Arc::new(AtomicBool::new(false)), || {
                    jobs::execute_reviewed(
                        &jobs::load_plan(&plan)?,
                        &approve,
                        &roots,
                        &destination,
                        &stop,
                        &mut progress,
                        resume,
                    )
                })?;
            let v = json!(batch);
            if batch.failed > 0 || batch.cancelled {
                if let Some(p) = &cli.output {
                    jobs::save_json(p, &v)?;
                }
                println!("{}", omnipack_core::pretty_json(&v)?);
                anyhow::bail!("Batch incomplete; see journal");
            }
            v
        }
        Cmd::Compress {
            source,
            destination,
            codec,
        } => {
            let p = paths::absolute(&source)?;
            json!(archive::pack(
                p.parent().context("Choose a source file")?,
                &p,
                &destination,
                codec.into(),
                None,
                &stop,
                &mut progress
            )?)
        }
        Cmd::Decompress { archive, new_file } => json!(archive::recover(
            &archive,
            Some(&new_file),
            &stop,
            &mut progress
        )?),
        Cmd::Verify { archive } => json!(archive::recover(&archive, None, &stop, &mut progress)?),
        Cmd::Benchmark { source } => jobs::benchmark(&source, &stop)?,
        #[cfg(all(windows, feature = "experimental-ntfs"))]
        Cmd::WofCopy {
            source,
            destination,
        } => jobs::wof_copy(&source, &destination, &stop, &mut progress)?,
        Cmd::ExactFlac {
            source,
            destination,
            tools,
        } => omnipack_core::media::exact(
            omnipack_core::media::Format::Wave,
            &source,
            &destination,
            &tools,
            &stop,
            &mut progress,
        )?,
        Cmd::ExactJpeg {
            source,
            destination,
            tools,
        } => omnipack_core::media::exact(
            omnipack_core::media::Format::Jpeg,
            &source,
            &destination,
            &tools,
            &stop,
            &mut progress,
        )?,
        Cmd::InspectModel { source } => omnipack_core::models::inspect(&source)?,
        Cmd::DefenderHistory => security::detection_history()?,
        Cmd::ClamUpdate { install } => omnipack_core::antivirus::refresh(install, &mut progress)?,
        Cmd::ClamDiagnostics => security::clam_diagnostics()?,
        Cmd::DefenderScan {
            mode,
            allow_vendor_remediation,
        } => security::system_scan(&mode, allow_vendor_remediation, &mut progress)?,
        Cmd::SecurityStatus => security::status(),
        Cmd::DefenderStatus => security::defender_details()?,
        Cmd::SecurityScan { engine, scope } => security::scan(&engine, &scope, &mut progress)?,
    };
    if let Some(path) = cli.output {
        jobs::save_json(&path, &value)?;
    } else {
        println!("{}", omnipack_core::pretty_json(&value)?);
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("OmniPack: {e:#}");
        std::process::exit(1)
    }
}
