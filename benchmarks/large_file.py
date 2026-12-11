"""Verify a native archive above the former 16 GiB limit using an NTFS sparse synthetic input."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--cli", required=True, type=Path)
parser.add_argument("--scratch", required=True, type=Path, help="Writable NTFS test directory")
args = parser.parse_args()
cli = args.cli.resolve()
with tempfile.TemporaryDirectory(dir=args.scratch.resolve()) as temporary:
    source = Path(temporary) / "large-fixture.bin"
    source.touch()
    subprocess.run(["fsutil", "sparse", "setflag", str(source)], check=True)
    size = 16 * 1024**3 + 123
    with source.open("r+b") as stream:
        stream.truncate(size)
        stream.seek(size - 8)
        stream.write(b"ENDTEST!")
    archive = source.with_suffix(".omni")
    start = time.monotonic()
    packed = json.loads(subprocess.check_output([cli, "compress", source, archive, "--codec", "zstd", "--quiet"]))
    checked = json.loads(subprocess.check_output([cli, "verify", archive, "--quiet"]))
    if checked["logical_bytes"] != size or packed["original_sha256"] != checked["restored_sha256"]:
        raise RuntimeError("Large archive failed verification")
    print(json.dumps({"source_bytes": size, "archive_bytes": archive.stat().st_size,
                      "restored_sha256": checked["restored_sha256"], "seconds": round(time.monotonic() - start, 1)}, indent=2))
