pub mod archive;
pub mod catalog;
pub mod catalog_db;
pub mod jobs;
pub mod paths;
pub mod security;

use anyhow::{ensure, Result};
use std::sync::atomic::{AtomicBool, Ordering};

pub type Progress<'a> = &'a mut dyn FnMut(&str, u64);

pub fn checkpoint(stop: &AtomicBool) -> Result<()> {
    ensure!(!stop.load(Ordering::Relaxed), "Operation cancelled");
    Ok(())
}

pub fn pretty_json(value: &impl serde::Serialize) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)?)
}
