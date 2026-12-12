use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;

fn connect(path: &Path) -> Result<Connection> {
    let c = Connection::open(path)?;
    c.busy_timeout(std::time::Duration::from_secs(3))?;
    c.execute_batch("PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS operation(id INTEGER PRIMARY KEY, started INTEGER NOT NULL DEFAULT(unixepoch()),kind TEXT NOT NULL,state TEXT NOT NULL,details TEXT NOT NULL);")?;
    Ok(c)
}
pub fn begin(path: &Path, kind: &str, details: &Value) -> Result<i64> {
    let c = connect(path)?;
    c.execute(
        "INSERT INTO operation(kind,state,details) VALUES(?,'started',?)",
        params![kind, details.to_string()],
    )?;
    Ok(c.last_insert_rowid())
}
pub fn finish(path: &Path, id: i64, state: &str, details: &Value) -> Result<()> {
    ensure!(
        connect(path)?.execute(
            "UPDATE operation SET state=?,details=? WHERE id=? AND state='started'",
            params![state, details.to_string(), id]
        )? == 1,
        "Job ledger changed"
    );
    Ok(())
}
pub fn page(path: &Path, offset: usize) -> Result<Value> {
    let db = connect(path)?;
    let count: usize = db.query_row("SELECT count(*) FROM operation", [], |r| r.get(0))?;
    let mut stmt = db.prepare(
        "SELECT id,started,kind,state,details FROM operation ORDER BY id DESC LIMIT 50 OFFSET ?",
    )?;
    let mut rows = stmt.query([offset])?;
    let mut items = Vec::new();
    while let Some(r) = rows.next()? {
        items.push(json!({"id":r.get::<_,i64>(0)?,"started":r.get::<_,i64>(1)?,"kind":r.get::<_,String>(2)?,"state":r.get::<_,String>(3)?,"details":serde_json::from_str::<Value>(&r.get::<_,String>(4)?)?}));
    }
    Ok(json!({"total":count,"offset":offset,"entries":items}))
}

/// Resolve a file by ledger ID and plan position. No archive path comes from the webview.
pub fn archives(path: &Path, id: i64, offset: usize) -> Result<Value> {
    let (kind, details): (String, String) =
        connect(path)?.query_row("SELECT kind,details FROM operation WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let details: Value = serde_json::from_str(&details)?;
    let mut entries = Vec::new();
    let total = if kind == "archive batch" {
        let dir = Path::new(
            details["directory"]
                .as_str()
                .context("No batch folder recorded")?,
        );
        let plan = crate::jobs::load_plan(&dir.join("approved-plan.json"))?;
        let digest = crate::jobs::plan_id(&plan)?;
        ensure!(
            dir.file_name().and_then(|n| n.to_str())
                == Some(format!("omnipack-{}", &digest[..16]).as_str())
                && details["fingerprint"].as_str().is_none_or(|v| v == digest),
            "Saved plan does not match the approved batch"
        );
        for (index, c) in plan.candidates.iter().enumerate().skip(offset).take(50) {
            let output = dir.join(format!("{:06}.omni", index + 1));
            entries.push(json!({"index":index,"source":c.entry.path,"output":output,"sha256":c.sha256,"present":output.is_file()}));
        }
        plan.candidates.len()
    } else {
        ensure!(
            matches!(kind.as_str(), "recycle" | "archive copy"),
            "This action uses a different recovery method"
        );
        let file = Path::new(details["output"].as_str().context("No completed output")?);
        ensure!(
            offset == 0 && details["sha256"].as_str().is_some(),
            "Missing recovery proof"
        );
        entries.push(json!({"index":0,"source":details["source"],"output":file,"sha256":details["sha256"],"present":file.is_file()}));
        1
    };
    Ok(json!({"entries":entries,"total":total,"offset":offset,"id":id}))
}
