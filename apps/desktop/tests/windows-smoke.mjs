// Exercise the packaged Tauri window and a native folder picker on synthetic data.
import assert from 'node:assert/strict'
import {spawn, execFile} from 'node:child_process'
import {promisify} from 'node:util'
import {createServer} from 'node:net'
import {mkdtemp, mkdir, writeFile, rm} from 'node:fs/promises'
import {resolve, join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {setTimeout as sleep} from 'node:timers/promises'

const run=promisify(execFile)
const executable=resolve(process.argv[2])
const testing=await mkdtemp(join(resolve(process.env.OMNIPACK_TEST_DIR || '.'),'omnipack-gui-'))
const input=join(testing,'records')
await mkdir(input)
await Promise.all([
  writeFile(join(input,'readings.csv'),'time,temperature,humidity\n'.repeat(60000)),
  writeFile(join(input,'sensor-notes.txt'),'Local measurement reference.\n'.repeat(6000)),
  writeFile(join(input,'copy-one.md'),'A repeated note.\n'.repeat(3000)),
  writeFile(join(input,'copy-two.md'),'A repeated note.\n'.repeat(3000)),
  writeFile(join(input,'settings.json'),'{"unit":"celsius"}'),
])
const listener=createServer()
await new Promise(done=>listener.listen(0,'127.0.0.1',done))
const port=listener.address().port
await new Promise(done=>listener.close(done))
const app=spawn(executable,[],{windowsHide:true,env:{...process.env,
  WEBVIEW2_USER_DATA_FOLDER:join(testing,'webview'),
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-address=127.0.0.1 --remote-debugging-port='+port}})
let ws
try{
  let target
  for(let n=0;n<180;n++){
    if(app.exitCode!==null)throw Error('Desktop exited: '+app.exitCode)
    try{const pages=await (await fetch('http://127.0.0.1:'+port+'/json/list')).json();target=pages.find(p=>p.type==='page'&&p.url.includes('tauri.localhost'))}catch{}
    if(target)break
    await sleep(350)
  }
  assert.ok(target,'The local packaged window did not load')
  ws=new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((done,fail)=>{ws.onopen=done;ws.onerror=fail})
  let serial=0;const waiting=new Map()
  ws.onmessage=e=>{const m=JSON.parse(e.data);if(waiting.has(m.id)){waiting.get(m.id)(m);waiting.delete(m.id)}}
  const command=(method,params={})=>new Promise((done,fail)=>{const id=++serial;const timer=setTimeout(()=>fail(Error(method+' timed out')),20000);waiting.set(id,m=>{clearTimeout(timer);m.error?fail(Error(m.error.message)):done(m.result)});ws.send(JSON.stringify({id,method,params}))})
  async function evalJs(expression){const v=await command('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true});if(v.exceptionDetails)throw Error(v.exceptionDetails.exception?.description||v.exceptionDetails.text);return v.result.value}
  async function until(test){for(let i=0;i<160;i++){if(await evalJs(test))return;await sleep(175)}throw Error('Missing expected app state: '+test)}
  const click=label=>evalJs('Array.from(document.querySelectorAll("button")).find(b=>b.textContent.trim()==='+JSON.stringify(label)+').click()')
  const choose=async path=>{
    await run('python',[fileURLToPath(new URL('./choose.py',import.meta.url)),String(app.pid),path],{windowsHide:true,timeout:40000})
    await until('document.querySelector(".scopeDialog code")!==null')
    if(await evalJs('document.querySelector(".scopeDialog code").textContent')!==path){
      await click('Cancel selection');throw Error('Picker did not return the isolated fixture. Selection cancelled.')
    }
    await click('Confirm selected folder')
  }
  await until('document.querySelector("h1")?.textContent==="Overview"')
  await until('document.querySelectorAll(".drive").length>0')
  await click('Analyze a folder')
  await choose(input)
  await until('document.querySelector("h1")?.textContent==="Storage Analyzer" && document.querySelectorAll("tbody tr").length===5')
  assert.equal(await evalJs('document.querySelector(".metric strong").textContent'),'5')
  if(process.env.OMNIPACK_DESKTOP_SCREENSHOT){
    const snap=await command('Page.captureScreenshot',{format:'png'})
    await writeFile(process.env.OMNIPACK_DESKTOP_SCREENSHOT,Buffer.from(snap.data,'base64'))
  }
  await click('Duplicate Files');await click('Find exact duplicate groups')
  await until('document.body.innerText.includes("1 matching groups")')
  await click('Optimization Plans');await click('Build archive plan')
  await until('document.querySelector(".approval")!==null')
  assert.equal(await evalJs('Array.from(document.querySelectorAll("button")).find(b=>b.textContent==="Choose destination and run").disabled'),true)
  const out=join(testing,'verified-archives');await mkdir(out)
  await evalJs('document.querySelector(".approval input").click()')
  await click('Choose destination and run');await choose(out)
  await until('document.querySelector(".result pre")?.textContent.includes("actual_reclaimed_bytes")')
  const batch=JSON.parse(await evalJs('document.querySelector(".result pre").textContent'))
  assert.equal(batch.verified,2);assert.equal(batch.failed,0)
  await click('Compression')
  const frame = 'document.querySelector("iframe").contentDocument'
  await until('Boolean('+frame+'?.querySelector("#lab h2"))')
  await evalJs('Array.from('+frame+'.querySelectorAll("button")).find(b=>b.textContent==="Use a sample").click()')
  await until(frame+'.querySelector(".drop strong").textContent==="events.ndjson"')
  await evalJs(frame+'.querySelector("#lab .primary").click()')
  await until(frame+'.querySelector(".result code")?.textContent==="0f6c6d2fa84d077cae2bb56a95ab50806c6ea1dc20567ce377751edc19e10cbf"')
  await evalJs(`(async()=>{
    const doc=${frame};const canvas=doc.createElement('canvas');canvas.width=320;canvas.height=200;
    const ctx=canvas.getContext('2d');for(let i=0;i<800;i++){ctx.fillStyle='hsl('+i+' 78% 51%)';ctx.fillRect(i*31%315,i*13%196,9,7)}
    const blob=await new Promise(ok=>canvas.toBlob(ok,'image/jpeg',1));const transfer=new DataTransfer();
    transfer.items.add(new File([blob],'fixture.jpg',{type:'image/jpeg'}));doc.querySelector('.drop').dispatchEvent(new DragEvent('drop',{bubbles:true,dataTransfer:transfer}))
  })()`)
  await until(frame+'.querySelector(".drop strong").textContent==="fixture.jpg"')
  await evalJs(frame+'.querySelector("#lab .primary").click()')
  await until(frame+'.querySelector(".result a[download]")?.download==="fixture.jpg"')
  assert.equal(await evalJs(frame+'.querySelector(".result a[download]").textContent'),'Save smaller copy')
  await click('Settings');await evalJs('document.querySelector("main select").value="light";document.querySelector("main select").dispatchEvent(new Event("change",{bubbles:true}))')
  await until('document.documentElement.dataset.theme==="light"')
  console.log('Packaged desktop passed drive discovery, folder scan, duplicate review, batch verification, shared lab gzip and JPEG conversion, and theme change.')
}finally{
  ws?.close();if(app.exitCode===null)app.kill()
  await sleep(1200)
  try{await rm(testing,{recursive:true,force:true,maxRetries:8,retryDelay:300})}catch(e){console.warn('Isolated test directory still in use:',e.code)}
}
