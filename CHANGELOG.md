# Changelog

## 0.3.0 draft

- Enforced Windows CPU and memory limits in isolated archive workers, with native readback before processing the plan.
- Added readable Defender quarantine results, failure details and a separate check for a new scan completion timestamp.

- Added managed ClamAV setup, pinned component verification, FreshClam updates, single-file scans and scanner history.
- Added direct vault recovery against recorded hashes, multi-drive restart checkpoints, measured worker counters and memory guards.
- Added a reversible weight codec for validated models and extended temporary-file review to incomplete downloads.

- Replaced the shared 50,000-file scan cutoff with a disk-backed catalog, root-level coverage and an accessible folder allocation map.
- Added disk rates, profile-aware estimates, checkpoint controls, saved plans, verified reuse and a local recovery vault.
- Added per-file Recycle Bin approval with verified backup, tested NTFS rollback and introduced a read-mostly WOF copy.
- Added model header checks, optional exact JPEG and WAV workflows, pixel-preserving PNG recompression and media track inspection.
- Added Defender history, confirmation for quick and full scans, and ClamAV diagnostics. See the [release gates](DEVELOPMENT_STATUS.md).

## 0.2.1 engineering preview

- Added per-file replacement approval, measured size comparison, stale-source checks and verified writes. Gzip replacement requires the original folder and a new archive name.
- Replaced the desktop's raw operation report with readable results for compression, recovery, batch jobs, scanners and operation history. Exports show the saved path. Folder-based views can start their own scan.

## 0.2.0 engineering preview

- Exact archives stream beyond the previous browser and native input limits. Browser recovery preserves the original filename.
- The Windows Compression screen and portable browser lab share JPEG, MP4, MOV and WebM same-format encoding. Smaller copies can change quality and metadata. The original remains available.
- Version-tagged GitHub workflows package the Windows application, source, offline browser lab and SHA-256 manifest.

## 0.1.0 engineering preview

Initial Windows workspace, shared Rust library and CLI, reviewed archive-copy jobs, experimental NTFS adapter, standalone recovery tool, synthetic benchmark suite and local browser compression lab. See the development status report for test evidence and remaining gaps.
