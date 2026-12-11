"""Exercise released executables on synthetic fixtures. Writes one sanitized JSON report."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import tempfile
import time

from fixtures import corpus


def run(*arguments):
    started = time.perf_counter()
    proc = subprocess.run([str(a) for a in arguments], check=True, capture_output=True, encoding="utf-8")
    return (json.loads(proc.stdout) if proc.stdout.strip() else None,
            time.perf_counter()-started, proc.stderr)


def measure(bin_dir, work):
    cli, restore = bin_dir/"omnipack.exe", bin_dir/"omnirestore.exe"
    rows = []
    with tempfile.TemporaryDirectory(dir=work) as tmp:
        root = Path(tmp)
        src = root/"data"
        src.mkdir()
        data = corpus()
        for filename, contents in data.items():
            # The general binary extension includes the pre-compressed fixture in the allowlist.
            name = filename if not filename.endswith(".zlib") else filename+".bin"
            source = src/name
            source.write_bytes(contents)
            digest = hashlib.sha256(contents).hexdigest()
            for codec in ("store","lz4","zstd","xz"):
                archive = root/(name+"."+codec+".omni")
                out = root/(name+"."+codec+".bin")
                proof, packed_s, _ = run(cli, "compress", source, archive, "--codec", codec, "--quiet")
                verified, verify_s, _ = run(cli, "verify", archive, "--quiet")
                recovered, restore_s, _ = run(restore, archive, out)
                assert digest == proof["original_sha256"] == verified["restored_sha256"] == recovered["restored_sha256"]
                assert out.read_bytes() == contents == source.read_bytes()
                rows.append(dict(fixture=filename,codec=codec,logical_bytes=len(contents),archive_bytes=archive.stat().st_size,
                                 pack_wall_s=packed_s,verify_wall_s=verify_s,independent_restore_wall_s=restore_s,
                                 verified=True,source_sha256=digest))
        planfile = root/"plan.json"
        _, plan_s, stderr = run(cli,"plan",src,"--output",planfile,"--quiet")
        plan=json.loads(planfile.read_text(encoding="utf8"))
        key=next(line.split(": ",1)[1] for line in stderr.splitlines() if line.startswith("Approval fingerprint: "))
        result, apply_s, _=run(cli,"apply",planfile,root,"--root",src,"--approve",key,"--quiet")
        assert not result["failed"] and result["verified"]==len(plan["candidates"])
        summary=dict(eligible=len(plan["candidates"]),estimated_archive_reduction=plan["estimated_archive_reduction"],
                     estimated_seconds=plan["estimated_seconds"],plan_wall_seconds=plan_s,batch_wall_seconds=apply_s,
                     actual_reclaimed_bytes=result["actual_reclaimed_bytes"],
                     chosen=[dict(fixture=Path(c["entry"]["path"]).name,codec=c["codec"]) for c in plan["candidates"]])
    return dict(environment=dict(os=platform.system(),release=platform.release(),architecture=platform.machine()),
                methodology="One sequential run per file and codec. Wall times include process startup, filesystem operations and verification. Order fixed. Warm cache and concurrent load uncontrolled.", rows=rows,adaptive_batch=summary)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin",type=Path,required=True)
    parser.add_argument("--work",type=Path,required=True)
    parser.add_argument("--output",type=Path,required=True)
    args=parser.parse_args()
    report=measure(args.bin.resolve(),args.work.resolve())
    with args.output.open("x",encoding="utf8") as f:
        json.dump(report,f,indent=2)
        f.write("\n")
    print(json.dumps(report["adaptive_batch"],indent=2))
