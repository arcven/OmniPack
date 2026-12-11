"""Complete an existing Windows package directory with the portable browser lab and sources."""
import argparse
import hashlib
from pathlib import Path
import subprocess
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    out = args.out.resolve()
    portable = out / "OmniPack-Windows-x64.zip"
    installers = list(out.glob("OmniPack_*-setup.exe"))
    if not portable.is_file() or len(installers) != 1:
        raise SystemExit("Prepare a clean directory with one portable ZIP and one installer.")
    lab = out / "OmniPack-Lab.html"
    subprocess.run(["node", "scripts/offline.mjs", str(lab)], cwd=ROOT/"apps/website", check=True)
    source = out / "OmniPack-Source.zip"
    subprocess.run(["git", "archive", "--format=zip", "--prefix=OmniPack/", "--output", str(source), "HEAD"], cwd=ROOT, check=True)
    for path in (source, portable):
        with ZipFile(path) as archive:
            if archive.testzip() is not None:
                raise SystemExit(f"Package integrity check failed for {path.name}")
    paths = [portable, installers[0], source, lab]
    sums = []
    for path in paths:
        digest = hashlib.sha256()
        with path.open("rb") as stream:
            for block in iter(lambda: stream.read(1024 * 1024), b""):
                digest.update(block)
        sums.append(f"{digest.hexdigest()}  {path.name}\n")
    (out/"SHA256SUMS.txt").write_text("".join(sums), encoding="ascii")

if __name__ == "__main__":
    main()
