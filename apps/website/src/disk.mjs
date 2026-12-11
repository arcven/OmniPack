import { sha256 } from '@noble/hashes/sha2.js'
import { bytesToHex } from '@noble/hashes/utils.js'

// OPFS synchronous file handles are available only inside a dedicated worker.
export async function withOutput(directory, name, write) {
  const handle = await directory.getFileHandle(name, { create: true })
  if (!handle.createSyncAccessHandle) throw Error('This browser cannot stream to local scratch storage. Try a current browser or the Windows tools.')
  const access = await handle.createSyncAccessHandle()
  try {
    access.truncate(0)
    await write((bytes, at) => {
      let offset = 0
      while (offset < bytes.length) {
        const n = access.write(bytes.subarray(offset), { at: at + offset })
        if (!n) throw Error('Unable to write temporary output. Check free storage.')
        offset += n
      }
    })
    access.flush()
  } finally {
    access.close()
  }
  return handle.getFile()
}

async function storeStream(directory, name, stream) {
  // With an opaque offline origin the browser manages Blob backing storage.
  if (!directory) return new Response(stream).blob()
  return withOutput(directory, name, async write => {
    let offset = 0
    await stream.pipeTo(new WritableStream({
      write(bytes) { write(bytes, offset); offset += bytes.length }
    }))
  })
}

export async function streamRoundTrip(file, directory, progress) {
  const started = performance.now()
  const sourceHash = sha256.create()
  const restoredHash = sha256.create()
  let originalSize = 0
  let restoredSize = 0
  const metered = file.stream().pipeThrough(new TransformStream({
    transform(chunk, controller) {
      sourceHash.update(chunk)
      originalSize += chunk.length
      progress({phase:'Compressing', done:originalSize})
      controller.enqueue(chunk)
    }
  }))
  const packed = await storeStream(directory, 'archive.gz', metered.pipeThrough(new CompressionStream('gzip')))
  progress({ phase:'Verifying restored bytes', done:0 })
  const decoded = packed.stream().pipeThrough(new DecompressionStream('gzip')).pipeThrough(new TransformStream({
      transform(bytes, controller) {
        if (restoredSize + bytes.length > file.size) throw Error('Decoded data exceeds the original size')
        controller.enqueue(bytes)
        restoredHash.update(bytes)
        restoredSize += bytes.length
        progress({phase:'Verifying restored bytes', done:restoredSize})
      }
  }))
  const restored = await storeStream(directory, 'restored', decoded)
  const originalHash = bytesToHex(sourceHash.digest())
  if (originalSize !== file.size || restoredSize !== file.size || originalHash !== bytesToHex(restoredHash.digest())) {
    throw Error('Restored contents differ from the original')
  }
  return { packed, restored, originalHash, totalMs:performance.now()-started }
}
