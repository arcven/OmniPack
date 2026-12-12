# Reproducing the 0.3.0 checks

Run in an interactive x64 Windows developer PowerShell with the [build prerequisites](build.md), Node 24, Python 3 with Pillow, FFmpeg on PATH, Edge and the Evergreen WebView2 runtime. Use an uncompressed NTFS test directory under the current profile's local Documents folder. Each run should use fresh fixtures. Allow free space for more than 50,000 directory entries. The large test temporarily denies directory listing inside its own empty subfolder. The cleanup test sends one generated file to the Windows Recycle Bin and restores that exact item.

## Native builds and disposable fixtures

```powershell
$env:OMNIPACK_TEST_DIR = Join-Path $env:USERPROFILE ("Documents\OmniPack-QA-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $env:OMNIPACK_TEST_DIR
cargo test --locked --workspace --features experimental-ntfs
cargo test --locked --workspace --features experimental-ntfs -- --ignored --nocapture
cargo build --locked --release --workspace --features experimental-ntfs
python benchmarks/restart_cli.py --bin target/release --scratch $env:OMNIPACK_TEST_DIR
python benchmarks/release_acceptance.py --bin target/release --scratch $env:OMNIPACK_TEST_DIR --evidence "$env:OMNIPACK_TEST_DIR\result.json"
```

For exact photo and audio tests, extract the Windows static x64 package from [libjxl 0.13.0](https://github.com/libjxl/libjxl/releases/tag/v0.13.0) and [Xiph FLAC 1.5.0](https://downloads.xiph.org/releases/flac/flac-1.5.0-win.zip) separately. Append `--jxl-tools <directory-containing-cjxl-and-djxl> --flac-tools <Win64-directory>` to the Python command. Use fresh evidence paths. The application checks pinned hashes before running tools. These codecs are optional and distributed separately. Recovery uses `djxl photo.jxl new.jpg` and `flac -d --keep-foreign-metadata audio.flac -o new.wav`. Compare the recovered file hash with the original.

On an isolated Windows host with ClamAV and definitions in its supported installation, append `--clamav`. This checks the engine and signatures and requires a successful benign directory scan. An unavailable scanner fails this opt-in test. Defender folder checks use `omnipack security-scan defender <fresh-fixture-folder>`. For quick and full scans, use a disposable VM with known policy. Review Windows Security before selecting either mode. Record the actual exit code, elapsed time and any vendor events. Keep all personal scan history out of release artifacts.

On a Windows computer with Defender and the managed ClamAV engine, set the following environment variable before running the packaged desktop suite. This opts into real folder and file scans over the generated fixtures. The suite leaves quick and full system scans unapproved.

```powershell
$env:OMNIPACK_TEST_SCANNERS="1"
```

The CLI supports `clam-update --install` for an explicit first setup, `clam-update` for definition refresh, `clam-diagnostics` for the database version and `security-scan clamav <file-or-folder>` for a scan. A system ClamAV installation can maintain its own databases. The tests use an isolated custom hash database for one harmless text file to check a positive vendor return code. This database never enters the installed signatures or normal application scan.

## Desktop, browser and packages

```powershell
npm.cmd --prefix apps/website ci
npm.cmd --prefix apps/desktop ci
npm.cmd --prefix apps/website test
npm.cmd --prefix apps/website run build
Push-Location apps/website
npx.cmd playwright install firefox webkit
Pop-Location
node apps/website/tests/browser.mjs
node apps/website/tests/engines.mjs
npm.cmd --prefix apps/desktop run tauri -- build --features experimental-ntfs --bundles nsis
$stage = Join-Path $env:OMNIPACK_TEST_DIR 'release'
python scripts/package.py --cli-dir target/release --desktop-dir apps/desktop/src-tauri/target/release --out $stage
python scripts/distribution.py --out $stage
Expand-Archive -LiteralPath "$stage\OmniPack-Windows-x64.zip" -DestinationPath "$stage\portable"
node apps/desktop/tests/windows-smoke.mjs "$stage\portable\omnipack-desktop.exe"
$env:OMNIPACK_OFFLINE_HTML = "$stage\OmniPack-Lab.html"
node apps/website/tests/browser.mjs
Remove-Item Env:\OMNIPACK_OFFLINE_HTML
foreach ($line in Get-Content "$stage\SHA256SUMS.txt") {
  $hash, $name = $line -split '  ', 2
  if ((Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $stage $name)).Hash -ne $hash) { throw $name }
}
```

Use the actual build directories when overriding `CARGO_TARGET_DIR`. The source ZIP uses Git HEAD. Run from a clean checkout. The desktop test controls only the launched test process and its dialogs. It aborts on a folder-path mismatch. Do not interact with those dialogs during the test.

## Recovery and release gates

For a CLI batch use the fingerprint printed during review and the same authorized roots. `apply` takes the original parent of the numbered job folder.

```powershell
.\omnipack.exe apply "$job\approved-plan.json" $parent --root $scope --approve $fingerprint --resume --profile quiet
.\omnirestore.exe "$job\000001.omni" "$env:OMNIPACK_TEST_DIR\recovered.txt"
```

Use an isolated Windows VM snapshot for each installation scenario. Record the VM edition, x64 runtime and installer version. Check the behavior with WebView2 missing and present, launch the portable ZIP, install into a clean profile, then separately upgrade a confirmed 0.1.0 install. Exercise scan, archive, restore, a restart and uninstall. Verify fixture hashes, user data retention and absence of stale shortcuts. Restore the snapshot between scenarios. Repeat whole-drive coverage with several disposable volumes, constrained memory and a nearly full target. Do not publish the draft until the [open gates](../DEVELOPMENT_STATUS.md) have been reviewed.

## Local fixture verification

From the repository root with the same environment, run the following checks after a release build. The payload check requires 7-Zip and a locally verified 0.1.0 installer. Set $previousInstaller to its complete path.

```powershell
node apps/desktop/tests/local-security.mjs
cargo test --locked --workspace --features experimental-ntfs kernel_bounds_an_isolated_worker
node apps/desktop/tests/payload-upgrade.mjs $previousInstaller "$stage\OmniPack_0.3.0_x64-setup.exe"
```

The local security test renders fixed Defender responses in an isolated React component. The native suite checks the approved scan arguments, refusal, completion timestamps and ambiguous results. These tests perform no system scan and take no quarantine actions. The payload check runs the extracted desktop executable in separate disposable WebView2 profiles. It does not execute the NSIS installer, touch installed applications or establish that setup and uninstall work. Keep the disposable VM tests as a separate gate.
