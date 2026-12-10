import { runRoundTrip } from './codec.mjs'

self.onmessage = async ({ data: file }) => {
  try {
    const result = await runRoundTrip(file, update => self.postMessage({ type: 'progress', ...update }))
    self.postMessage({ type: 'verified', ...result }, [result.packed.buffer, result.restored.buffer])
  } catch (error) {
    self.postMessage({ type: 'error', message: error instanceof Error ? error.message : 'Compression failed' })
  }
}
