import { sha256 } from '@noble/hashes/sha2.js'
import { bytesToHex } from '@noble/hashes/utils.js'

export type ChosenHandle = FileSystemFileHandle & {
  requestPermission?(options: {mode:'readwrite'}): Promise<PermissionState>
}
export type PickerWindow = Window & {
  showOpenFilePicker?(options: {multiple:false}): Promise<ChosenHandle[]>
  showDirectoryPicker?(options: {mode:'readwrite', startIn?: FileSystemHandle}): Promise<FileSystemDirectoryHandle>
}

export async function hashFile(blob: Blob) {
  const hash = sha256.create()
  await blob.stream().pipeTo(new WritableStream<Uint8Array>({
    write(part) { hash.update(part) }
  }))
  return bytesToHex(hash.digest())
}

async function unchanged(handle: ChosenHandle, source: File, digest: string) {
  const file = await handle.getFile()
  if (file.size !== source.size || file.lastModified !== source.lastModified || await hashFile(file) !== digest) {
    throw Error('The original file changed. Choose it again to review a new result.')
  }
}

async function writeChecked(handle: FileSystemFileHandle, blob: Blob, beforeCommit: () => Promise<void>) {
  const stream = await handle.createWritable({mode:'exclusive'} as FileSystemCreateWritableOptions)
  try {
    await stream.write(blob)
    await beforeCommit()
    await stream.close()
  } catch (error) {
    await stream.abort().catch(()=>{})
    throw error
  }
}

// Request OS permission from the confirmation click, before awaiting other work.
export async function replaceMedia(handle: ChosenHandle, source: File, digest: string, output: Blob) {
  if (output.size >= source.size || !/\.(jpe?g|png|mp4|mov|webm)$/i.test(source.name)) throw Error('No smaller same-format copy is available.')
  if (handle.requestPermission && await handle.requestPermission({mode:'readwrite'}) !== 'granted') {
    throw Error('Write permission was declined. You can still save a copy.')
  }
  await unchanged(handle, source, digest)
  const expected = await hashFile(output)
  await writeChecked(handle, output, () => unchanged(handle, source, digest))
  const written = await handle.getFile()
  if (written.size !== output.size || await hashFile(written) !== expected) {
    throw Error('The write finished, but the file on disk could not be verified. The prepared copy is available to download.')
  }
}

// This path is available only after the user confirms the two filenames and
// grants access to the source folder. An existing sibling archive is preserved.
export async function replaceWithGzip(directory: FileSystemDirectoryHandle, handle: ChosenHandle, source: File, digest: string, output: Blob) {
  if (output.size >= source.size) throw Error('The archive would not save space.')
  const name = source.name + '.gz'
  async function confirmSource() {
    const entry = await directory.getFileHandle(source.name)
    if (!await entry.isSameEntry(handle)) throw Error('Choose the folder containing the original file.')
    await unchanged(handle, source, digest)
    return entry
  }
  await confirmSource()
  try {
    await directory.getFileHandle(name)
    throw Error(name + ' already exists. The original was kept.')
  } catch (error) {
    if (!(error instanceof DOMException && error.name === 'NotFoundError')) throw error
  }
  const archive = await directory.getFileHandle(name, {create:true})
  async function requireEmpty() {
    if ((await archive.getFile()).size !== 0) throw Error('The archive destination changed. The original was kept.')
  }
  await requireEmpty()
  await writeChecked(archive, output, requireEmpty)
  try {
    const saved = await archive.getFile()
    if (saved.size !== output.size) throw Error('Archive size changed.')
    const hash = sha256.create()
    let count = 0
    await saved.stream().pipeThrough(new DecompressionStream('gzip')).pipeTo(new WritableStream({
      write(bytes) {
        count += bytes.length
        if (count > source.size) throw Error('Unexpected archive expansion.')
        hash.update(bytes)
      }
    }))
    if (count !== source.size || bytesToHex(hash.digest()) !== digest) throw Error('Archive recovery verification failed.')
    const entry = await confirmSource()
    const current = await directory.getFileHandle(name)
    const checked = await current.getFile()
    if (!await archive.isSameEntry(current) || checked.size !== saved.size || checked.lastModified !== saved.lastModified) {
      throw Error('The saved archive changed.')
    }
    // Prefer deletion through the checked handle. The folder fallback is for
    // browsers that only implement directory-scoped removal.
    const removable = entry as ChosenHandle & { remove?: () => Promise<void> }
    if (removable.remove) {
      try { await removable.remove(); return }
      catch (error) {
        if (!(error instanceof DOMException && error.name === 'NotSupportedError')) throw error
        await confirmSource()
      }
    }
    await directory.removeEntry(source.name)
  } catch (error) {
    throw Error('Archive written as '+name+'. Original removal did not complete. '+(error instanceof Error ? error.message : 'Review both files.'))
  }
}
