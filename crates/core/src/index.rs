//! A private, disk-backed catalog. Only a requested result page enters memory.
use crate::{
    catalog::{Entry, Scan},
    checkpoint, paths,
};
use anyhow::{ensure, Result};
use rusqlite::{params, Connection, OpenFlags};
use serde::Serialize;
use std::{io, path::Path, sync::atomic::AtomicBool};
use tempfile::NamedTempFile;

#[derive(Debug)]
pub struct Index {
    file: NamedTempFile,
}

impl Index {
    pub fn create() -> Result<(Self, Connection)> {
        let file = NamedTempFile::new()?;
        let db = Connection::open(file.path())?;
        db.execute_batch("PRAGMA cache_size=-2048; PRAGMA temp_store=FILE; PRAGMA journal_mode=DELETE;
          PRAGMA user_version=2;
          CREATE TABLE file_entry(path TEXT PRIMARY KEY, category TEXT, logical_bytes INTEGER, allocated_bytes INTEGER, modified_100ns INTEGER, compressed INTEGER, hard_links INTEGER, volume_serial INTEGER, file_id TEXT, archive_eligible INTEGER, cleanup_review INTEGER, detail TEXT, UNIQUE(volume_serial,file_id));
          CREATE INDEX file_size ON file_entry(logical_bytes DESC,path);
          CREATE TABLE folder(path TEXT PRIMARY KEY,parent TEXT,logical INTEGER,allocated INTEGER,files INTEGER);
          CREATE INDEX branches ON folder(parent,allocated DESC,path);
          CREATE TABLE scan_root(path TEXT PRIMARY KEY, state TEXT, files INTEGER,logical INTEGER,allocated INTEGER,errors INTEGER);
          CREATE TABLE scan_session(logical_bytes INTEGER,allocated_bytes INTEGER,files INTEGER,truncated INTEGER,inaccessible INTEGER,protected INTEGER,repeated_links INTEGER);
          BEGIN;")?;
        Ok((Self { file }, db))
    }
    pub fn add(db: &Connection, e: &Entry) -> Result<bool> {
        let mut statement=db.prepare_cached("INSERT INTO file_entry VALUES(?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(volume_serial,file_id) DO NOTHING")?;
        Ok(statement.execute(params![
            e.path.to_str(),
            e.category,
            e.facts.logical_bytes,
            e.facts.allocated_bytes,
            e.facts.modified_100ns,
            e.facts.compressed,
            e.facts.links,
            e.facts.identity.volume_serial,
            format!("{:016x}", e.facts.identity.file_index),
            e.eligible,
            e.cleanup_review,
            serde_json::to_string(e)?
        ])? == 1)
    }
    pub(crate) fn open(&self) -> Result<Connection> {
        let db = Connection::open_with_flags(self.file.path(), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.execute_batch("PRAGMA temp_store=FILE;PRAGMA cache_size=-2048;")?;
        Ok(db)
    }
    pub fn each(&self, mut visit: impl FnMut(Entry) -> Result<()>) -> Result<()> {
        let db = self.open()?;
        let mut select = db.prepare("SELECT detail FROM file_entry ORDER BY rowid")?;
        let mut rows = select.query([])?;
        while let Some(r) = rows.next()? {
            visit(serde_json::from_str(&r.get::<_, String>(0)?)?)?;
        }
        Ok(())
    }
    pub fn page(
        &self,
        offset: usize,
        limit: usize,
        category: &str,
        cleanup: bool,
    ) -> Result<(usize, Vec<Entry>)> {
        let db = self.open()?;
        let condition = " WHERE (?1='' OR category=?1) AND (?2=0 OR cleanup_review=1)";
        let total = db.query_row(
            &format!("SELECT count(*) FROM file_entry{condition}"),
            params![category, cleanup],
            |r| r.get(0),
        )?;
        let mut stmt=db.prepare(&format!("SELECT detail FROM file_entry{condition} ORDER BY logical_bytes DESC,path LIMIT ?3 OFFSET ?4"))?;
        let mut rows = stmt.query(params![category, cleanup, limit, offset])?;
        let mut entries = Vec::new();
        while let Some(row) = rows.next()? {
            entries.push(serde_json::from_str(&row.get::<_, String>(0)?)?);
        }
        Ok((total, entries))
    }
    pub fn folders(&self, parent: Option<&str>, offset: usize) -> Result<Branches> {
        let db = self.open()?;
        let (logical, allocated, files) = if let Some(path) = parent {
            db.query_row(
                "SELECT logical,allocated,files FROM folder WHERE path=?",
                [path],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?
        } else {
            db.query_row(
                "SELECT logical_bytes,allocated_bytes,files FROM scan_session",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?
        };
        let (count, nested_logical,nested_allocated,nested_files):(usize,u64,u64,u64)=db.query_row(
           "SELECT count(*),coalesce(sum(logical),0),coalesce(sum(allocated),0),coalesce(sum(files),0) FROM folder WHERE parent IS ?",[parent],
           |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        let mut stmt=db.prepare("SELECT path,logical,allocated,files FROM folder WHERE parent IS ? ORDER BY allocated DESC,path LIMIT 64 OFFSET ?")?;
        let children = stmt
            .query_map(params![parent, offset], |r| {
                Ok(Folder {
                    path: r.get(0)?,
                    logical: r.get(1)?,
                    allocated: r.get(2)?,
                    files: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Branches {
            logical,
            allocated,
            files,
            direct_logical: logical - nested_logical,
            direct_allocated: allocated - nested_allocated,
            direct_files: files - nested_files,
            children,
            count,
        })
    }
    pub fn export(&self, destination: &Path, stop: &AtomicBool) -> Result<()> {
        ensure!(
            destination
                .extension()
                .is_some_and(|v| v.eq_ignore_ascii_case("omnicatalog")),
            "Choose an .omnicatalog file"
        );
        let (dir, path) = paths::new_output(destination)?;
        let mut staging = NamedTempFile::new_in(dir.path)?;
        let mut src = self.file.reopen()?;
        let mut buf = [0u8; 65536];
        loop {
            use io::{Read, Write};
            checkpoint(stop)?;
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            staging.write_all(&buf[..n])?;
        }
        staging.as_file().sync_all()?;
        checkpoint(stop)?;
        staging.persist_noclobber(path)?;
        Ok(())
    }
    pub fn finish(db: Connection, s: &Scan) -> Result<()> {
        for r in &s.coverage {
            db.execute(
                "INSERT INTO scan_root VALUES(?,?,?,?,?,?)",
                params![
                    r.path.to_string_lossy(),
                    r.state,
                    r.files,
                    r.logical,
                    r.allocated,
                    r.errors
                ],
            )?;
        }
        db.execute(
            "INSERT INTO scan_session VALUES(?,?,?,?,?,?,?)",
            params![
                s.logical_bytes,
                s.allocated_bytes,
                s.files,
                s.truncated,
                s.inaccessible,
                s.skipped_protected,
                s.skipped_links
            ],
        )?;
        db.execute_batch("COMMIT")?;
        Ok(())
    }
}
#[derive(Serialize)]
pub struct Folder {
    pub path: String,
    pub logical: u64,
    pub allocated: u64,
    pub files: u64,
}
#[derive(Serialize)]
pub struct Branches {
    pub logical: u64,
    pub allocated: u64,
    pub files: u64,
    pub direct_logical: u64,
    pub direct_allocated: u64,
    pub direct_files: u64,
    pub children: Vec<Folder>,
    pub count: usize,
}
