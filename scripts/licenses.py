"""Refresh the installer's license bundle from the two locked Windows dependency graphs."""
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED
from package import add_notices, ROOT

out = ROOT/"apps/desktop/src-tauri/resources/third-party.zip"
out.parent.mkdir(exist_ok=True)
with TemporaryDirectory(dir=out.parent) as tmp:
    staging = Path(tmp)/"notices.zip"
    with ZipFile(staging, "w", ZIP_DEFLATED, strict_timestamps=False) as bundle:
        bundle.write(ROOT/"apps/website/public/THIRD-PARTY.txt", "licenses/browser.txt")
        add_notices(bundle)
    with ZipFile(staging) as check:
        assert check.testzip() is None
        assert "licenses/rust-index.json" in check.namelist()
        assert "licenses/npm/react/LICENSE" in check.namelist()
        print(f"{len(check.namelist())} license entries verified")
    staging.replace(out)
