"""Synthetic, non-personal corpus. No filesystem access or random seed required."""

import hashlib
import zlib


def corpus():
    """One MiB per raw fixture. Pre-compressed fixture retains its real length."""
    size = 1024 * 1024
    rows = bytearray()
    index = 0
    while len(rows) < size:
        rows.extend(
            f'{{"sample":{index},"channel":{index % 17},"state":"queued","bytes":{index % 5937}}}\n'
            .encode("ascii")
        )
        index += 1
    records = bytes(rows[:size])
    noise = hashlib.shake_256(b"OmniPack/OmniBench/v1/noise").digest(size)
    return {
        "records.jsonl": records,
        "zero-filled.bin": bytes(size),
        "uniform.bin": noise,
        "half-mixed.bin": records[: size // 2] + noise[size // 2 :],
        "precompressed.zlib": zlib.compress(records, 9),
        # A counterexample: all three probe windows land in the same data type.
        "misleading-windows.bin": b"".join(
            [bytes(16384), noise[16384:516096], bytes(16384),
             noise[532480:-16384], bytes(16384)]
        ),
    }
