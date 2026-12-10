//! Export an explicitly selected scan to a new SQLite catalog.
use crate::{catalog::Scan, checkpoint, paths};
use anyhow::{ensure, Result};
use rusqlite::{params, Connection};
use std::{path::Path, sync::atomic::AtomicBool};

pub fn save(scan: &Scan, destination: &Path, cancel: &AtomicBool) -> Result<()> {
    ensure!(
        destination
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("omnicatalog")),
        "Choose an .omnicatalog file"
    );
    let (dir, destination) = paths::new_output(destination)?;
    let staging = tempfile::NamedTempFile::new_in(&dir.path)?;
    let mut db = Connection::open(staging.path())?;
    db.execute_batch("PRAGMA journal_mode=MEMORY;
        PRAGMA synchronous=FULL;
        PRAGMA user_version=1;
        CREATE TABLE scan_session(logical_bytes INTEGER, allocated_bytes INTEGER, files INTEGER, truncated INTEGER, inaccessible INTEGER, protected INTEGER, repeated_links INTEGER);
        CREATE TABLE scan_root(path TEXT PRIMARY KEY);
        CREATE TABLE file_entry(path TEXT PRIMARY KEY, category TEXT, logical_bytes INTEGER, allocated_bytes INTEGER, modified_100ns INTEGER, compressed INTEGER, hard_links INTEGER, volume_serial INTEGER, file_id TEXT, archive_eligible INTEGER, cleanup_review INTEGER);
        CREATE INDEX file_category ON file_entry(category);
        CREATE INDEX file_size ON file_entry(logical_bytes DESC);")?;
    let tx = db.transaction()?;
    tx.execute(
        "INSERT INTO scan_session VALUES(?,?,?,?,?,?,?)",
        params![
            scan.logical_bytes,
            scan.allocated_bytes,
            scan.entries.len(),
            scan.truncated,
            scan.inaccessible,
            scan.skipped_protected,
            scan.skipped_links
        ],
    )?;
    for root in &scan.roots {
        tx.execute(
            "INSERT INTO scan_root VALUES(?)",
            [root.to_string_lossy().as_ref()],
        )?;
    }
    {
        let mut insert = tx.prepare("INSERT INTO file_entry VALUES(?,?,?,?,?,?,?,?,?,?,?)")?;
        for e in &scan.entries {
            checkpoint(cancel)?;
            insert.execute(params![
                e.path.to_string_lossy(),
                e.category,
                e.facts.logical_bytes,
                e.facts.allocated_bytes,
                e.facts.modified_100ns,
                e.facts.compressed,
                e.facts.links,
                e.facts.identity.volume_serial,
                format!("{:016x}", e.facts.identity.file_index),
                e.eligible,
                e.cleanup_review
            ])?;
        }
    }
    tx.commit()?;
    let ok: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    ensure!(ok == "ok", "SQLite integrity check failed");
    db.close().map_err(|(_, e)| e)?;
    staging.as_file().sync_all()?;
    checkpoint(cancel)?;
    staging.persist_noclobber(destination)?;
    Ok(())
}
