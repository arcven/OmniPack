# Can a sample choose a better compressor?

The question is whether choosing a codec per file can reduce both the bytes stored and the time spent across a mixed consumer workload while preserving exact recovery. This first experiment isolates one mechanism: choosing the smallest encoding of three short windows. The [benchmark](BENCHMARKS.md) reports a single-host Python reference run. The measurements apply to that implementation and corpus.

## Hypotheses

1. Copying uniform high-entropy input may avoid the time and expansion of encoding it.
2. Compressors suited to different data may make a per-file policy smaller than a fixed fast codec on a mixture of records, repeated bytes and noise.
3. Repeated sample encodings cost time. A sample selector may lose to a single fast compressor even when it produces a smaller output.
4. Heterogeneous files can contain probe windows that systematically overstate the achievable savings.

## Experiment

The generator constructs six public synthetic byte streams from fixed rules. Each fixture is held in memory. Each method performs an encode, decode, and SHA-256 check of the reconstructed bytes against the digest computed before timing. A store method performs real memory copies. The adaptive reference tries every available codec on a sample made from the beginning, midpoint and end, selects the smallest output, and falls back to store when sampled reduction is under or equal to 3%. Codec setup, file I/O, permission checks, security scanning, metadata recovery, archive manifests and filesystem allocation are outside the experiment. [Harness](benchmarks/run.py) · [Fixture definitions](benchmarks/fixtures.py)

## Existing approaches

| Question | Design implication and upstream context |
| --- | --- |
| Which codec? | LZ4 and Zstandard expose different throughput and ratio choices. XZ makes a stronger-compression candidate. Actual selection depends on measured data and machine costs. [LZ4](https://github.com/lz4/lz4) · [Zstandard](https://github.com/facebook/zstd) · [XZ Utils](https://tukaani.org/xz/) |
| Is the file structure known? | OpenZL supports structure-aware compression pipelines. ZipNN targets data in AI pipelines. Any future model adapter needs bit-exact validation across supported tensor types, headers and metadata. [OpenZL](https://openzl.org/) · [ZipNN](https://github.com/zipnn/zipnn) |
| Can the file stay on its original path? | CompactGUI demonstrates Windows-native compression. DwarFS offers a different access model through a read-only filesystem image. These need separate allocation and access-latency experiments. [CompactGUI](https://github.com/IridiumIO/CompactGUI) · [DwarFS](https://github.com/mhx/dwarfs) |
| Is the redundancy between files or snapshots? | BorgBackup and Xet reuse content chunks. Exact duplicate detection in Czkawka illustrates another type of opportunity. Test shared content and hard links separately before estimating physical savings. [BorgBackup](https://github.com/borgbackup/borg) · [Xet](https://github.com/huggingface/xet-core) · [Czkawka](https://github.com/qarmin/czkawka) |
| What does lossless mean for this workflow? | Leanify and FileOptimizer optimize encoded formats. With byte-exact archival recovery, any representation change needs a path back to the original byte stream. [Leanify](https://github.com/JayXon/Leanify) · [FileOptimizer](https://nikkhokkho.sourceforge.io/?page=FileOptimizer) |
| Does a finding permit a file change? | BleachBit provides cleanup rules, and ClamAV provides malware scanning. The user must be able to distinguish a cleanup suggestion, a detection, a failed scan and an approved operation. [BleachBit](https://github.com/bleachbit/bleachbit) · [ClamAV](https://github.com/Cisco-Talos/clamav) |

## Limitations and next experiment

On this corpus, the size-only reference selector saved an additional 19,085 bytes compared with fixed Zstandard, at a cost of roughly 4.98 additional seconds across the per-file medians. Fixed LZ4 compressed and verified the corpus in 0.189 s and stored 256,595 more bytes than that selector. Sample selection therefore did not improve both size and time against either of these fixed alternatives in this run. [Reference comparison](BENCHMARKS.md)

The native planner uses a time penalty and a different codec set. Its five-file estimated runtime was 0.133 s against a 0.314 s observed batch. A comparison between that policy and fixed strategies needs repeated end-to-end batches with the same I/O and verification pipeline. [Native results](benchmarks/results/windows-reference/native.json)

Six generated fixtures do not capture the distribution, sizes or access patterns of a real home computer. Fixed-size windows are predictable. The misleading-windows fixture deliberately places zero bytes under each probe and noise between them. A robust estimate should expose sample coverage and uncertainty, then compare estimates to verified results. Full-size files should be tested even when a sample suggests skipping them.

A follow-up should first choose a workload and a time budget before measuring outcomes. Use opt-in, legally redistributable samples, blinded holdout files, executable versions and repeats on multiple machines. Compare fixed codec settings, size-only sampling, and a policy that charges a measured time cost. Report both false positives and missed savings. Measure end-to-end verification, temporary space, power profiles, cold reads, allocated bytes and recovery from interruptions. Independently reproduce the experiment before using it for a performance promise.
