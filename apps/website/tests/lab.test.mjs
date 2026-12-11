import test from 'node:test'
import assert from 'node:assert/strict'
import { gunzipSync } from 'node:zlib'
import { createHash } from 'node:crypto'
import { decode, runRoundTrip, MAX_INPUT } from '../src/codec.mjs'
import { fixtures } from '../src/fixtures.mjs'
import { economics } from '../src/economics.mjs'

for (const { name, data } of [{ name: 'Empty', data: new Uint8Array() }, ...fixtures()]) {
  test(name + ' restores byte for byte in this and an independent decoder', async () => {
    const updates = []
    const result = await runRoundTrip(new Blob([data]), update => updates.push(update))
    assert.deepEqual(result.restored, data)
    assert.deepEqual(new Uint8Array(gunzipSync(result.packed)), data)
    assert.equal(result.originalHash, createHash('sha256').update(data).digest('hex'))
    assert.ok(updates.some(update => update.phase === 'Compressing' && update.done === data.length))
    if (name === 'Seeded noise' || name === 'Empty') assert.ok(result.packed.byteLength > data.length)
  })
}
test('damaged or truncated gzip, excess expansion and incorrect expected length reject', async () => {
  const { packed } = await runRoundTrip(new Blob(['a'.repeat(32768)]))
  await assert.rejects(decode(packed, 32), /limit/)
  await assert.rejects(decode(packed, 32769), /length/)
  await assert.rejects(decode(packed.slice(0, -3), 32768))
  packed[0] ^= 0xff
  await assert.rejects(decode(packed, 32768))
})
test('small-buffer fast path enforces its own 8 MiB boundary', async () => {
  const data = new Uint8Array(MAX_INPUT)
  assert.equal((await runRoundTrip(new Blob([data]))).restored.length, MAX_INPUT)
  await assert.rejects(runRoundTrip(new Blob([data, 'x'])), /8 MiB/)
  await assert.rejects(runRoundTrip({}), /8 MiB/)
})
test('economics computes capacity, cost, and shortfall from editable assumptions', () => {
  assert.deepEqual(economics(1000, 1200, 25, 0.12, 4), {
    stored: 900, saved: 300, logicalCapacity: 1000 / 0.75, remaining: 100, gross: 36, net: 32 })
  assert.equal(economics(5, 10, 0, 1, 0).remaining, -5)
  for (const invalid of [-1, 100, NaN, Infinity]) assert.equal(economics(10, 2, invalid, 5, 0), null)
})
