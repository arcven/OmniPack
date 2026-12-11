# Third-party software

OmniPack's original source and brand assets are released under the MIT license. Components retain their original terms. Cargo lockfiles and npm package locks identify exact package versions. The Windows packaging script collects license texts and package metadata from the locally resolved dependency graphs. The website's production assets include its runtime dependency notices.

| Component | Use |
| --- | --- |
| Tauri, Wry, Tao, WebView2 bindings, rfd | Window, native IPC and file selection |
| React, React DOM, Scheduler and Lucide | Interface and icons |
| @noble/hashes and Mediabunny | Browser streaming SHA-256 and video demuxing, encoding and muxing. Full license texts and the source distribution link are in apps/website/public/THIRD-PARTY.txt. |
| RustCrypto SHA-2, Serde, serde_json, clap, tempfile, fs2 and windows-sys | Hashes, serialization, arguments, temporary files, capacity and native interfaces |
| zstd and zstd-sys | Standard Zstandard streams |
| lz4_flex | LZ4 frames |
| rusqlite and libsqlite3-sys | Optional versioned catalog export with the bundled SQLite library |
| xz2 and lzma-sys | XZ streams with bundled liblzma |
| Microsoft Edge WebView2 and Defender | Installed Windows components, detected or used locally |
| ClamAV | Optional separate installation, invoked through its CLI |
| Python benchmarking libraries | Development-only comparison harness, see benchmarks/NOTICES.md |

Reference projects discussed in RESEARCH.md are credited for their published approaches. No branding, assets or product source code from those research projects are presented as original work.
