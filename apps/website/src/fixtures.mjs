const text = new TextEncoder()

function noise(count) {
  let value = 0x6d2b79f5
  return Uint8Array.from({ length: count }, () => {
    value ^= value << 13
    value ^= value >>> 17
    value ^= value << 5
    return value >>> 24
  })
}

export function fixtures() {
  const events = Array.from({ length: 4096 }, (_, index) =>
    JSON.stringify({ seq: index, worker: index % 16, event: 'file_verified', result: 'ok' })).join('\n')
  const binary = noise(131072)
  const mixed = new Uint8Array(binary.length * 2)
  mixed.set(binary, binary.length)
  return [
    { name: 'Structured logs', file: 'events.ndjson', data: text.encode(events) },
    { name: 'Mixed binary', file: 'mixed.bin', data: mixed },
    { name: 'Seeded noise', file: 'noise.bin', data: binary }
  ]
}
