pub mod antivirus;
pub mod archive;
pub mod catalog;
pub mod catalog_db;
#[cfg(windows)]
pub mod cleanup;
pub mod control;
pub mod history;
pub mod index;
pub mod jobs;
pub mod media;
pub mod models;
pub mod paths;
pub mod security;

use anyhow::{ensure, Result};
use std::sync::atomic::{AtomicBool, Ordering};

pub type Progress<'a> = &'a mut dyn FnMut(&str, u64);

pub fn checkpoint(stop: &AtomicBool) -> Result<()> {
    control::wait(stop);
    control::memory_check()?;
    ensure!(!stop.load(Ordering::Relaxed), "Operation cancelled");
    Ok(())
}

pub fn pretty_json(value: &impl serde::Serialize) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)?)
}

mod scan_state;

pub mod worker;
