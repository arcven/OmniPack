"""Stop a disposable batch process mid-write, restart it and verify every output."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
import time


def run(binary, *args):
    return subprocess.run([binary, "--quiet", *args], check=True, capture_output=True, text=True, timeout=90)


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--bin", type=Path, required=True)
    args.add_argument("--scratch", type=Path, required=True)
    opts = args.parse_args()
    cli = opts.bin.resolve() / "omnipack.exe"
    with tempfile.TemporaryDirectory(dir=opts.scratch.resolve()) as tmp:
        root = Path(tmp)
        src = root / "input"
        dst = root / "output"
        src.mkdir()
        dst.mkdir()
        for i in range(3):
            (src / f"data-{i}.txt").write_bytes(bytes([65+i]) * (4 << 20))
        preview = run(cli, "plan", src)
        fingerprint = re.search(r"Approval fingerprint: ([a-f0-9]{64})", preview.stderr)[1]
        job = dst / ("omnipack-" + fingerprint[:16])
        plan = root / "preview.json"
        plan.write_text(preview.stdout, encoding="utf-8")
        approval = [dst, "--root", src, "--approve", fingerprint]
        journal = job / "journal.jsonl"
        child = subprocess.Popen([cli, "--quiet", "apply", plan, *approval, "--profile", "quiet"],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        try:
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline:
                if child.poll() is not None:
                    raise RuntimeError("Batch ended before interruption")
                if journal.exists() and (job / "000001.omni").exists():
                    time.sleep(0.2)
                    break
                time.sleep(0.05)
            else:
                raise TimeoutError("No durable checkpoint")
        finally:
            if child.poll() is None:
                child.kill()
            child.wait(timeout=10)
        completed = list(job.glob("*.omni"))
        assert len(completed) == 1
        first = completed[0].stat().st_mtime_ns
        result = json.loads(run(cli, "apply", job / "approved-plan.json", *approval, "--resume").stdout)
        assert result["verified"] == 3 and result["reused"] == 1 and result["failed"] == 0
        assert len(list(job.glob("*.omni"))) == 3 and first == completed[0].stat().st_mtime_ns
        for index, entry in enumerate(json.loads(preview.stdout)["candidates"], start=1):
            source = Path(entry["entry"]["path"])
            expected = hashlib.sha256(source.read_bytes()).hexdigest()
            proof = json.loads(run(cli, "verify", job / f"{index:06}.omni").stdout)
            assert proof["restored_sha256"] == expected == entry["sha256"]
        print("Interrupted process resumed with 1 reused archive, 3 verified hashes and 3 originals.")


if __name__ == "__main__":
    main()
