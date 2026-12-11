# OmniBench reference run

## Large-file regression in 0.2.0

The Windows x64 CLI packed and verified a 17,179,869,307-byte synthetic sparse file in 121.4 seconds on the test host. Its Zstandard archive was 524,417 bytes. The verified decoded SHA-256 was `05e8bc3cb48b02c406f4093706f8790b8b351546ae6ef44bca6c65467ae29502`. The input consists of zeros followed by eight marker bytes. It measures streaming beyond the former 16 GiB boundary. [Reproduce the large-file test](benchmarks/large_file.py)

The browser test streamed 268,435,471 bytes, downloaded the restored file and independently hashed it. JPEG, MP4, MOV and WebM produced smaller same-extension copies on the Windows Edge test host. Each downloaded video fixture passed a full FFmpeg audio and video decode. These generated fixtures measure correctness. Compression ratios and speed vary with real media. [Browser tests and fixtures](apps/website/tests)

## Reference corpus

This experiment measures encoded payload bytes and repeatable in-memory recovery on six generated inputs. It compares store, Gzip level 6, XZ preset 3, Zstandard level 3, LZ4 frame defaults and a bounded sample selector. It measures a Python reference implementation. Use the native application on disposable files to measure the cost of its own archive format and filesystem operations.

## Reproduce it

Use Python 3.10 or later with the standard gzip and lzma modules. For all six profiles, install the optional Python bindings in a development virtual environment. These packages are benchmark-only dependencies. From the repository root on Windows, run:

```powershell
py -3 -m venv .bench-env
.\.bench-env\Scripts\python -m pip install zstandard==0.25.0 lz4==4.4.5
.\.bench-env\Scripts\python benchmarks/run.py --output .bench-run --repeats 5
```

On other platforms, use `.bench-env/bin/python` after creating the environment. If optional codecs are missing, the harness records only the available profiles. Each run requires a new output directory so earlier measurements survive. The corpus is generated in memory and contains no user files.

## What is timed

- Each fixture and profile gets one untimed warmup pass and five recorded trials. A fixed-seed shuffle varies the order before each pass. The native clock is sampled with `perf_counter_ns`.
- The store baseline copies its input into a new buffer and copies it again for restoration. Each compressed method emits a complete codec stream. Output bytes include codec frame overhead. A SHA-256 digest of the decoded bytes must match the reference digest, and byte lengths must match.
- Reference digests are computed before the trials. The timed verify phase hashes the decoded bytes. The total phase includes selection, encoding, decoding, verification and small Python dispatch overheads. Each aggregate below sums the six **per-fixture median** total times. This differs from taking the median of six-file jobs.
- The adaptive profile tries every available codec on up to three 16 KiB windows and picks the smallest sample output when it beats store by more than 3%. Its selection time is in the total. A fixed policy skips the sample trials. The selector scores encoded size only.
- A single thread runs the harness. Codec objects for Zstandard are reused between calls. System load, power mode, thermal state and CPU scheduling were uncontrolled. The output files record runtime versions, architecture and logical CPU count.
- Peak memory, filesystem allocation, disk I/O, antivirus overhead and metadata restoration are outside this reference run. Throughput for a recorded stage may be computed as input bytes divided by elapsed seconds and by 1,048,576, yielding MiB/s. Retaining an archive alongside its source uses additional disk space.

## Datasets and results

| Reference profile | Aggregate stored bytes | Sum of median verified times |
| --- | ---: | ---: |
| Store | 5,348,476 | 0.091 s |
| LZ4 | 2,942,399 | 0.189 s |
| Zstandard level 3 | 2,704,889 | 0.303 s |
| Gzip level 6 | 2,799,439 | 2.551 s |
| XZ preset 3 | 2,688,364 | 12.594 s |
| Smallest sampled encoding | 2,685,804 | 5.284 s |

![Encoded sizes and verified round-trip times across the six fixtures](benchmarks/results/windows-reference/comparison.png)

## Windows release executables

The packaged CLI archived six synthetic inputs with each of four codecs. The independent recovery utility reconstructed all 24 archives, and the harness compared their bytes against the original inputs. A 1 MiB structured-record file produced archives of 1,048,672 B with store, 197,286 B with LZ4, 54,939 B with Zstandard and 50,136 B with XZ. These sizes include the 96-byte integrity header. [Executable measurements](benchmarks/results/windows-reference/native.json)

The native planner selected five files for archive copies. It estimated 0.133 s of processing. Measured wall time for executing the reviewed batch was 0.314 s, including process startup and filesystem work. Building the plan took another 0.230 s. Physical space reclaimed was zero. This single run exposes the cost of verification and fixed overhead on a small batch. [Native harness](benchmarks/native.py)

Five fixtures contain exactly one MiB each. They represent repetitive records, zero bytes, high-entropy bytes, a half-records/half-noise mixture and a fixture with deliberately misleading probe windows. A sixth contains an already-compressed zlib stream made from the records. The data generator and digests make every input reproducible. [Generator](benchmarks/fixtures.py) · [Trial data and environment](benchmarks/results/windows-reference/report.json) · [Median CSV](benchmarks/results/windows-reference/medians.csv)
