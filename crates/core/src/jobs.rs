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
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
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
    pub reused: usize,
    pub estimated_seconds: f64,
    pub profile: crate::control::Profile,
    pub estimated_with_profile_seconds: f64,
    pub estimated_process_wall_seconds: f64,
    pub worker_cpu_seconds: Option<f64>,
    pub process_io_bytes: Option<u64>,
    pub process_private_bytes: Option<u64>,
    pub engine_seconds: f64,
    pub forecast_error_seconds: f64,
}
fn event(journal: &mut File, record: serde_json::Value) -> Result<()> {
    serde_json::to_writer(&mut *journal, &record)?;
    journal.write_all(b"\n")?;
    journal.sync_all()?;
    Ok(())
}
// Each writer reads the source for approval, encoding and the final
// recheck, decodes it once, and checks the packed payload twice.
fn file_seconds(c: &crate::catalog::Candidate, profile: crate::control::Profile) -> f64 {
    let (_, rate, duty) = profile.limits();
    let bytes = 4. * c.entry.facts.logical_bytes as f64
        + 2. * c.estimated_archive_bytes.saturating_sub(archive::HEADER) as f64;
    let pacing = if rate == 0 { 0. } else { bytes / rate as f64 };
    // Median per-file journal, open and sync residual from the short Windows trials.
    (c.estimated_seconds / duty).max(pacing) + 0.050
}
pub fn estimate_for_profile(plan: &Plan, profile: crate::control::Profile) -> f64 {
    plan.candidates
        .iter()
        .map(|c| file_seconds(c, profile))
        .sum()
}
pub fn execute(
    plan: &Plan,
    id: &str,
    scopes: &[PathBuf],
    out: &Path,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Batch> {
    execute_reviewed(plan, id, scopes, out, stop, progress, false)
}
pub fn execute_reviewed(
    plan: &Plan,
    id: &str,
    scopes: &[PathBuf],
    out: &Path,
    stop: &AtomicBool,
    progress: Progress<'_>,
    resume: bool,
) -> Result<Batch> {
    let start = Instant::now();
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
    let journal_path = directory.join("journal.jsonl");
    if !resume {
        fs::create_dir(&directory).context(
            "This plan already has a job here. Review it and choose Resume to continue.",
        )?;
    }
    let _pin = paths::Directory::open(&directory)?;
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(!resume);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0).custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let mut journal = options
        .open(&journal_path)
        .context("Open the original job journal; another worker may hold it")?;
    ensure!(
        !paths::special(&journal.metadata()?)
            && omnipack_platform::file_facts(&journal)?.links == 1,
        "Invalid job journal"
    );
    if resume {
        let mut first = String::new();
        BufReader::new((&mut journal).take(32768)).read_line(&mut first)?;
        let header: serde_json::Value = serde_json::from_str(&first)?;
        ensure!(
            header["event"] == "approved" && header["plan"] == id,
            "Journal belongs to a different plan"
        );
        // Discard only an unfinished final JSON line after an interrupted append.
        let mut end = journal.seek(SeekFrom::End(0))?;
        let mut buf = [0u8; 4096];
        loop {
            let n = end.min(buf.len() as u64) as usize;
            ensure!(n > 0, "Invalid job journal");
            end -= n as u64;
            journal.seek(SeekFrom::Start(end))?;
            journal.read_exact(&mut buf[..n])?;
            if let Some(i) = buf[..n].iter().rposition(|b| *b == b'\n') {
                journal.set_len(end + i as u64 + 1)?;
                break;
            }
        }
        journal.seek(SeekFrom::End(0))?;
        event(
            &mut journal,
            json!({"event":"resumed","plan":id,"unix":now}),
        )?;
    } else {
        event(
            &mut journal,
            json!({"event":"approved","plan":id,"files":plan.candidates.len(),"unix":now,"action":"create verified archive copies"}),
        )?;
        save_json(&directory.join("approved-plan.json"), plan)?;
    }
    let profile = crate::control::active_profile();
    let mut remaining = estimate_for_profile(plan, profile);
    let before_usage = omnipack_platform::worker_usage();
    let mut batch = Batch {
        estimated_process_wall_seconds: remaining + 0.065,
        worker_cpu_seconds: None,
        process_io_bytes: None,
        process_private_bytes: None,
        verified: 0,
        reused: 0,
        profile,
        estimated_with_profile_seconds: remaining,
        estimated_seconds: plan.estimated_seconds,
        engine_seconds: 0.,
        forecast_error_seconds: 0.,
        failed: 0,
        cancelled: false,
        directory: directory.clone(),
        actual_reclaimed_bytes: 0,
    };
    let mut recent = std::collections::VecDeque::<f64>::new();
    let mut current_prediction = remaining;
    let mut last_update = Instant::now();
    for (index, c) in plan.candidates.iter().enumerate() {
        let file_start = Instant::now();
        let expected = file_seconds(c, profile);
        let mut updating = |stage: &str, done: u64| {
            if last_update.elapsed() >= std::time::Duration::from_millis(250) {
                let left = (current_prediction - file_start.elapsed().as_secs_f64()).max(0.);
                let label = if left > 0. {
                    format!("{stage} · {left:.1}s remaining (estimate)")
                } else {
                    format!("{stage} · recalculating remaining time")
                };
                progress(&label, done);
                last_update = Instant::now();
            } else {
                progress(stage, done);
            }
        };
        if checkpoint(stop).is_err() {
            batch.cancelled = true;
            break;
        }
        let dest = directory.join(format!("{:06}.omni", index + 1));
        event(
            &mut journal,
            json!({"event":"started","source":c.entry.path,"archive":dest.file_name(),"index":index+1,"sha256":c.sha256,"codec":c.codec,"reversal":"Restore to a new file with omnirestore"}),
        )?;
        let result = (|| -> Result<archive::Proof> {
            let root = scope_for(&approved, &c.entry.path)?;
            let mut source = current(&c.entry, root)?;
            ensure!(
                c.entry.eligible && !c.entry.cleanup_review && !c.entry.facts.compressed,
                "Candidate is ineligible"
            );
            if resume && dest.try_exists()? {
                let (n, hash) = archive::transfer(
                    &mut source,
                    &mut std::io::sink(),
                    c.entry.facts.logical_bytes,
                    stop,
                    "Rechecking approved source",
                    &mut updating,
                )?;
                ensure!(
                    n == c.entry.facts.logical_bytes && hex::encode(hash) == c.sha256,
                    "Approved source changed"
                );
                let proof = archive::recover(&dest, None, stop, &mut updating)?;
                ensure!(
                    proof.original_sha256 == c.sha256 && proof.codec == c.codec,
                    "Existing archive differs from the approved file"
                );
                batch.reused += 1;
                return Ok(proof);
            }
            archive::pack(
                root,
                &c.entry.path,
                &dest,
                c.codec,
                Some(&c.sha256),
                stop,
                &mut updating,
            )
        })();
        let result_ok = result.is_ok();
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
        let actual = file_start.elapsed().as_secs_f64();
        remaining = (remaining - expected).max(0.);
        if expected > 0. && result_ok && !stop.load(std::sync::atomic::Ordering::Relaxed) {
            if recent.len() == 8 {
                recent.pop_front();
            }
            recent.push_back(actual / expected);
        }
        if !recent.is_empty() {
            let average = recent.iter().sum::<f64>() / recent.len() as f64;
            let low = recent.iter().copied().fold(f64::INFINITY, f64::min);
            let high = recent.iter().copied().fold(0., f64::max);
            current_prediction = remaining * average;
            let forecast = format!(
                "Batch {:.2}s elapsed · {:.2}s remaining · observed range {:.2}–{:.2}s ({} files)",
                start.elapsed().as_secs_f64(),
                remaining * average,
                remaining * low,
                remaining * high,
                recent.len()
            );
            progress(&forecast, (index + 1) as u64);
            event(
                &mut journal,
                json!({"event":"timing","index":index+1,"observed_seconds":actual,"remaining_seconds":remaining*average,"observed_range_seconds":[remaining*low,remaining*high],"sample_files":recent.len()}),
            )?;
        }
    }
    batch.cancelled |= stop.load(std::sync::atomic::Ordering::Relaxed);
    batch.engine_seconds = start.elapsed().as_secs_f64();
    if let (Some(before), Some(after)) = (before_usage, omnipack_platform::worker_usage()) {
        batch.process_io_bytes = Some(after.io_bytes.saturating_sub(before.io_bytes));
        batch.process_private_bytes = Some(after.private_bytes);
        batch.worker_cpu_seconds =
            Some(after.cpu_100ns.saturating_sub(before.cpu_100ns) as f64 / 10_000_000.);
    }
    batch.forecast_error_seconds = batch.engine_seconds - batch.estimated_with_profile_seconds;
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

#[cfg(all(windows, feature = "experimental-ntfs"))]
pub fn wof_copy(
    source: &Path,
    dest: &Path,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<serde_json::Value> {
    let src = paths::absolute(source)?;
    let (facts, expected) = omnipack_platform::review_native_sha(&src)?;
    let (parent, dest) = paths::new_output(dest)?;
    ensure!(
        src.extension() == dest.extension(),
        "Keep the original text file extension"
    );
    let mut input =
        omnipack_platform::open_read(src.parent().context("Choose a data file")?, &src)?;
    let mut staged = tempfile::NamedTempFile::new_in(&parent.path)?;
    let size = facts.logical_bytes;
    let (n, h) = archive::transfer(
        &mut input,
        &mut staged,
        size,
        stop,
        "Copying for WOF",
        progress,
    )?;
    ensure!(
        n == size && hex::encode(h) == expected,
        "Approved source changed"
    );
    staged.as_file().sync_all()?;
    let path = staged.path().to_owned();
    let (before, after) = omnipack_platform::compress_wof_copy(staged.as_file_mut(), &path)?;
    // Read through an independent handle to exercise transparent decoding.
    let mut check = File::open(&path)?;
    ensure!(
        archive::transfer(
            &mut check,
            &mut std::io::sink(),
            size,
            stop,
            "Verifying WOF contents",
            progress
        )? == (n, h),
        "WOF recovery mismatch"
    );
    drop(check);
    ensure!(after < before, "WOF did not reduce allocated bytes");
    checkpoint(stop)?;
    staged.persist_noclobber(&dest)?;
    Ok(
        json!({"output":dest,"source":src,"sha256":expected,"logical_bytes":size,"allocated_before":before,"allocated_after":after,"actual_reclaimed_bytes":0,"action":"WOF LZX copy; original retained"}),
    )
}
