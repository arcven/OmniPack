"""Package built Windows binaries, notices and checksums. Run from the repository root."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def cargo_credits():
    packages = {}
    for manifest in ("Cargo.toml", "apps/desktop/src-tauri/Cargo.toml"):
        command = ["cargo", "metadata", "--locked", "--format-version=1",
                   "--filter-platform", "x86_64-pc-windows-msvc", "--manifest-path", manifest]
        data = json.loads(subprocess.check_output(command, cwd=ROOT))
        packages.update({p["id"]: p for p in data["packages"] if p["source"]})
    return packages.values()


def add_notices(bundle):
    index = []
    for pkg in sorted(cargo_credits(), key=lambda p: (p["name"], p["version"])):
        tag = f'{pkg["name"]}-{pkg["version"]}'
        folder = Path(pkg["manifest_path"]).parent
        texts = [p for p in folder.iterdir() if p.is_file() and
                 p.name.lower().startswith(("license", "licence", "copying", "notice", "copyright", "unlicense"))]
        if pkg.get("license_file"):
            texts.append(folder / pkg["license_file"])
        if pkg["name"] in ("zstd-sys", "lzma-sys", "webview2-com-sys", "tauri-winres"):
            texts.extend(p for p in folder.rglob("*") if p.is_file() and p.name.lower().startswith(("license", "copying", "notice")))
        for path in sorted(set(texts)):
            if path.is_file() and path.is_relative_to(folder):
                bundle.write(path, f'licenses/rust/{tag}/{path.relative_to(folder).as_posix()}')
        index.append(dict(package=tag, license=pkg["license"], repository=pkg["repository"]))
    bundle.writestr("licenses/rust-index.json", json.dumps(index, indent=2))
    for pkg in ("react", "react-dom", "scheduler", "lucide-react", "@tauri-apps/api"):
        location = ROOT/"apps/desktop/node_modules"/pkg
        for file in location.iterdir():
            if file.is_file() and file.name.lower().startswith(("license","licence","copying","notice")):
                bundle.write(file, f"licenses/npm/{pkg}/{file.name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli-dir", type=Path, required=True)
    parser.add_argument("--desktop-dir", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    output = args.out / "OmniPack-Windows-x64.zip"
    with zipfile.ZipFile(output, "x", zipfile.ZIP_DEFLATED, compresslevel=6, strict_timestamps=False) as bundle:
        for file in (args.cli_dir/"omnipack.exe", args.cli_dir/"omnirestore.exe", args.desktop_dir/"omnipack-desktop.exe"):
            bundle.write(file, file.name)
        for doc in ("README.md","LICENSE","THIRD_PARTY_NOTICES.md","DEVELOPMENT_STATUS.md","CHANGELOG.md","docs/acceptance.md","docs/architecture.md","docs/windows.md","docs/build.md"):
            bundle.write(ROOT/doc, doc)
        bundle.write(ROOT/"apps/website/public/THIRD-PARTY.txt", "licenses/browser.txt")
        add_notices(bundle)
    installers = []
    version = json.loads((ROOT/"apps/desktop/src-tauri/tauri.conf.json").read_text())["version"]
    for source in (args.desktop_dir/"bundle/nsis").glob(f'OmniPack_{version}_*-setup.exe'):
        target = args.out/source.name
        if target.exists():
            raise FileExistsError(target)
        shutil.copyfile(source,target)
        installers.append(target)
    with (args.out/"SHA256SUMS.txt").open("x",encoding="ascii") as file:
        for item in [output, *installers]:
            file.write(hashlib.sha256(item.read_bytes()).hexdigest()+"  "+item.name+"\n")


if __name__ == "__main__":
    main()
