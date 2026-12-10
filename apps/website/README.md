# OmniPack browser laboratory

The static website runs its gzip and SHA-256 work in a Web Worker. Open the site over HTTPS or localhost. The page can read the one file selected or dropped by its visitor. The 8 MiB limit accommodates the full-buffer hash interface. Larger native files belong in the Windows tools.

## Develop and verify

Use Node 22.12 or later and npm. From this directory:

```sh
npm ci
npm test
npm run build
npm run preview
```

Open the localhost address printed by Vite. Use the production preview for testing the restrictive Content Security Policy. The development server's automatic source reload requires additional connections that production disables. A static HTTP server can serve the generated `dist/` directly. Relative asset paths allow deploying under a GitHub Pages repository subpath.

## Local processing

To generate the independent local HTML edition, run `node scripts/offline.mjs OmniPack-Lab.html` here. It embeds its worker, script, styling and logo and uses content hashes for the page's inline script and style permissions. The same browser integration test accepts its path in `OMNIPACK_OFFLINE_HTML`.

The worker reads 64 KiB slices for compression. It limits encoded output to 8 MiB plus 64 KiB and reconstructed output to the input length, with an 8 MiB absolute ceiling. SHA-256 uses full buffers, sequentially, and requires a secure context. The output buffers are transferred from the worker and held for downloads. Browser memory also includes codec state, the selected Blob, temporary chunks and object URLs. Closing the tab or replacing the result releases its download URLs. Cancel terminates the dedicated worker. Runtime memory overhead can vary by browser.

A verified run checks equal byte length and SHA-256 across the original and the reconstructed default file contents. Both can be saved as new downloads. Embedded filesystem metadata is outside this format. The page performs no upload, network telemetry, system scan or desktop IPC. No result is persisted by the website.

## Benchmarks and calculator

`npm run bench` rebuilds `src/benchmark.json` using generated fixtures, one warm-up and five timed runs per input. Results contain system architecture, OS version, CPU model, runtime version and codec version. They contain no filenames from the host, usernames, or user files. Tests use an independent gzip decoder. The table exposes the results as CSV (filtered rows) and JSON (entire record). Recordings are measurements of the algorithm in Node on that machine. They do not predict timing on a visitor's browser.

All calculator inputs are assumptions. Stored size equals logical size times the retained fraction. The possible logical capacity equals the physical capacity divided by the retained fraction. Estimated net benefit equals modeled saved GB times avoidable cost per GB, minus the supplied compute and verification cost. All capacity inputs use decimal GB.

Implementation references: [Compression Streams](https://developer.mozilla.org/en-US/docs/Web/API/Compression_Streams_API) and [Web Crypto digest](https://developer.mozilla.org/en-US/docs/Web/API/SubtleCrypto/digest).
