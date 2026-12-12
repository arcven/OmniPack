// Run against a production build, using an isolated headless Chromium profile.
// The debugging transport uses private process pipes. Only static assets are served.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { spawn, spawnSync } from 'node:child_process'
import { createServer } from 'node:http'
import { createReadStream } from 'node:fs'
import { mkdir, mkdtemp, rm, stat, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, extname, relative, resolve, isAbsolute } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { setTimeout as sleep } from 'node:timers/promises'

const executable = process.env.CHROMIUM_EXECUTABLE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'
const root = fileURLToPath(new URL('../dist/', import.meta.url))
await stat(join(root, 'index.html'))
const types = { '.html': 'text/html', '.js': 'text/javascript', '.svg': 'image/svg+xml', '.png':'image/png', '.css': 'text/css' }
const log = []
const server = createServer(async (request, response) => {
  try {
    const path = new URL(request.url, 'http://localhost').pathname
    log.push(path)
    if (request.method !== 'GET' || !path.startsWith('/subpath/')) throw Error('Unknown path')
    const file = resolve(root, decodeURIComponent(path.slice(9)) || 'index.html')
    const sub = relative(root, file)
    if (sub.startsWith('..') || isAbsolute(sub) || !(await stat(file)).isFile()) throw Error('Unknown asset')
    response.writeHead(200, { 'Content-Type': types[extname(file)] || 'application/octet-stream' })
    createReadStream(file).on('error', () => response.destroy()).pipe(response)
  } catch {
    response.writeHead(404).end()
  }
})
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
const profile = await mkdtemp(join(process.env.OMNIPACK_TEST_TMP || tmpdir(), 'omnipack-edge-'))
const downloads = join(profile,'output')
await mkdir(downloads)
const browser = spawn(executable, ['--headless=new','--disable-gpu','--disable-extensions','--disable-background-networking',
  '--no-default-browser-check','--no-first-run','--remote-debugging-pipe','--user-data-dir=' + profile,'about:blank'],
  { stdio: ['ignore','ignore','ignore','pipe','pipe'], windowsHide: true })
