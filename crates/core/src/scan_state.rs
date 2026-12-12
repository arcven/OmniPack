//! One resumable desktop scan. Only fully traversed roots are committed.
use crate::catalog::Scan;
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::{path::Path, time::Instant};

pub(crate) struct State {
    key: String,
    previous: Option<(u64, f64)>,
    started: Instant,
    reused: u64,
}
impl State {
    pub(crate) fn open(db: &Connection, path: &Path, resume: bool, s: &mut Scan) -> Result<Self> {
        if path.try_exists()? {
            let md = std::fs::symlink_metadata(path)?;
            ensure!(
                md.is_file() && !crate::paths::special(&md),
                "Unsupported checkpoint file"
            );
        }
        db.execute(
            "ATTACH DATABASE ? AS saved",
            [path.to_str().context("Bad checkpoint path")?],
        )?;
        db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA saved.cache_size=-2048;
            CREATE TABLE IF NOT EXISTS saved.run(id INTEGER PRIMARY KEY, token TEXT, created INTEGER, snapshot TEXT);
            CREATE TABLE IF NOT EXISTS saved.previous(token TEXT PRIMARY KEY, files INTEGER, seconds REAL);
            CREATE TABLE IF NOT EXISTS saved.items AS SELECT * FROM main.file_entry WHERE 0;
            CREATE TABLE IF NOT EXISTS saved.dirs AS SELECT * FROM main.folder WHERE 0;")?;
        let key = crate::jobs::fingerprint(&s.roots)?;
        let previous = db
            .query_row(
                "SELECT files,seconds FROM saved.previous WHERE token=?",
                [&key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if resume {
            let snapshot:String=db.query_row("SELECT snapshot FROM saved.run WHERE id=1 AND token=? AND unixepoch()-created BETWEEN 0 AND 86400",[&key],|r|r.get(0)).context("No recent interrupted scan for these exact drives. Start a new scan.")?;
            let prior: Scan = serde_json::from_str(&snapshot)?;
            ensure!(
                prior.roots == s.roots
                    && prior.coverage.len() <= s.roots.len()
                    && prior
                        .coverage
                        .iter()
                        .zip(&s.roots)
                        .all(|(c, p)| c.path == *p && !c.state.contains("ancel")),
                "Unexpected checkpoint scope"
            );
            db.execute_batch("INSERT INTO main.file_entry SELECT * FROM saved.items;INSERT INTO main.folder SELECT * FROM saved.dirs;")?;
            let totals:(usize,u64,u64)=db.query_row("SELECT count(*),coalesce(sum(logical_bytes),0),coalesce(sum(allocated_bytes),0) FROM main.file_entry",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
            ensure!(
                totals == (prior.files, prior.logical_bytes, prior.allocated_bytes),
                "Checkpoint totals mismatch"
            );
            *s = prior;
            for c in &mut s.coverage {
                if !c.state.starts_with("Saved") {
                    c.state = format!("Saved · {}", c.state);
                }
            }
        } else {
            db.execute_batch(
                "DELETE FROM saved.run;DELETE FROM saved.items;DELETE FROM saved.dirs;",
            )?;
            db.execute(
                "INSERT INTO saved.run VALUES(1,?,unixepoch(),?)",
                params![key, serde_json::to_string(s)?],
            )?;
        }
        db.execute_batch("COMMIT;BEGIN;")?;
        Ok(Self {
            key,
            previous,
            started: Instant::now(),
            reused: s.files as u64,
        })
    }

    pub(crate) fn checkpoint(&self, db: &Connection, s: &Scan) -> Result<()> {
        ensure!(
            db.execute(
                "UPDATE saved.run SET snapshot=? WHERE id=1 AND token=?",
                params![serde_json::to_string(s)?, self.key]
            )? == 1,
            "Active checkpoint changed"
        );
        db.execute_batch("INSERT INTO saved.items SELECT * FROM main.file_entry WHERE rowid>(SELECT coalesce(max(rowid),0) FROM saved.items) ORDER BY rowid;
            INSERT INTO saved.dirs SELECT * FROM main.folder WHERE rowid>(SELECT coalesce(max(rowid),0) FROM saved.dirs) ORDER BY rowid;
            COMMIT;BEGIN;")?;
        Ok(())
    }

    pub(crate) fn estimate(&self, n: u64) -> Option<String> {
        let (old, seconds) = self.previous?;
        if n >= old || n <= self.reused || old == 0 {
            return None;
        }
        let remaining = (old - n) as f64;
        let a = self.started.elapsed().as_secs_f64() * remaining / (n - self.reused) as f64;
        let b = seconds * remaining / old as f64;
        Some(format!(
            "Files indexed · about {:.1}–{:.1} s left at recent and previous rates",
            a.min(b),
            a.max(b)
        ))
    }
    pub(crate) fn finish(&self, db: &Connection, s: &Scan) -> Result<()> {
        if s.coverage.iter().any(|c| c.state.contains("ancel")) {
            return Ok(());
        }
        let seconds = s.coverage.iter().map(|c| c.seconds).sum::<f64>();
        db.execute(
            "INSERT OR REPLACE INTO saved.previous VALUES(?,?,?)",
            params![self.key, s.files, seconds],
        )?;
        db.execute_batch(
            "DELETE FROM saved.run; DELETE FROM saved.items; DELETE FROM saved.dirs;",
        )?;
        Ok(())
    }
}
