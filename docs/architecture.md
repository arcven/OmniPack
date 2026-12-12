# Architecture and recovery

## Boundaries

The Tauri window loads packaged React assets. A typed Rust command enumerates accepted actions. Native file choosers provide source and destination paths. The native process owns a temporary disk catalog, pause and cancellation flags and the reviewed plan. The view requests pages of 100 file rows, reads system counters every two seconds, and subscribes to progress events. The public website is a separate static application without native IPC.

The Windows platform crate reads file identity, allocation, compression attributes, drive information and processor, memory and physical disk counters. The core owns content eligibility, bounded traversal, sample selection, archive verification, plan execution and journaling. The CLI and independent recovery executable link against this same core.

## Sampling and approval

The planner takes up to three 32 KiB windows from the start, midpoint and end of a supported file. It measures encoding and decoding for LZ4 and Zstandard and verifies each reconstructed sample. Candidates require at least 5% estimated reduction and a positive score after charging one MiB per estimated codec second. The highest score wins. A full-file hash read supplies the content fingerprint and an observed read/hash duration. The ETA sums extrapolated sample processing and three measured read/hash passes. It does not model every disk seek, filesystem filter or queue delay. XZ and store are explicit archive choices.

Approval binds a canonical serialization of the plan to a SHA-256 fingerprint. The CLI separately accepts the owner's roots. The executor rejects different scopes, changed file identities, old plans, altered content and unapproved reuse of job directories. Each batch writes a prepared journal entry, verifies a new archive, and records a success or failure. Reading a report or journal never executes its contents. The native NTFS adapter has separate in-place change rules and a separate release gate.

## Archive format 1

All counts are unsigned little-endian integers. A file contains a 96-byte header and exactly one payload. The format has no stored output path, filename, executable instruction or metadata extraction directive. The user supplies a new path. Keep the batch journal or individual archive filename for the original naming context.

| Offset | Length | Meaning |
| ---: | ---: | --- |
| 0 | 8 | ASCII OMNIPK01 |
| 8 | 1 | Codec 0 store, 1 LZ4 frame, 2 Zstandard, 3 XZ, 4 weight byte lanes with Zstandard |
| 9 | 7 | Reserved zero bytes |
| 16 | 8 | Original logical size as a 64-bit byte count |
| 24 | 8 | Stored payload size, excluding header |
| 32 | 32 | SHA-256 of original bytes |
| 64 | 32 | SHA-256 of compressed payload |
| 96 | variable | Codec stream |

The decoder rejects unsupported formats, lengths inconsistent with the physical file, output beyond the declared size, and integrity mismatches. Zstandard windows are capped at 8 MiB and XZ decoder memory at 64 MiB. The writer checks the destination's free space before creating a temporary file and uses a no-replacement commit. Verification uses bounded streaming reads. Hashes detect changes relative to a manifest. They do not establish the identity of an archive's publisher.

### Model archives

The explicit weights codec validates a supported Safetensors or GGUF header first. For each consecutive block of at most 65,536 bytes, it writes offsets 0, 4, 8 and so on, then offsets 1, 5, 9 and so on, then the corresponding lanes starting at 2 and 3. Zstandard compresses the concatenated stream. The decoder uses the recorded length to invert the transform including a short final block. Integrity checks cover the original file order. Older releases reject codec 4. Use the matching recovery utility.

## Local catalog

Scans insert unique volume and file identities into SQLite. The temporary database uses a 2 MiB target page cache and file-backed temporary tables. It stores scope status in `scan_root`, summary counts in `scan_session`, directory aggregates in `folder` and rows in `file_entry`. Directory totals include direct files and subfolders. The map accounts for children on other pages in a separate tile. A version 2 snapshot exports the catalog to a new path. Filesystem filters, process memory and available disk space still affect coverage. A crash may leave temporary files behind.

The Full PC Scan records one private SQLite checkpoint in the desktop application data directory. A transaction advances the saved catalog after each finished drive. Resumption requires the same ordered, normalized set of drives within 24 hours. The interrupted drive restarts from its beginning. Earlier rows are marked saved. Completed scans clear the active rows, retaining aggregate timing and count by scope fingerprint. A new scan replaces the previous checkpoint. For a fresh inventory after changes, start a new scan. First runs with unknown directory sizes report progress without a guessed deadline.

## Interrupted jobs and files

Each job has a plan fingerprint, an `approved-plan.json` file, a flushed `journal.jsonl` and numbered archives. An unfinished journal entry has unknown outcome. Resume requires the original plan, fresh consent, the same destination parent and matching source facts within 24 hours. The executor discards a torn final journal line, rechecks the source digest and decodes each existing archive before reuse. Conflicts fail without overwriting. Never use the journal alone as proof that a file can be discarded.

The desktop records native operations in `operations.sqlite3` under application data. Reopen the vault to see results and locations. A started row without a final event needs manual review. Browser jobs and CLI operations have no shared desktop ledger. The vault resolves a recorded output or saved plan by operation ID. It checks restored bytes against the expected digest before committing a new file. Recovery to a new filename is possible with `omnirestore` without the GUI, the ledger or the original scan.

Each approved desktop or CLI batch starts one child process with private pipes. The parent applies the Windows job limits, queries the kernel to confirm membership and configured values, then sends the plan and approval. If assignment or verification fails, the worker receives no plan. The child independently checks the fingerprint, expiry, roots and file identities. Closing the last job handle terminates the child, including on abrupt parent exit. Restart through the saved plan and journal. Verify unexpected partial files before any manual cleanup.

Quiet and Balanced use Windows hard CPU caps of 35% and 75% and per-process commit ceilings of 384 and 768 MiB. Maximum retains one worker without a CPU or memory cap. All three keep work outside the WebView. The archive engine admits logical blocks at 8 MiB/s for Quiet and 64 MiB/s for Balanced. It also samples CPU and process I/O counters and honors pause and cancellation at checkpoints. Filesystem metadata, caching, unrelated processes and devices can have different rates. Windows does not support the [job I/O rate API on Windows 10 1607 and later](https://learn.microsoft.com/en-us/windows/win32/api/jobapi2/nf-jobapi2-setioratecontrolinformationjobobject).

The initial prediction includes sample cost, profile pacing and an empirical allowance of 50 ms per file. The process overhead estimate was calibrated before isolating the worker. It can understate total startup time. A moving window of at most eight completed files adjusts the remaining time and shows a range. This range describes recent observations. It cannot predict a slow disk or estimate how many files an unseen directory contains.

## Adapter contract

An adapter must declare its source types, readable metadata, limits, decoder requirements and effect on file identity and allocation. Probe dependencies through trusted locations. A representation-changing media adapter needs a separate recovery contract. Add disposable fixture tests for success, corruption, cancellation and stale sources before connecting an adapter to plan execution. The preview does not discover or execute third-party plugins.
