import { writeFile } from 'node:fs/promises'
import { cpus, arch, platform, release } from 'node:os'
import { runRoundTrip } from '../src/codec.mjs'
import { fixtures } from '../src/fixtures.mjs'

const rows = []
const repeats = 5
for (const fixture of fixtures()) {
  const file = new Blob([fixture.data])
  await runRoundTrip(file)
  const runs = []
  for (let i = 0; i < repeats; i++) runs.push(await runRoundTrip(file))
  const median = (key) => runs.map(run => run[key]).sort((a, b) => a - b)[2]
  rows.push({ name: fixture.name, original: file.size, stored: runs[0].packed.byteLength,
    sha256: runs[0].originalHash, encodeMs: median('encodeMs'), decodeMs: median('decodeMs'), totalMs: median('totalMs') })
}
const record = { codec: 'gzip', runtime: process.version, zlib: process.versions.zlib, cpu: cpus()[0].model.trim(),
  os: [platform(), release(), arch()].join(' '), repeats, rows }
await writeFile(new URL('../src/benchmark.json', import.meta.url), JSON.stringify(record, null, 2) + '\n')
console.log(JSON.stringify(record, null, 2))
