# Attribution and benchmark environment

The scripts and generated fixtures in this directory are original OmniPack project files. Python, codec wheels, native compression libraries, and operating-system fonts are supplied by the local test environment. The benchmark distribution contains source scripts and measurement data only.

| Component invoked by the benchmark | Origin and license reference |
| --- | --- |
| CPython, including hashlib, gzip and lzma | [Python license and included-software notices](https://docs.python.org/3/license.html) |
| zlib through CPython | [zlib license](https://zlib.net/zlib_license.html) |
| liblzma through CPython | [XZ Utils licensing by version and component](https://tukaani.org/xz/#licensing) |
| Optional python-zstandard binding and libzstd | [Python binding license](https://github.com/indygreg/python-zstandard/blob/main/LICENSE), [Zstandard license](https://github.com/facebook/zstd/blob/dev/LICENSE) |
| Optional python-lz4 binding and liblz4 | [Python binding license](https://github.com/python-lz4/python-lz4/blob/master/LICENSE), [library license](https://github.com/lz4/lz4/blob/dev/lib/LICENSE) |

The upstream projects studied in [the research notes](../RESEARCH.md) retain their respective licenses. A cited project has no code or binaries in this benchmark solely by virtue of that citation. Review the exact package versions, vendored sources and transitive license files when distributing any compiled application. The OmniPack wordmark references operating-system fonts by name. No font files are bundled in the brand assets.
