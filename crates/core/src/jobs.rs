use crate::{
    archive,
    catalog::{current, scope_for, Plan},
    checkpoint, paths, Progress,
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub fn fingerprint(value: &impl Serialize) -> Result<String> {
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(value)?)))
}
pub fn plan_id(plan: &Plan) -> Result<String> {
    fingerprint(plan)
}

pub fn save_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let (dir, path) = paths::new_output(path)?;
    let mut file = tempfile::NamedTempFile::new_in(dir.path)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    file.write_all(b"\n")?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path)?;
    Ok(())
}
pub fn load_plan(path: &Path) -> Result<Plan> {
    let path = paths::absolute(path)?;
    let mut f = omnipack_platform::open_read(path.parent().context("Select a plan")?, &path)?;
    ensure!(f.metadata()?.len() <= 64 << 20, "Plan exceeds 64 MiB");
    let mut buf = Vec::new();
    Read::by_ref(&mut f)
        .take((64 << 20) + 1)
        .read_to_end(&mut buf)?;
    ensure!(buf.len() <= 64 << 20, "Plan exceeds 64 MiB");
    Ok(serde_json::from_slice(&buf)?)
}

#[derive(Serialize)]
pub struct Batch {
    pub verified: usize,
    pub failed: usize,
    pub cancelled: bool,
    pub directory: PathBuf,
    pub actual_reclaimed_bytes: u64,
}
fn event(journal: &mut File, record: serde_json::Value) -> Result<()> {
    serde_json::to_writer(&mut *journal, &record)?;
    journal.write_all(b"\n")?;
    journal.sync_all()?;
    Ok(())
}
pub fn execute(
    plan: &Plan,
    id: &str,
    scopes: &[PathBuf],
    out: &Path,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Batch> {
    ensure!(
        plan.version == 1 && id == plan_id(plan)?,
        "Approval fingerprint differs from reviewed plan"
    );
    ensure!(
        !plan.candidates.is_empty() && plan.candidates.len() <= 50_000,
        "No executable candidates or invalid count"
    );
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    ensure!(
        plan.created_unix <= now && now - plan.created_unix <= 24 * 3600,
        "Plan expired; scan again"
    );
    let mut approved = scopes
        .iter()
        .map(|p| paths::absolute(p))
        .collect::<Result<Vec<_>>>()?;
    approved.sort();
    approved.dedup();
    ensure!(
        approved == plan.roots,
        "Approved scopes differ from the plan"
    );
    let parent = paths::Directory::open(out)?;
    let directory = parent.path.join(format!("omnipack-{}", &id[..16]));
    fs::create_dir(&directory).context("Choose a fresh output location for this plan")?;
    let _pin = paths::Directory::open(&directory)?;
    let mut journal = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(directory.join("journal.jsonl"))?;
    event(
        &mut journal,
        json!({"event":"approved","plan":id,"files":plan.candidates.len(),"unix":now,"action":"create verified archive copies"}),
    )?;
    let mut batch = Batch {
        verified: 0,
        failed: 0,
        cancelled: false,
        directory: directory.clone(),
        actual_reclaimed_bytes: 0,
    };
    for (index, c) in plan.candidates.iter().enumerate() {
        if checkpoint(stop).is_err() {
            batch.cancelled = true;
            break;
        }
        let dest = directory.join(format!("{:06}.omni", index + 1));
        event(
            &mut journal,
            json!({"event":"started","source":c.entry.path,"archive":dest.file_name(),"index":index+1}),
        )?;
        let result = (|| -> Result<archive::Proof> {
            let root = scope_for(&approved, &c.entry.path)?;
            let _same = current(&c.entry, root)?;
            ensure!(
                c.entry.eligible && !c.entry.cleanup_review && !c.entry.facts.compressed,
                "Candidate is ineligible"
            );
            archive::pack(
                root,
                &c.entry.path,
                &dest,
                c.codec,
                Some(&c.sha256),
                stop,
                progress,
            )
        })();
        match result {
            Ok(proof) => {
                event(
                    &mut journal,
                    json!({"event":"verified","index":index+1,"proof":proof}),
                )?;
                batch.verified += 1;
            }
            Err(e) => {
                event(
                    &mut journal,
                    json!({"event":"failed","index":index+1,"message":format!("{e:#}")}),
                )?;
                batch.failed += 1;
            }
        }
        progress("Batch files finished", (index + 1) as u64);
    }
    batch.cancelled |= stop.load(std::sync::atomic::Ordering::Relaxed);
    event(&mut journal, json!({"event":"finished","summary":batch}))?;
    Ok(batch)
}

pub fn benchmark(path: &Path, stop: &AtomicBool) -> Result<serde_json::Value> {
    let p = paths::absolute(path)?;
    ensure!(paths::content_allowed(&p), "Unsupported source");
    let mut f = omnipack_platform::open_read(p.parent().context("Select a file")?, &p)?;
    let size = f.metadata()?.len();
    let sample = crate::catalog::sample(&mut f, size)?;
    let mut rows = vec![];
    for codec in archive::CODECS {
        let mut output = Vec::new();
        let t = Instant::now();
        let (_, h) = archive::encode(
            codec,
            &mut &sample[..],
            &mut output,
            sample.len() as u64,
            stop,
            &mut |_, _| {},
        )?;
        let encode_ms = t.elapsed().as_secs_f64() * 1000.;
        let t = Instant::now();
        let (n, restored) = archive::decode(
            codec,
            &output[..],
            &mut std::io::sink(),
            sample.len() as u64,
            stop,
            &mut |_, _| {},
        )?;
        ensure!(
            n == sample.len() as u64 && restored == h,
            "Benchmark integrity error"
        );
        rows.push(json!({"codec":codec,"payload_bytes":output.len(),"encode_ms":encode_ms,"decode_verify_ms":t.elapsed().as_secs_f64()*1000.,"verified":true}));
    }
    Ok(
        json!({"sample_bytes":sample.len(),"source_bytes":size,"method":"Up to three 32 KiB windows; single warm-cache trial. SHA-256 included in times.","measurements":rows}),
    )
}
