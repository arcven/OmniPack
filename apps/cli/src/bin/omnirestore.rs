use anyhow::{ensure, Result};
use std::path::PathBuf;
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    ensure!(
        args.len() == 1 || args.len() == 2,
        "Usage: omnirestore ARCHIVE [NEW_FILE]. Omit NEW_FILE to verify."
    );
    let proof = omnipack_core::archive::recover(
        &args[0],
        args.get(1).map(|p| p.as_path()),
        &false.into(),
        &mut |_, _| {},
    )?;
    println!("{}", omnipack_core::pretty_json(&proof)?);
    Ok(())
}
