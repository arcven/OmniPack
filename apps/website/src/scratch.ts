const folder = 'omnipack-compression-v2'
const week = 7 * 24 * 60 * 60 * 1000

export async function prepareScratch() {
  const root = await navigator.storage.getDirectory()
  const scope = await root.getDirectoryHandle(folder, {create:true})
  const name = Date.now() + '-' + crypto.randomUUID()
  type IterableDirectory = FileSystemDirectoryHandle & { keys(): AsyncIterable<string> }
  // A hard shutdown can leave temporary files behind. Restrict cleanup to old
  // directories created by this app; an active tab holds its own Web Lock.
  if (navigator.locks) {
    for await (const key of (scope as IterableDirectory).keys()) {
      if (/^\d+-[a-f\d-]{36}$/.test(key) && Number(key.split('-')[0]) < Date.now()-week) {
        await navigator.locks.request(folder+key, {ifAvailable:true}, async lock => {
          if (lock) await scope.removeEntry(key,{recursive:true}).catch(()=>{})
        })
      }
    }
  }
  let releaseLock: (() => void) | undefined
  if (navigator.locks) {
    await new Promise<void>((resolve, reject) => {
      navigator.locks.request(folder+name, () => new Promise<void>(release => {
        releaseLock = release
        resolve()
      })).catch(reject)
    })
  }
  let dir: FileSystemDirectoryHandle
  try { dir = await scope.getDirectoryHandle(name,{create:true}) }
  catch (error) { releaseLock?.(); throw error }
  return { dir, async dispose() {
    try {
      for (let i=0; i<4; i++) {
        try { await scope.removeEntry(name,{recursive:true}); break }
        catch { await new Promise(done=>setTimeout(done,150*(i+1))) }
      }
    } finally { releaseLock?.() }
  }}
}
