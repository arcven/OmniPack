//! Export the complete disk-backed catalog, including per-root coverage.
use crate::catalog::Scan;
use anyhow::{Context, Result};
use std::{path::Path, sync::atomic::AtomicBool};
pub fn save(scan: &Scan, destination: &Path, cancel: &AtomicBool) -> Result<()> {
    scan.index
        .as_ref()
        .context("No disk catalog for this scan")?
        .export(destination, cancel)
}