const pending = new Map()
let serial = 0
let buffer = ''
let sessionId
async function command(method, params = {}, session = sessionId) {
  const id = ++serial
  return new Promise((res, rej) => {
    const timeout = setTimeout(() => { pending.delete(id); rej(Error('Timeout: ' + method)) }, 90000)
    pending.set(id, (e, result) => { clearTimeout(timeout); e ? rej(Error(e.message)) : res(result) })
    browser.stdio[3].write(JSON.stringify({ id, method, params, sessionId: session }) + '\0')
  })
}
browser.on('error', error => { for (const handle of pending.values()) handle(error); pending.clear() })
browser.stdio[4].setEncoding('utf8')
browser.stdio[4].on('data', chunk => {
  buffer += chunk
  for (let pos; (pos = buffer.indexOf('\0')) >= 0;) {
    const message = JSON.parse(buffer.slice(0, pos))
    buffer = buffer.slice(pos + 1)
    if (pending.has(message.id)) {
      pending.get(message.id)(message.error, message.result)
      pending.delete(message.id)
    }
  }
})
async function evaluate(expression) {
  const out = await command('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
  if (out.exceptionDetails) throw Error(out.exceptionDetails.exception?.description || out.exceptionDetails.text)
  return out.result.value
}
async function wait(expression) {
  for (let i = 0; i < 600; i++) {
    if (await evaluate('(async()=>Boolean(await ('+expression+')))()')) return
    await sleep(125)
  }
  throw Error('Missing expected state: ' + expression + ' (' + await evaluate('document.body.innerText.slice(-900)') + ')')
}
const click = label => evaluate("Array.from(document.querySelectorAll('button')).find(e=>e.textContent===" + JSON.stringify(label) + ").click()")
async function save(selector, name) {
  await evaluate('document.querySelector('+JSON.stringify(selector)+').click()')
  const path=join(downloads,name)
  for(let i=0;i<300;i++) {
    try {if((await stat(path)).isFile()) return path} catch {}
    await sleep(100)
  }
  throw Error('Download did not finish: '+name)
}
try {
  const { targetId } = await command('Target.createTarget', { url: 'about:blank' })
  sessionId = (await command('Target.attachToTarget', { targetId, flatten: true })).sessionId
  await command('Page.setDownloadBehavior',{behavior:'allow',downloadPath:downloads})
  await command('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false })
  const base = process.env.OMNIPACK_OFFLINE_HTML
    ? pathToFileURL(resolve(process.env.OMNIPACK_OFFLINE_HTML)).href
    : 'http://127.0.0.1:' + server.address().port + '/subpath/'
  await command('Page.navigate', { url: base })
  await wait("document.querySelector('#lab h2') !== null")
  assert.equal(await evaluate("document.querySelector('#lab .primary').disabled"), true)
  assert.equal(log.filter(x => x.includes('lab.worker')).length, 0)
  if (process.env.OMNIPACK_SITE_SCREENSHOT) {
    const screenshot = await command('Page.captureScreenshot', { format: 'png' })
    await writeFile(process.env.OMNIPACK_SITE_SCREENSHOT, Buffer.from(screenshot.data,'base64'))
  }
  await click('Use a sample')
  await wait("document.querySelector('.drop strong').textContent === 'events.ndjson'")
  await click('Compress & verify')
  await wait("Array.from(document.querySelectorAll('a[download]')).some(a=>a.download.endsWith('.gz'))")
  assert.equal(await evaluate("document.querySelector('.result code').textContent"), '0f6c6d2fa84d077cae2bb56a95ab50806c6ea1dc20567ce377751edc19e10cbf')
  assert.equal(await evaluate("document.querySelector('.result a[download]').download"), 'events.ndjson.gz')
  assert.equal(await evaluate("document.querySelector('.result a.text-button[download]').download"), 'events.ndjson')
  await evaluate("document.querySelector('select').value='Seeded noise';document.querySelector('select').dispatchEvent(new Event('change',{bubbles:true}))")
  assert.equal(await evaluate("document.querySelectorAll('tbody tr').length"),1)
  // Replacing the selection clears prior URLs. Large jobs stream through temporary storage.
  const drop = (bytes, name) => evaluate("(()=>{const d=new DataTransfer();d.items.add(new File([new Uint8Array(" + bytes + ")]," + JSON.stringify(name) + "));document.querySelector('.drop').dispatchEvent(new DragEvent('drop',{dataTransfer:d,bubbles:true}));})()")
  await drop(Number(process.env.OMNIPACK_LARGE_WEB_TEST_BYTES || 33554439), 'large.bin')
  assert.equal(await evaluate("document.querySelector('.result a[download]')===null"),true)
  await click('Compress & verify')
  await wait("document.querySelector('.result code') || document.querySelector('[role=alert]')")
  assert.equal(await evaluate("document.querySelector('[role=alert]')?.textContent || ''"),'')
  const length = Number(process.env.OMNIPACK_LARGE_WEB_TEST_BYTES || 33554439)
  const digest = createHash('sha256')
  const block = Buffer.alloc(1048576)
  for(let pos=0;pos<length;pos+=block.length) digest.update(block.subarray(0,Math.min(block.length,length-pos)))
  const expected=digest.digest('hex')
  assert.equal(await evaluate("document.querySelector('.result code').textContent"),expected)
  const restoredPath=await save('.result a.text-button[download]', 'large.bin')
  const restoredHash=createHash('sha256')
  for await(const bytes of createReadStream(restoredPath)) restoredHash.update(bytes)
  assert.equal(restoredHash.digest('hex'),expected)
  await click('Clear result')
  if (!process.env.OMNIPACK_OFFLINE_HTML) await wait("(async()=>{const root=await navigator.storage.getDirectory();const dir=await root.getDirectoryHandle('omnipack-compression-v2');for await(const key of dir.keys())return false;return true})()")
  await evaluate(`(async()=>{const c=document.createElement('canvas');c.width=320;c.height=240;
    const ctx=c.getContext('2d');const img=ctx.createImageData(c.width,c.height);
    for(let i=0;i<img.data.length;i+=4){img.data[i]=i%251;img.data[i+1]=i%137;img.data[i+2]=i%89;img.data[i+3]=255}
    ctx.putImageData(img,0,0);const blob=await new Promise(ok=>c.toBlob(ok,'image/jpeg',1));const d=new DataTransfer();
    d.items.add(new File([blob],'holiday.JPG',{type:'image/jpeg'}));document.querySelector('.drop').dispatchEvent(new DragEvent('drop',{dataTransfer:d,bubbles:true}))})()`)
  await click('Create same-format copy')
  await wait("document.querySelector('.result a[download]') || document.querySelector('[role=alert]')")
  assert.equal(await evaluate("document.querySelector('.result a[download]')?.download"),'holiday.JPG')
  assert.equal(await evaluate("document.querySelector('.result a[download]').textContent"),'Save smaller copy')
  const png=join(profile,'source.png')
  const generated=spawnSync('ffmpeg',['-v','error','-f','lavfi','-i','testsrc2=duration=1:size=240x160','-frames:v','1','-pix_fmt','rgb24','-compression_level','0',png])
  if(generated.status===0){
    const doc=await command('DOM.getDocument')
    const {nodeId}=await command('DOM.querySelector',{nodeId:doc.root.nodeId,selector:'input[type=file]'})
    await command('DOM.setFileInputFiles',{nodeId,files:[png]})
    await wait("document.querySelector('.drop strong').textContent==='source.png'")
    await click('Create same-format copy')
    await wait("document.querySelector('.result a[download]') || document.querySelector('[role=alert]')")
    assert.equal(await evaluate("document.querySelector('[role=alert]')?.textContent || ''"),'')
    assert.equal(await evaluate("document.querySelector('.result a[download]').textContent"),'Save smaller copy')
    const optimized=await save('.result a[download]', 'source.png')
    const pixels=path=>{
      const frame=spawnSync('ffmpeg',['-v','error','-i',path,'-pix_fmt','rgba','-f','rawvideo','-'])
      assert.equal(frame.status,0)
      assert.equal(frame.stdout.length,240*160*4)
      return frame.stdout
    }
    assert.deepEqual(pixels(optimized),pixels(png))
    console.log('Verified identical RGBA pixels with an independent PNG decoder.')
  }else if(generated.error?.code!=='ENOENT')throw Error(String(generated.stderr))
  for (const extension of ['webm','mp4','mov']) {
    const path=fileURLToPath(new URL('./fixtures/chart.'+extension,import.meta.url))
    const doc=await command('DOM.getDocument')
    const {nodeId}=await command('DOM.querySelector',{nodeId:doc.root.nodeId,selector:'input[type=file]'})
    await command('DOM.setFileInputFiles',{nodeId,files:[path]})
    await wait("document.querySelector('.drop strong').textContent==='chart."+extension+"'")
    await click('Inspect media tracks')
    await wait("document.querySelector('.result li') || document.querySelector('[role=alert]')")
    assert.equal(await evaluate("document.querySelector('[role=alert]')?.textContent || ''"),'')
    const trackInfo=await evaluate("document.querySelector('.result').textContent")
    assert.match(trackInfo,/Video .*×/)
    assert.match(trackInfo,/Audio .*channels .*Hz/)
    await click('Create same-format copy')
    await wait("document.querySelector('.result a[download]') || document.querySelector('[role=alert]')")
    const error=await evaluate("document.querySelector('[role=alert]')?.textContent || ''")
    if (error && extension!=='webm' && /cannot encode|unavailable/.test(error)) {console.log(extension+' encoder unavailable on this browser: '+error);continue}
    assert.equal(error,'',extension)
    assert.equal(await evaluate("document.querySelector('.result a[download]').download"),'chart.'+extension)
    assert.equal(await evaluate("document.querySelector('.result a[download]').textContent"),'Save smaller copy')
    const saved=await save('.result a[download]', 'chart.'+extension)
    const decoded=spawnSync('ffmpeg',['-v','error','-xerror','-nostdin','-i',saved,'-map','0:v','-map','0:a','-f','null','-'],{encoding:'utf8',windowsHide:true})
    if(decoded.error?.code!=='ENOENT') assert.equal(decoded.status,0,decoded.stderr)
    console.log(extension+' same-format conversion passed.')
  }
  await drop(8388608, 'boundary.bin')
  await click('Compress & verify')
  await click('Cancel')
  await wait("document.querySelector('.result [role=status]').textContent==='Cancelled'")
  await drop(0, 'empty.dat')
  await click('Compress & verify')
  await wait("document.querySelector('.result .readout')?.textContent.includes('Output grew by')")
  assert.equal(await evaluate("document.querySelector('.result code').textContent"),'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855')
  await command('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true })
  assert.equal(await evaluate("document.documentElement.scrollWidth<=375"),true)
  assert.equal(await evaluate(`Array.from(document.links).filter(a=>a.getAttribute('href')?.startsWith('#')).every(a=>document.querySelector(a.hash)!==null)`),true)
  if (process.env.OMNIPACK_OFFLINE_HTML) assert.deepEqual(log, [])
  console.log('Browser checks passed: repository subpath, lazy worker, sample, hash, downloads, disk streaming, same-format media, cancel, expansion, filter, mobile and anchor targets.')
} finally {
  // Browser.close must target the browser, outside the page's session.
  sessionId = undefined
  try { await command('Browser.close') } catch { browser.kill() }
  server.closeAllConnections()
  await new Promise(resolve => server.close(resolve))
  if (browser.exitCode === null && browser.signalCode === null) {
    await Promise.race([new Promise(resolve => browser.once('exit', resolve)), sleep(8000)])
  }
  try {
    await rm(profile, { recursive: true, force: true, maxRetries: 8, retryDelay: 300 })
  } catch (error) {
    console.warn('Browser still holds its isolated temporary profile:', error.code)
  }
}
