use crate::{archive, jobs, paths, Progress};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{fs, io::Write, path::Path, sync::atomic::AtomicBool};
fn review_open(
    path: &Path,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<(fs::File, Value)> {
    let path = paths::absolute(path)?;
    let mut file = omnipack_platform::cleanup_handle(&path)?;
    let facts = omnipack_platform::file_facts(&file)?;
    let (bytes, h) = archive::transfer(
        &mut file,
        &mut std::io::sink(),
        facts.logical_bytes,
        stop,
        "Checking temporary file",
        progress,
    )?;
    ensure!(bytes == facts.logical_bytes, "File changed");
    let review = json!({"action":"recycle one eligible temporary file","category":omnipack_platform::temporary_kind(&path),"path":path,"identity":facts,"sha256":hex::encode(h),"actual_reclaimed_bytes":0});
    let id = jobs::fingerprint(&review)?;
    Ok((file, json!({"review":review,"fingerprint":id})))
}
pub fn review(path: &Path, stop: &AtomicBool, progress: Progress<'_>) -> Result<Value> {
    Ok(review_open(path, stop, progress)?.1)
}
pub fn recycle(
    path: &Path,
    id: &str,
    backup: &Path,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Value> {
    let path = paths::absolute(path)?;
    let _pin = paths::Directory::open(path.parent().context("Choose a file")?)?;
    let (file, review) = review_open(&path, stop, progress)?;
    ensure!(
        review["fingerprint"].as_str() == Some(id),
        "File or cleanup approval changed"
    );
    let (_out, backup) = paths::new_output(backup)?;
    ensure!(
        backup
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("omni")),
        "Choose a new .omni recovery archive"
    );
    let journal = backup.with_extension("cleanup.jsonl");
    let mut ledger = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&journal)?;
    let record = |f: &mut fs::File, v: Value| -> Result<()> {
        serde_json::to_writer(&mut *f, &v)?;
        f.write_all(b"\n")?;
        f.sync_all()?;
        Ok(())
    };
    record(
        &mut ledger,
        json!({"event":"approved","source":path,"backup":backup,"decision":review}),
    )?;
    let outcome = (|| -> Result<Value> {
        let hash = review["review"]["sha256"]
            .as_str()
            .context("Missing hash")?;
        let proof = archive::pack(
            path.parent().unwrap(),
            &path,
            &backup,
            archive::Codec::Zstd,
            Some(hash),
            stop,
            progress,
        )?;
        record(
            &mut ledger,
            json!({"event":"backup_verified","proof":proof,"destination":backup}),
        )?;
        crate::checkpoint(stop)?;
        ensure!(
            review_open(&path, stop, progress)?.1 == review,
            "Source changed before recycling"
        );
        crate::checkpoint(stop)?;
        omnipack_platform::recycle_guarded(&file, &path)?;
        Ok(
            json!({"event":"recycled","source":path,"output":backup,"journal":journal,"sha256":hash,"actual_reclaimed_bytes":0,"reversal":"Restore from the Windows Recycle Bin or recover the primary file contents from the verified archive"}),
        )
    })();
    match &outcome {
        Ok(v) => record(&mut ledger, v.clone())?,
        Err(e) => record(
            &mut ledger,
            json!({"event":"incomplete","error":e.to_string(),"backup":backup}),
        )?,
    }
    outcome
}
