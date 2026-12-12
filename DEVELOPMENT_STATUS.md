# OmniPack 0.3.0 draft acceptance

Windows 11 x64, 12 December 2026. This is an unsigned engineering preview. **Pass** applies to the tested scope in each row. **Partial** means a material limitation or untested path remains. **Unavailable** means the required dependency was absent. See the [repeatable checks](docs/acceptance.md) and [recorded measurements](benchmarks/results/windows-reference/acceptance-030.json). Public links still serve 0.2.1.

**37 passed, 2 partial, 0 unavailable.**

| ID | Capability | Status | Observed evidence and limits |
|---|---|---|---|
| 01 | Full computer scan | Pass | The old 50,000-file cutoff is gone. Two authorized Windows roots contributed 50,050 and 51 distinct files. The last page contained 101. One ACL denial marked the second root partial. Cancelling at 25 marked the next root unstarted. The desktop confirmed the exact picked path first. Whole personal volumes were excluded from this fixture test. |
| 02 | Automatic drive detection | Pass | Windows volume enumeration and the desktop drive list worked. The baseline identified four fixed NTFS volumes. Only recognized internal devices are preselected. |
| 03 | Interactive treemap | Pass | Enter opened a folder tile and the breadcrumb returned to all roots. Child allocations reconciled with the catalog. Direct files and unlisted pages have separate areas. |
| 04 | Actual allocation | Pass | The two-root fixture had 8,000 logical and 8,192 allocated bytes. A repeated hard link counted once. NTFS transition measurements appear below. |
| 05 | Compression opportunities | Pass | Sampled sizes and codec cost selected two files in the desktop batch. Verified archive copies reclaimed zero bytes. |
| 06 | CPU, RAM and disk | Pass | Real counter samples returned CPU utilization, positive available memory and physical read and write rates. One observation was 14,757,663 B/s read and 0 B/s written. Missing rates remain unknown. |
| 07 | Estimated completion time | Pass | Engine and process wall forecasts use observed startup and per-file overhead, profile pacing and the last eight files. Two follow-up runs are below. Repeated drive selections use past counts and recent rates. A first scan has no count-based prediction. |
| 08 | Automatic codec selection | Pass | LZ4 and Zstandard samples underwent decode checks. Both were selected in baseline fixtures. Choices depend on timing and input. |
| 09 | Transparent NTFS | Pass | Experimental single-file test measured 2,097,152 to 131,072 to 2,097,152 allocated bytes with matching SHA-256. Stale and linked inputs failed. A forced verification error after the actual driver change restored identity, hash and original attribute. |
| 10 | WOF compression | Pass | LZX file provider and readback succeeded on a new eligible text copy. Staged allocation fell from 3,211,264 to 12,288 bytes for 2,040,000 logical bytes. The source remained, so zero bytes were reclaimed. No OS compression changes. |
| 11 | Compression codecs | Pass | Store, LZ4, Zstandard and XZ/LZMA2 recovered identical bytes. XZ and store are explicit choices. |
| 12 | Exact photo adapter | Pass | Optional libjxl tools converted a 5,496-byte JPEG to 811 bytes. A separate decoder reconstructed identical JPEG bytes and Pillow read matching EXIF. FFmpeg confirmed PNG pixel equality. Same-extension JPEG re-encoding is lossy. |
| 13 | Video and audio | Pass | Container and track checks ran on MP4, MOV and WebM fixtures. Optional FLAC compressed 81,964 WAV bytes to 19,382. Full WAV reconstruction and independently decoded PCM matched. Video re-encoding can lose quality and metadata. |
| 14 | AI models | Pass | Safetensors and little-endian GGUF v3 passed byte-identical standalone recovery using the new weight codec. Truncated files failed. A 32,771-element F32 test reduced 131,164 bytes to 2,863 and the recovered numeric data matched. Limits include selected tensor types, 8 MiB headers and 65,536 entries. No pickle execution. |
| 15 | Independent recovery | Pass | The standalone recovery executable restored original bytes to fresh paths. It shares the format library with the CLI. External comparisons checked the result. |
| 16 | SHA-256 integrity | Pass | Corrupt archives, wrong fingerprints and changed sources were rejected. Existing outputs were kept. Verification covers primary file content. |
| 17 | Microsoft Defender | Pass | Health lookup and a disposable benign folder scan worked. Vendor exit code 0 was preserved. Users should check Windows Security for actual protection history. |
| 18 | ClamAV | Pass | ClamAV 1.5.5, daily database 28208, reported 3,628,211 signatures. A benign file and folder returned 0 with the official databases. The engine separately returned 1 for an isolated hash of harmless text. This was a test signature. The managed definition update succeeded. |
| 19 | Full antivirus scan | Partial | The tests covered both command types, consent refusal, matching completion timestamps and ambiguous vendor responses. The UI clears consent when leaving Security. Live Defender quick and full system scans remain untested under the local-fixtures-only scope. |
| 20 | Quarantine review | Pass | Read-only review covers the latest 100 Defender events. Earlier live queries returned vendor history. Native and React fixtures now distinguish successful quarantine, action errors, unknown status and empty history. The Windows Security URI handler is registered. Past actions are separate from live inventory. Quarantining and restoring real items remain vendor-managed and untested. |
| 21 | Exact duplicates | Pass | Two identical fixture notes yielded one SHA-256 group. Hard links were counted once and duplicate candidates reserved for review. |
| 22 | Temporary files | Pass | Reviewed aged .tmp and .temp fixtures. Fresh files and unrelated suffixes were excluded. Unfinished .part and .crdownload files require the local Downloads tree. Review remains per file with a 30-day minimum and a verified backup. |
| 23 | Permission-based cleanup | Pass | A wrong approval preserved the file. One eligible disposable item went to the Recycle Bin after verified backup. Both shell restoration and independent archive recovery matched. Zero bytes were claimed. |
| 24 | Protected files | Pass | Credential and system exclusions, ambiguous paths, junctions, Unicode filenames and locks were exercised. Offline or recall-marked files are excluded. No live cloud sync provider was tested. |
| 25 | Approved batch | Pass | The desktop blocked execution before approval. Two approved copies verified with no failures. Reloading the plan required fresh approval and reused both files. Archive, cleanup and in-place actions require separate decisions. |
| 26 | Progress | Pass | Scan counts, stage updates, elapsed time and measured batch progress were observed. Unknown work has no synthetic percentage. |
| 27 | Pause, resume and cancel | Pass | Checkpoint cancellation during encoding, verification and a pause passed. A forced CLI termination during file two left one verified copy. A new process reused it and verified all three while preserving originals. Multi-root restart retained the completed root, rejected a different selection and refreshed the interrupted root. Real power loss was not simulated. |
| 28 | Resource profiles | Pass | The desktop and CLI use one isolated Windows worker. Job membership, process count, CPU caps and memory ceilings are checked before releasing a plan. The kernel denied a 96 MiB commit inside a 64 MiB test job. [Three profile runs](benchmarks/results/windows-reference/worker-030.json) tested measured logical throughput, CPU and memory. Physical disk bandwidth is outside the application cap. |
| 29 | Recovery vault | Pass | The vault resolves original names and numbered batch archives from the approved plan. It offers a fresh destination per file, checking the stored SHA-256 before commit. A valid but substituted archive failed with no output. NTFS reversal still requires a new review, and optional external media formats use their own decoders. |
| 30 | Operation history | Pass | SQLite persisted across connections. The desktop displayed durable batch history and a local vault. Vault pages contain 50 operations. Journal review shows the last 50 events. CLI and browser jobs have separate scope. |
| 31 | Reports | Pass | A separate reader checked the JSON batch count and destination. Python SQLite verified the version 2 snapshot, five rows and matching allocation totals. Reports contain private paths. |
| 32 | Benchmark laboratory | Pass | The Windows app measured four codec rows on a selected file. Timing and ratios depend on hardware and content. |
| 33 | Economics calculator | Pass | Website tests checked calculations and input handling. Savings depend on the entered capacity, price and assumptions. |
| 34 | CLI | Pass | Release binaries ran planning, execution, resume, verification, recovery, telemetry, model, media and cleanup fixtures. JSON is the CLI and report format. Desktop operations have readable results. |
| 35 | Public website | Pass | The [public 0.2.1 lab](https://arcven.github.io/OmniPack/#lab) loaded at mobile size and exercised file compression. Draft assets are separate. |
| 36 | Local browser tool | Pass | Gzip recovery, JPEG, PNG and video checks ran in Edge. Firefox and mobile-viewport WebKit exercised gzip and JPEG. Write access depends on browser capability. Disk, memory and codec limits apply. |
| 37 | Public repository | Pass | [arcven/OmniPack](https://github.com/arcven/OmniPack) was reachable with an MIT license. The draft uses a separate release branch. |
| 38 | Windows installer | Partial | The x64 NSIS payload launched in WebView2 158.0.4370.61 with a clean test profile and a profile previously used by the extracted 0.1.0 desktop. The theme and fixture survived. No installation, in-place setup upgrade or uninstall was performed on the personal machine. These checks still need a disposable Windows VM. |
| 39 | Research | Pass | [Benchmarks](BENCHMARKS.md), [research](RESEARCH.md) and this version's machine-readable fixture results distinguish actual measurements from assumptions. |

## Timing evidence

Seconds from one invocation per synthetic workload. Each input uses repeating sensor records. The mixed trial varies file length. The wall measurement starts when launching the approved CLI batch and ends after parsing the result. Error is wall time minus the profile estimate. Job sizes and profiles both vary, so these trials cannot rank the profiles.

| Workload | Bytes | Raw sample | Profile estimate | Engine | Wall | Error |
|---|---:|---:|---:|---:|---:|---:|
| Tiny, Maximum | 11,008 | 0.0036 | 0.0036 | 0.1007 | 0.1669 | +0.1633 |
| Mixed, Balanced | 1,565,536 | 0.0321 | 0.0935 | 0.2295 | 0.2885 | +0.1950 |
| Longer, Quiet | 16,777,216 | 0.2309 | 8.0185 | 8.6842 | 8.7480 | +0.7295 |

## Follow-up checks

We used the short baseline trials to set an initial allowance of 50 ms per file and 65 ms for launching the CLI. The earlier table is the baseline. These two additional trials used the revised forecast. [Run A](benchmarks/results/windows-reference/security-qa-030.json) overlapped compilation and [run B](benchmarks/results/windows-reference/antivirus-qa-030.json) includes scanner evidence. Numbers are seconds. Wall error is observed time minus predicted wall time.

| Run | Load | Engine estimate | Engine | Wall estimate | Wall | Wall error |
|---|---|---:|---:|---:|---:|---:|
| A | tiny | 0.1049 | 0.2742 | 0.1699 | 0.4016 | +0.2317 |
| A | mixed | 0.2435 | 0.5311 | 0.3085 | 0.6402 | +0.3316 |
| A | longer | 8.1685 | 9.0301 | 8.2335 | 9.1571 | +0.9236 |
| B | tiny | 0.1041 | 0.1115 | 0.1691 | 0.1748 | +0.0057 |
| B | mixed | 0.2435 | 0.2723 | 0.3085 | 0.3432 | +0.0347 |
| B | longer | 8.1685 | 8.3802 | 8.2335 | 8.4441 | +0.2106 |

## Isolated worker results

The next local trial used the same synthetic data with the new worker. Maximum completed in 0.226 seconds end-to-end, Balanced in 0.39 seconds and Quiet in 8.60 seconds. Their wall estimates were low by 0.06, 0.09 and 0.36 seconds respectively. Inputs differ by profile. These numbers include the worker launch. For system scan and history checks see the [local fixture procedure](docs/acceptance.md).

## Failures and release gates

- The first cleanup run moved the fixture but reported failure on a successful alternate Windows Shell result. The fixture was recovered. The adapter now checks the moved handle's actual Recycle Bin location. Both recovery routes passed the rerun.
- A missing Pillow test dependency initially blocked EXIF inspection. The rerun with Pillow verified the metadata. Exact JPEG and FLAC tools are separate, hash-checked dependencies.
- Scan storage depends on temporary disk capacity. Directory depth is limited to 96. A single archive plan has its own 50,000-candidate and approximate 16 MiB review budgets. Large duplicate reviews can require narrower scope. Repeat full-volume coverage under memory pressure and real disk exhaustion. Low-space preflight was tested separately.
- No disposable VM was available. GitHub declined workflow creation with HTTP 403. Testing remained local. Complete the [VM, scanner and installer tests](docs/acceptance.md), record remaining limitations and review the unsigned packages before public distribution. No security policy was changed.
