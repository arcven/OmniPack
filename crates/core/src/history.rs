use anyhow::{ensure, Result};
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
