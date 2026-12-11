# Architecture and recovery

## Boundaries

The Tauri window loads packaged React assets. A typed Rust command enumerates accepted actions. Native file choosers provide source and destination paths. The scan catalog, cancellation flag and reviewed plan live in the native process. The view requests pages of 100 file rows, reads system counters every two seconds, and subscribes to progress events. The public website is a separate static application without native IPC.

The Windows platform crate reads file identity, allocation, compression attributes, drive information and CPU/memory counters. The core owns content eligibility, bounded traversal, sample selection, archive verification, plan execution and journaling. The CLI and independent recovery executable link against this same core.

## Sampling and approval

The planner takes up to three 32 KiB windows from the start, midpoint and end of a supported file. It measures encoding and decoding for LZ4 and Zstandard and verifies each reconstructed sample. Candidates require at least 5% estimated reduction and a positive score after charging one MiB per estimated codec second. The highest score wins. A full-file hash read supplies the content fingerprint and an observed read/hash duration. The ETA sums extrapolated sample processing and three measured read/hash passes. It does not model every disk seek, filesystem filter or queue delay. XZ and store are explicit archive choices.

Approval binds a canonical serialization of the plan to a SHA-256 fingerprint. The CLI separately accepts the owner's roots. The executor rejects different scopes, changed file identities, old plans, altered content and reused job directories. Each batch writes a prepared journal entry, verifies a new archive, and records a success or failure. Reading a report or journal never executes its contents. The native NTFS adapter has separate in-place change rules and a separate release gate.

## Archive format 1

All counts are unsigned little-endian integers. A file contains a 96-byte header and exactly one payload. The format has no stored output path, filename, executable instruction or metadata extraction directive. The user supplies a new path. Keep the batch journal or individual archive filename for the original naming context.

| Offset | Length | Meaning |
| ---: | ---: | --- |
| 0 | 8 | ASCII OMNIPK01 |
| 8 | 1 | Codec 0 store, 1 LZ4 frame, 2 Zstandard, 3 XZ |
| 9 | 7 | Reserved zero bytes |
| 16 | 8 | Original logical size as a 64-bit byte count |
| 24 | 8 | Stored payload size, excluding header |
| 32 | 32 | SHA-256 of original bytes |
| 64 | 32 | SHA-256 of compressed payload |
| 96 | variable | Codec stream |

The decoder rejects unsupported formats, lengths inconsistent with the physical file, output beyond the declared size, and integrity mismatches. Zstandard windows are capped at 8 MiB and XZ decoder memory at 64 MiB. The writer checks the destination's free space before creating a temporary file and uses a no-replacement commit. Verification uses bounded streaming reads. Hashes detect changes relative to a manifest. They do not establish the identity of an archive's publisher.

## Local catalog

An explicit SQLite export creates a new database with schema version 1. It records approved roots, summary counts, logical and allocated byte totals, file identities, classifications and recommendations. The export commits one transaction, runs SQLite's integrity check, flushes the staging file and publishes the new filename. An exported catalog contains private paths. In-memory scanning requires no database file.

## Interrupted jobs and files

A batch journal line marked started without a corresponding verified line means completion is unknown. Compare the journal's candidate path and archived file, run the standalone verification, and independently check the original before taking further action. A forced termination can leave a temporary file in the selected destination. Retrying a job requires a fresh destination. The originals stay available throughout archive creation. Copying or moving unrecognized temporary files is outside automated recovery.

## Adapter contract

An adapter must declare its source types, readable metadata, limits, decoder requirements and effect on file identity and allocation. Probe dependencies through trusted locations. A representation-changing media adapter needs a separate recovery contract. Add disposable fixture tests for success, corruption, cancellation and stale sources before connecting an adapter to plan execution. The preview does not discover or execute third-party plugins.
