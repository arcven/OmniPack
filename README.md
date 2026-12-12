# OmniPack

**More storage. Same data. Full control.**

OmniPack is a local-first Windows storage analysis and verified archival tool. The desktop application and CLI share a Rust engine. A separate browser lab compresses one selected file locally. No account or paid API is required.

This branch contains **0.3.0, an unsigned Windows x64 draft**. The hosted lab and public download still use 0.2.1. See the [39 acceptance checks](DEVELOPMENT_STATUS.md) and [Windows test procedure](docs/acceptance.md).

## Compress a file on your device

[Open the browser lab](https://arcven.github.io/OmniPack/#lab) · [Download OmniPack 0.2.1 for Windows or offline use](https://github.com/arcven/OmniPack/releases/tag/v0.2.1)

Choose a file and compress it. When the result is smaller, supported browsers and the Windows lab offer **Keep original** or **Replace original**. The prompt shows both sizes and the filename. Same-format replacement overwrites the selected media after approval. For gzip, choose the original folder. OmniPack saves a new sibling archive, reads it back, verifies the recovered contents and checks the source again before removing the original. An existing archive blocks replacement. Browsers without writable file access offer a download.

In the Windows analyzer, archive creation, recovery and batch operations show their results and output paths. **Show in folder** opens the saved location. **Export report as JSON** saves a separate report.

Open the standalone **OmniPack-Lab.html** from the release downloads in a current browser, or open **Compression** in the Windows app. Files stay on your device. On phones, open the hosted page in a browser that supports Web Workers, compression streams and the codecs your file needs.

- **Same file format** offers a new JPEG, MP4, MOV or WebM with the same filename and extension. Press **Create same-format copy** to re-encode. This can change visual quality, color representation and metadata. OmniPack compares measured sizes and offers the original if the candidate is larger or equal. Use the exact archive to preserve all original bytes.
- **PNG optimization** in the draft recompresses eligible 8-bit, non-interlaced PNGs. It compares the inflated image data. Pixel preservation can still change file bytes. Inputs are limited to 64 MiB with at most 128 MiB of decoded scanlines. Animated images require an exact archive.
- **Exact archive (.gz)** accepts any file type, including videos and binaries. Its compressed download ends in `.gz`. **Save restored file** saves the verified original bytes with the input filename. An already-compressed input can yield a larger archive.
- Large gzip jobs use streaming SHA-256 and compression. Hosted browsers with private filesystem storage can keep both intermediate files on disk. Standalone HTML and browsers without that API use browser-managed Blob storage. Available storage, memory, filesystem limits and codec support determine what a device can finish. Closing the page or pressing **Cancel** stops a running job. **Clear result** releases its temporary data.
- JPEG encoding needs memory for the decoded image. Video encoding requires compatible WebCodecs encoders. The app checks the new container, recognized track counts, dimensions, duration and a decoded frame before offering a replacement copy. Unknown or vendor-specific metadata can be lost during media conversion.

## Start on Windows

Extract the portable distribution to a folder. Launch `omnipack-desktop.exe` for the graphical workspace. The desktop requires the Microsoft Edge WebView2 Evergreen Runtime. The independent CLI and recovery executable work without the desktop. The preview binaries are unsigned.

1. Choose **Analyze a folder** and select a folder you own. For a broader read-only scan, use **Full PC Scan** and review the drive list.
2. Open **Storage Analyzer**. Use the folder map or its text navigation to inspect allocated space. Click a category to filter files. Select a filename to inspect its path, size and allocation.
3. Open **Optimization Plans** to sample eligible data. Review the proposed file count, selected scopes, estimated archive reduction and duration.
4. Approve the batch and choose a destination. Each archive is published only after decode verification. The output folder contains a durable JSON Lines journal mapping archives to their source names.
5. Use **Recovery** to verify or restore an archive to a new path. Keep the original and any existing backup.

Archiving makes another copy. Both copies occupy storage. Only a measured change in filesystem allocation can establish reclaimed capacity. Actual time and output size can differ from sample estimates.

## Antivirus checks on Windows

Choose **Security**, then **Scan file** or **Scan folder** under Microsoft Defender or ClamAV. Authorize only the item you intend to check. Watch the elapsed time and review the vendor result code. Defender may use cloud protection under existing policy. For a quick or full system scan, read the policy warning and confirm the next scan. Windows Security manages detections, quarantine and remediation. Use **Review quarantine and detection history** to see reported actions and failures. The history counts describe past events. Open Windows Security to check current quarantine contents. System-scan results distinguish a new Defender completion timestamp from an exit code alone.

**Set up ClamAV** downloads the [ClamAV 1.5.5 Windows x64 package](https://github.com/Cisco-Talos/clamav/releases/tag/clamav-1.5.5) to your local app data and checks its SHA-256 before extraction. The optional scanner remains separate from the release ZIP. Use **Update ClamAV definitions** regularly. This add-on runs on demand and installs no service. ClamAV file and folder checks use official databases and leave files in place. A missing or expired definition set, unreadable input or scanner limit can reduce coverage. No scan proves a file is safe.

**AI Models** offers **Archive validated weights** for supported GGUF and Safetensors files. This uses a reversible byte shuffle with Zstandard. Restore these archives with OmniPack 0.3.0 or newer. Avoid opening models you do not trust.

## CLI quick start

Run these commands in PowerShell from the extracted distribution. Replace the example paths with your own.

```powershell
.\omnipack.exe drives
.\omnipack.exe scan "D:\My Data" --output scan.json
.\omnipack.exe plan "D:\My Data" --output plan.json
.\omnipack.exe apply plan.json "D:\Archive Output" --root "D:\My Data" --approve <fingerprint>
.\omnipack.exe compress notes.txt notes.txt.omni --codec zstd
.\omnipack.exe verify notes.txt.omni
.\omnirestore.exe notes.txt.omni recovered-notes.txt
```

Replace `<fingerprint>` with the digest printed on standard error by `plan`. Each output path must be new. A batch destination must be an existing directory. Run `omnipack --help` to see the other commands. `--all-fixed` requests accessible fixed drives with a recognized internal bus and confirmed non-hot-plug status. Other eligible local drives can be selected explicitly by path.

Use **Save SQLite catalog** or `omnipack snapshot "D:\My Data" --destination scan.omnicatalog` for a local SQLite copy of the scan. This file contains the scanned paths. The interactive catalog uses a temporary local SQLite file. Closing the scan normally removes it. Keep exported reports, plans and operation history private.

The local experimental build also offers per-file NTFS compression under **Compression → Review a text file**. It shows the actual current state, requires approval for the in-place change, then asks for a new journal destination. The same flow expands a compressed file. Standard source builds leave this adapter disabled unless the `experimental-ntfs` feature is requested.

## Coverage and limits

A scan accepts up to 32 roots and traverses up to 96 levels. It indexes beyond 50,000 files on disk. Review each root for incomplete coverage, access errors or cancellation. The CLI returns a page of up to 1,000 entries by default. Use a snapshot for the full catalog. Repeating a scan with different offsets reads the filesystem again. Archive planning separately limits candidate count and memory use. Narrow the scope when a plan is marked partial. **Resume selected drives** reuses completed drive results for the identical selection within 24 hours. A new drive scan replaces this checkpoint. The scanner excludes system and credential locations, reparse points and offline placeholders.

Quiet and Balanced batches run in an isolated Windows process with verified CPU and memory limits. The archive stream is paced separately from physical disk activity. Maximum uses one worker without a rate cap. If the process closes early, resume the saved plan.

Use **Operation History** for the local vault and individual batch journals. To resume a batch within 24 hours, load its saved `approved-plan.json` in **Optimization Plans**, confirm the original scope again and select the same parent destination. The program checks existing outputs before reusing them. In the vault, choose **Review files to restore** and **Verify and restore a copy**. Smart Cleanup requires a verified archive and separate approval for each eligible temporary file or unfinished download at least 30 days old. The Recycle Bin continues to use disk space.

The draft offers optional exact JPEG and WAV archiving with [separately installed tools](docs/acceptance.md). Transparent NTFS changes remain experimental. WOF is available for a new copy of eligible data. The source stays intact. Windows Security owns antivirus actions. A quick or full Defender scan requires confirmation of the existing remediation policy.

The native archive format uses 64-bit lengths and bounded reads. The writer stops on read, storage or verification failures. Recovery checks the available destination space before writing. The integrity check covers the primary file bytes. Restored files are new objects with destination permissions. Alternate streams, ACLs, ownership, filesystem timestamps, hard links and sparse layout require separate preservation. The browser lab uses standard gzip for exact archives. Its downloads can be opened with a gzip utility.

## Project guides

- [Build, run and publish](docs/build.md)
- [Architecture and archive format](docs/architecture.md)
- [Windows adapter and experimental NTFS test](docs/windows.md)
- [Feature acceptance and limitations](DEVELOPMENT_STATUS.md)
- [Reproducible benchmarks](BENCHMARKS.md) and [research](RESEARCH.md)
- [Contribution guide](CONTRIBUTING.md), [security reporting](SECURITY.md) and [license](LICENSE)
