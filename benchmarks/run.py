"""Compare verified in-memory payloads. Writes JSON and CSV to a new directory."""

import argparse
import csv
import gzip
import hashlib
import json
import lzma
import os
import platform
import random
import statistics
import time
import zlib
from pathlib import Path

from fixtures import corpus


def codecs():
    copy = lambda data: memoryview(data).tobytes()
    table = {
        "store": (copy, copy),
        "gzip-6": (lambda b: gzip.compress(b, compresslevel=6, mtime=0), gzip.decompress),
        "xz-3": (lambda b: lzma.compress(b, preset=3), lzma.decompress),
    }
    versions = {"python": platform.python_version(), "zlib": zlib.ZLIB_RUNTIME_VERSION}
    # Windows CPython loads liblzma through _lzma.pyd; the API exposes no version.
    versions["liblzma"] = "CPython linked library, version unreported by lzma module"
    try:
        import zstandard
    except ImportError:
        pass
    else:
        table["zstd-3"] = (zstandard.ZstdCompressor(level=3).compress,
                           zstandard.ZstdDecompressor().decompress)
        versions["zstandard"] = zstandard.__version__
        versions["libzstd"] = ".".join(map(str, zstandard.ZSTD_VERSION))
    try:
        import lz4.frame
    except ImportError:
        pass
    else:
        table["lz4-default"] = (lz4.frame.compress, lz4.frame.decompress)
        versions["lz4"] = lz4.__version__
        versions["liblz4"] = lz4.library_version_string()
    return table, versions


def timed(call, data):
    start = time.perf_counter_ns()
    value = call(data)
    return value, time.perf_counter_ns() - start


def digest(data):
    return hashlib.sha256(data).digest()


def select(data, table):
    # Fixed 16 KiB windows avoid a length-dependent sampling budget.
    width = min(16384, len(data) // 3)
    starts = (0, (len(data) - width) // 2, len(data) - width)
    sample = b"".join(data[start:start + width] for start in starts)
    lengths = {name: len(pair[0](sample)) for name, pair in table.items()
               if name != "store"}
    best = min(lengths, key=lengths.get)
    return best if lengths[best] < len(sample) * 0.97 else "store"


def trial(data, expected, table, profile):
    start = time.perf_counter_ns()
    selected = select(data, table) if profile == "sample-select" else profile
    encode, decode = table[selected]
    selection_ns = time.perf_counter_ns() - start
    encoded, encode_ns = timed(encode, data)
    restored, decode_ns = timed(decode, encoded)
    actual, verify_ns = timed(digest, restored)
    valid = len(data) == len(restored) and expected == actual
    if not valid:
        raise ValueError(f"Integrity check failed with {selected}")
    return {"selected": selected, "stored_bytes": len(encoded),
            "select_ns": selection_ns, "encode_ns": encode_ns,
            "decode_ns": decode_ns, "verify_ns": verify_ns,
            "total_ns": time.perf_counter_ns() - start, "verified": valid}


def run(out, repeats):
    if not 1 <= repeats <= 101:
        raise ValueError("repeats must be between 1 and 101")
    if out.exists():
        raise FileExistsError("Choose a new output directory to preserve previous results")
    fixtures = corpus()
    table, versions = codecs()
    profiles = [*table, "sample-select"]
    pairs = [(name, profile) for name in fixtures for profile in profiles]
    hashes = {name: digest(data) for name, data in fixtures.items()}
    rng = random.Random(60412)
    samples = []
    for repetition in range(repeats + 1):
        rng.shuffle(pairs)
        for name, profile in pairs:
            result = trial(fixtures[name], hashes[name], table, profile)
            if repetition:
                samples.append({"fixture": name, "profile": profile, "repeat": repetition,
                                "input_bytes": len(fixtures[name]), **result})
    rows = []
    for name, profile in sorted(pairs):
        subset = [v for v in samples if v["fixture"] == name and v["profile"] == profile]
        first = subset[0]
        if len({(s["stored_bytes"], s["selected"]) for s in subset}) != 1:
            raise ValueError("Non-deterministic encoded size or strategy")
        row = {k: first[k] for k in ("fixture", "profile", "selected", "input_bytes",
                                     "stored_bytes", "verified")}
        for key in ("select_ns", "encode_ns", "decode_ns", "verify_ns", "total_ns"):
            row[key] = statistics.median([v[key] for v in subset])
        rows.append(row)
    config = {"os": platform.system(), "os_release": platform.release(),
              "architecture": platform.machine(), "logical_cpus": os.cpu_count(),
              "cpu": platform.processor(), "versions": versions, "warmups": 1,
              "repeats": repeats, "order_shuffle_seed": 60412}
    payload = {"schema": 1, "environment": config, "fixtures_sha256":
               {k: v.hex() for k, v in hashes.items()}, "medians": rows, "trials": samples}
    out.mkdir(parents=True)
    with (out / "report.json").open("x", encoding="utf-8") as file:
        json.dump(payload, file, indent=2)
        file.write("\n")
    with (out / "medians.csv").open("x", newline="", encoding="utf-8") as file:
        writer = csv.DictWriter(file, fieldnames=rows[0].keys())
        writer.writeheader()
        writer.writerows(rows)
    print(f"{len(samples)} measured round trips verified across {len(fixtures)} fixtures.")
    for profile in profiles:
        subset = [row for row in rows if row["profile"] == profile]
        print(f"{profile:16s} {sum(r['stored_bytes'] for r in subset):10,d} bytes "
              f"{sum(r['total_ns'] for r in subset) / 1e6:9.2f} ms")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--repeats", type=int, default=5)
    args = parser.parse_args()
    run(args.output, args.repeats)
