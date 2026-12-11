# OmniPack

OmniPack analyzes storage on Windows and compresses files locally. The Rust desktop and command-line tools verify archives before saving them. The browser lab works with a single file at a time, directly on your device.

**[Try the browser compressor](https://arcven.github.io/OmniPack/#lab)** · **[Download for Windows or offline use](https://github.com/arcven/OmniPack/releases/tag/v0.2.1)**

- **Analyze storage.** See which files and categories use the most space and export your scan as JSON.
- **Archive and recover.** Create `.omni` archives on Windows or `.gz` archives in the browser, and verify that you can recover the original bytes.
- **Compress media.** Make smaller JPEG, MP4, MOV or WebM copies in supported browsers and compare their file sizes before saving.

## Compress a file on your device

Choose a file and compress it. When the result is smaller, supported browsers and the Windows lab offer **Keep original** or **Replace original**. The prompt shows both sizes and the filename. Same-format replacement overwrites the selected media after approval. For gzip, choose the original folder. OmniPack saves a new sibling archive, reads it back, verifies the recovered contents and checks the source again before removing the original. An existing archive blocks replacement. Browsers without writable file access offer a download.

In the Windows analyzer, archive creation, recovery and batch operations show their results and output paths. **Show in folder** opens the saved location. **Export report as JSON** saves a separate report.

Open the standalone **OmniPack-Lab.html** from the release downloads in a current browser, or open **Compression** in the Windows app. Files stay on your device. On phones, open the hosted page in a browser that supports Web Workers, compression streams and the codecs your file needs.

- **Same file format** offers a new JPEG, MP4, MOV or WebM with the same filename and extension. Press **Create same-format copy** to re-encode. This can change visual quality, color representation and metadata. OmniPack compares measured sizes and offers the original if the candidate is larger or equal. Use the exact archive to preserve all original bytes.
- **Exact archive (.gz)** accepts any file type, including videos and binaries. Its compressed download ends in `.gz`. **Save restored file** saves the verified original bytes with the input filename. An already-compressed input can yield a larger archive.
- Large gzip jobs use streaming SHA-256 and compression. Hosted browsers with private filesystem storage can keep both intermediate files on disk. Standalone HTML and browsers without that API use browser-managed Blob storage. Available storage, memory, filesystem limits and codec support determine what a device can finish. Closing the page or pressing **Cancel** stops a running job. **Clear result** releases its temporary data.
- JPEG encoding needs memory for the decoded image. Video encoding requires compatible WebCodecs encoders. The app checks the new container, recognized track counts, dimensions, duration and a decoded frame before offering a replacement copy. Unknown or vendor-specific metadata can be lost during media conversion.

## Start on Windows

Extract the portable distribution to a folder. Launch `omnipack-desktop.exe` for the graphical workspace. The desktop requires the Microsoft Edge WebView2 Evergreen Runtime. The independent CLI and recovery executable work without the desktop. The preview binaries are unsigned.

1. Choose **Analyze a folder** and select a folder you own. For a broader read-only scan, use **Full PC Scan** and review the drive list.
2. Open **Storage Analyzer**. Click a category to filter its files, then select a filename to inspect its path, size and allocation.
3. Open **Optimization Plans** to sample eligible data. Review the proposed file count, selected scopes, estimated archive reduction and duration.
4. Approve the batch and choose a destination. Each archive is published only after decode verification. The output folder contains a durable JSON Lines journal mapping archives to their source names.
5. Use **Recovery** to verify or restore an archive to a new path. Keep the original and any existing backup.

Archiving makes another copy. Both copies occupy storage. Only a measured change in filesystem allocation can establish reclaimed capacity. Actual time and output size can differ from sample estimates.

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

Use **Save SQLite catalog** or `omnipack snapshot "D:\My Data" --destination scan.omnicatalog` for a local SQLite copy of the scan. This file contains the scanned paths. The interactive catalog remains in memory unless you export it.

The local experimental build also offers per-file NTFS compression under **Compression → Review a text file**. It shows the actual current state, requires approval for the in-place change, then asks for a new journal destination. The same flow expands a compressed file. Standard source builds leave this adapter disabled unless the `experimental-ntfs` feature is requested.

## Coverage and limits

The scanner indexes at most 50,000 files, 250,000 directory entries, 96 levels of traversal and approximately 32 MiB of indexed path text per scan. It returns coverage, exclusions and errors. Narrow the scope when the report marks it partial. Root and output path policies exclude system and credential locations, reparse points and offline placeholders. Files change over time. Results describe the observed scan.

The native archive format uses 64-bit lengths and bounded reads. The writer stops on read, storage or verification failures. Recovery checks the available destination space before writing. The integrity check covers the primary file bytes. Restored files are new objects with destination permissions. Alternate streams, ACLs, ownership, filesystem timestamps, hard links and sparse layout require separate preservation. The browser lab uses standard gzip for exact archives. Its downloads can be opened with a gzip utility.

## Project guides

- [Build, run and publish](docs/build.md)
- [Architecture and archive format](docs/architecture.md)
- [Windows adapter and experimental NTFS test](docs/windows.md)
- [Feature acceptance and limitations](DEVELOPMENT_STATUS.md)
- [Reproducible benchmarks](BENCHMARKS.md) and [research](RESEARCH.md)
- [Contribution guide](CONTRIBUTING.md), [security reporting](SECURITY.md) and [license](LICENSE)

If OmniPack helps you manage your storage, star the repository to find it again and follow its development.
