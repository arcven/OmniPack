export const MAX_INPUT = 8 * 1024 * 1024
export const MAX_PACKED = MAX_INPUT + 64 * 1024
export const CHUNK = 64 * 1024

export async function hashBytes(bytes) {
  const digest = await crypto.subtle.digest('SHA-256', bytes)
  return Array.from(new Uint8Array(digest), byte => byte.toString(16).padStart(2, '0')).join('')
}

// Check the output limit before retaining each decoded chunk, including when
// the gzip decoder emits much more data than the encoded input contains.
export async function collectBounded(stream, limit) {
  const reader = stream.getReader()
  const chunks = []
  let total = 0
  try {
    while (true) {
      const { value, done } = await reader.read()
      if (done) break
      if (total + value.byteLength > limit) {
        await reader.cancel('Output exceeded the byte limit')
        throw new Error('Output exceeded the byte limit')
      }
      chunks.push(value)
      total += value.byteLength
    }
  } finally {
    reader.releaseLock()
  }
  const output = new Uint8Array(total)
  let pos = 0
  for (const part of chunks) {
    output.set(part, pos)
    pos += part.byteLength
  }
  return output
}

export function encode(file, progress = () => {}) {
  let pos = 0
  const source = new ReadableStream({
    async pull(controller) {
      if (pos === file.size) {
        controller.close()
        return
      }
      const chunk = await file.slice(pos, pos + CHUNK).arrayBuffer()
      if (!chunk.byteLength) throw new Error('Unexpected end of input')
      pos += chunk.byteLength
      controller.enqueue(new Uint8Array(chunk))
      progress(pos)
    }
  })
  return collectBounded(source.pipeThrough(new CompressionStream('gzip')), MAX_PACKED)
}

export async function decode(packed, expectedSize) {
  if (!Number.isSafeInteger(expectedSize) || expectedSize < 0 || expectedSize > MAX_INPUT || packed.byteLength > MAX_PACKED) {
    throw new RangeError('File exceeds the lab limit')
  }
  const stream = new Blob([packed]).stream().pipeThrough(new DecompressionStream('gzip'))
  const restored = await collectBounded(stream, expectedSize)
  if (restored.byteLength !== expectedSize) throw new Error('Restored length differs from the original')
  return restored
}

export async function runRoundTrip(file, onProgress = () => {}) {
  if (!(file instanceof Blob) || file.size > MAX_INPUT) throw new RangeError('Choose one file of 8 MiB or less')
  const started = performance.now()
  onProgress({ phase: 'Hashing original', done: 0 })
  const originalHash = await hashBytes(await file.arrayBuffer())
  onProgress({ phase: 'Compressing', done: 0 })
  const encodeStart = performance.now()
  const packed = await encode(file, done => onProgress({ phase: 'Compressing', done }))
  const encodeMs = performance.now() - encodeStart
  onProgress({ phase: 'Reconstructing', done: file.size })
  const decodeStart = performance.now()
  const restored = await decode(packed, file.size)
  const decodeMs = performance.now() - decodeStart
  onProgress({ phase: 'Checking SHA-256', done: file.size })
  const restoredHash = await hashBytes(restored)
  if (restoredHash !== originalHash) throw new Error('Reconstructed SHA-256 differs from the original')
  return { packed, restored, originalHash, encodeMs, decodeMs, totalMs: performance.now() - started }
}
