# OmniPack browser laboratory

The static website runs its gzip and SHA-256 work in a Web Worker. Open the site over HTTPS or localhost. The page can read the one file selected or dropped by its visitor. Small jobs use Web Crypto. Large jobs use streamed hashing and browser-local storage. Selecting media also offers a same-format re-encode.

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

For exact archives, jobs up to 8 MiB use bounded arrays as a fast path. Larger jobs incrementally hash, compress and decode the entire input. A hosted page can use origin-private temporary files for compressed and restored data. Other contexts use browser-managed Blob storage. The restored stream must match both the input length and SHA-256. The restored download uses the original filename and extension.

Same-format mode supports JPEG, MP4, MOV and WebM and explicitly discloses re-encoding and possible quality and metadata changes. JPEG uses the browser’s image decoder and encoder at original displayed dimensions. Mediabunny and WebCodecs handle supported single-video-track files. Re-encoded videos retain the container and are checked for recognized track counts, displayed dimensions, duration and a decodable first frame. A size comparison selects the smaller output. Device codecs, available working memory, browser quotas and filesystem limits apply.

Cancelling stops the worker. Starting a new job or clearing the result releases its object URLs and temporary directory. A hard shutdown can leave temporary browser files. On compatible hosted origins, future sessions remove abandoned job directories older than seven days. Browsers can also clear site storage through settings.

## Benchmarks and calculator

`npm run bench` rebuilds `src/benchmark.json` using generated fixtures, one warm-up and five timed runs per input. Results contain system architecture, OS version, CPU model, runtime version and codec version. They contain no filenames from the host, usernames, or user files. Tests use an independent gzip decoder. The table exposes the results as CSV (filtered rows) and JSON (entire record). Recordings are measurements of the algorithm in Node on that machine. They do not predict timing on a visitor's browser.

All calculator inputs are assumptions. Stored size equals logical size times the retained fraction. The possible logical capacity equals the physical capacity divided by the retained fraction. Estimated net benefit equals modeled saved GB times avoidable cost per GB, minus the supplied compute and verification cost. All capacity inputs use decimal GB.

Implementation references: [Compression Streams](https://developer.mozilla.org/en-US/docs/Web/API/Compression_Streams_API) and [Web Crypto digest](https://developer.mozilla.org/en-US/docs/Web/API/SubtleCrypto/digest).
