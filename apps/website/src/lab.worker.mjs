import { MAX_INPUT, runRoundTrip } from './codec.mjs'
import { streamRoundTrip } from './disk.mjs'
import { mediaCopy,inspectMedia } from './media.mjs'

self.onmessage = async ({data:{file, mode, directory}}) => {
  let last = -Infinity
  let phase = ''
  function progress(update) {
    if (phase !== update.phase || performance.now()-last >= 100 || update.done === file.size) {
      self.postMessage({type:'progress', ...update})
      last = performance.now()
      phase = update.phase
    }
  }
  try {
    if(mode==='inspect'){self.postMessage({type:'inspected',...await inspectMedia(file)});return}
    if (mode === 'media') {
      if (/\.jpe?g$/i.test(file.name) && (typeof createImageBitmap !== 'function' || typeof OffscreenCanvas === 'undefined' ||
          typeof OffscreenCanvas.prototype.convertToBlob !== 'function')) {
        self.postMessage({type:'page-jpeg'})
        return
      }
      self.postMessage({type:'media', ...await mediaCopy(file,directory,progress)})
    } else if (directory || file.size > MAX_INPUT) {
      self.postMessage({type:'verified', ...await streamRoundTrip(file,directory,progress)})
    } else {
      const result = await runRoundTrip(file,progress)
      self.postMessage({type:'verified', packed:new Blob([result.packed],{type:'application/gzip'}),
        restored:new Blob([result.restored]), originalHash:result.originalHash,totalMs:result.totalMs})
    }
  } catch (error) {
    const message = error?.name === 'QuotaExceededError' ? 'Browser scratch storage is full. Free space or use the Windows archive tool.'
      : error instanceof Error ? error.message : 'Processing failed.'
    self.postMessage({type:'error', message})
  }
}
