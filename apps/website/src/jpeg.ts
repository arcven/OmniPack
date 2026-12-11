// Some WebKit builds expose JPEG codecs on the page but omit worker canvases.
async function readImage<T>(blob: Blob, signal: AbortSignal, use: (image: HTMLImageElement) => Promise<T>): Promise<T> {
  signal.throwIfAborted()
  const url = URL.createObjectURL(blob)
  const image = new Image()
  const clear = () => image.removeAttribute('src')
  signal.addEventListener('abort', clear, {once: true})
  try {
    image.src = url
    await image.decode()
    signal.throwIfAborted()
    return await use(image)
  } finally {
    clear()
    signal.removeEventListener('abort', clear)
    URL.revokeObjectURL(url)
  }
}

export async function pageJpeg(file: File, signal: AbortSignal) {
  const header = new Uint8Array(await file.slice(0, 3).arrayBuffer())
  if (header[0] !== 255 || header[1] !== 216 || header[2] !== 255) throw Error('The selected file does not contain JPEG data.')
  const { blob, width, height } = await readImage(file, signal, async image => {
    const canvas = document.createElement('canvas')
    const width = canvas.width = image.naturalWidth
    const height = canvas.height = image.naturalHeight
    try {
      const ctx = canvas.getContext('2d', {alpha: false})
      if (!ctx) throw Error('The device could not allocate the image canvas.')
      ctx.drawImage(image, 0, 0)
      const blob = await new Promise<Blob>((resolve, reject) =>
        canvas.toBlob(result => result?.type === 'image/jpeg' ? resolve(result) : reject(Error('JPEG encoding failed on this device.')), 'image/jpeg', 0.82))
      return {blob, width, height}
    } finally {
      canvas.width = canvas.height = 0
    }
  })
  await readImage(blob, signal, async image => {
    if (image.naturalWidth !== width || image.naturalHeight !== height) throw Error('JPEG dimensions changed during encoding.')
  })
  return blob.size < file.size ? blob : file
}
