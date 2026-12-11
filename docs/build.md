# Build and publication

## Windows development

Use 64-bit Windows with stable Rust, Visual Studio C++ Build Tools with a Windows SDK, Node 22.12+ and WebView2. Open a Developer PowerShell with x64 tools. The native codec libraries compile as part of Cargo's build. [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

```powershell
cargo build --locked --release --workspace
cargo test --locked --workspace
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets
cd apps/website
npm ci
cd ../desktop
npm ci
npm run build
npm run tauri build
```

The CLI and standalone recovery utility appear in the workspace's `target/release`. The Tauri build creates a desktop executable and, on a successful NSIS build, a current-user installer under `apps/desktop/src-tauri/target/release/bundle/nsis`. WebView2 must already be present. No code signing is configured. Use the optional NTFS test procedure in [windows.md](windows.md) on a disposable fixture.

For the website, run `npm ci`, `npm test`, and `npm run build` inside `apps/website`. Run `npm run preview` to open the local lab. Deploy its `dist` directory as static assets. [Website guide](../apps/website/README.md)

## Local preview variant

The local Windows build remapped the workspace prefix in Rust and native C/C++ diagnostics before packaging. On MSVC 19.44 the native flags were `/experimental:deterministic` and `/pathmap:<absolute-workspace>=.`. Review both UTF-8 and UTF-16 strings when checking a Windows release for private build paths.

The local preview was compiled with the optional `experimental-ntfs` feature for per-file review. To reproduce that variant, pass `--features experimental-ntfs` to the CLI Cargo build and to `npm run tauri -- build`. The desktop installer bundles the desktop executable and third-party notices. The portable package also includes `omnipack.exe` and `omnirestore.exe`.

## Publish with an authorized GitHub account

The [OmniPack release](https://github.com/arcven/OmniPack/releases/tag/v0.2.1) is public. The [live browser lab](https://arcven.github.io/OmniPack/#lab) deploys from the root of `gh-pages`. This release was packaged locally and the published assets were compared with the local SHA-256 manifest.

The tagged repository stores optional GitHub Actions definitions in `docs/github-workflows/`. An account authorized to manage workflows can place them in `.github/workflows/`. The 0.2.1 source ZIP includes the same templates as the public tag. The following procedure also applies to a new repository.

1. Create an empty public repository under the account or organization that will maintain OmniPack. Use a name available there. Enable private vulnerability reporting.
2. From the local source checkout, add that repository's actual Git remote and push the main branch. Review the source and licenses before the first push. Release packages must exclude scan plans, test profiles, journals and personal paths.
3. In repository **Settings → Pages**, choose **GitHub Actions**, then run the **Website** workflow on the main branch. Use the verified URL returned by the deployment job.
4. Run **Windows verification**. Download its artifacts and independently smoke-test installation, archiving and restoration. Attach the approved packages, dependency notices and SHA-256 file to an explicitly authorized GitHub release. Branches prepare artifacts. A pushed version tag (for example `v0.2.0`) builds the portable ZIP, unsigned installer, standalone browser HTML, source ZIP and SHA-256 manifest, then publishes them as a GitHub prerelease. The Pages workflow is separately dispatched after Pages is enabled.
5. Update public download and project-source links after checking the published assets. An unsigned release should be identified as unsigned.

An ordinary install runs the program under the owner's existing permissions. No paid service, remote file processor or runtime API credential is required.
