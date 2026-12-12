// Exercise the packaged Tauri window and a native folder picker on synthetic data.
import assert from 'node:assert/strict'
import {spawn, execFile} from 'node:child_process'
import {promisify} from 'node:util'
import {createServer} from 'node:net'
import {mkdtemp, mkdir, writeFile, readFile, rm} from 'node:fs/promises'
import {resolve, join, relative, isAbsolute} from 'node:path'
import {fileURLToPath} from 'node:url'
import {createRequire} from 'node:module'
import {checkReplacement} from '../../website/tests/replacement.mjs'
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
  OMNIPACK_TEST_PROFILE:testing,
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
  async function until(test,attempts=160){for(let i=0;i<attempts;i++){if(await evalJs(test))return;await sleep(175)}throw Error('Missing expected app state: '+test+' '+await evalJs('JSON.stringify([document.activeElement?.outerHTML?.slice(0,200),document.querySelector("[role=alert]")?.textContent,document.querySelector("section nav")?.outerHTML,document.querySelector("main")?.innerText.slice(-500)])'))}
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
  await until('Boolean(document.querySelector(".allocation-map button"))')
  assert.ok(await evalJs('document.querySelector("main").innerText.includes('+JSON.stringify(input)+')'))
  await evalJs('document.querySelector(".allocation-map button").focus()')
  for(const type of ['keyDown','keyUp'])await command('Input.dispatchKeyEvent',{type,key:'Enter',code:'Enter',windowsVirtualKeyCode:13,text:type==='keyDown'?'\r':''})
  await until('document.querySelectorAll("nav[aria-label^=Folder] button").length===2')
  await until('document.querySelector(".allocation-map span")?.textContent==="Files in this folder"')
  await click('All selected roots')
  await until('document.querySelectorAll("nav[aria-label^=Folder] button").length===1')
  if(process.env.OMNIPACK_DESKTOP_SCREENSHOT){
    const snap=await command('Page.captureScreenshot',{format:'png'})
    await writeFile(process.env.OMNIPACK_DESKTOP_SCREENSHOT,Buffer.from(snap.data,'base64'))
  }
  const pickFile=async path=>{
    const child=relative(testing,path)
    assert.ok(child && !child.startsWith('..') && !isAbsolute(child))
    await run('python',[fileURLToPath(new URL('./choose.py',import.meta.url)),String(app.pid),path],{windowsHide:true,timeout:40000})
  }
  const snapshot=join(testing,'scan.omnicatalog')
  await click('Save SQLite catalog');await pickFile(snapshot)
  await until('document.querySelector("[role=status] .output-location code")?.textContent==='+JSON.stringify(snapshot))
  const checkDb = "import sqlite3, sys; db=sqlite3.connect(sys.argv[1]); assert db.execute('PRAGMA user_version').fetchone()==(2,); assert db.execute('SELECT COUNT(*) FROM file_entry').fetchone()==(5,); assert db.execute('SELECT sum(allocated_bytes) FROM file_entry').fetchone()==db.execute('SELECT allocated_bytes FROM scan_session').fetchone()"
  await run('python',['-c',checkDb,snapshot],{windowsHide:true})
  await click('Duplicate Files');await click('Find exact duplicate groups')
  await until('document.body.innerText.includes("1 matching groups")')
  await click('Optimization Plans');await click('Build archive plan')
  await until('document.querySelector(".approval")!==null')
  assert.equal(await evalJs('Array.from(document.querySelectorAll("button")).find(b=>b.textContent==="Choose destination and run").disabled'),true)
  const out=join(testing,'verified-archives');await mkdir(out)
  await evalJs('Array.from(document.querySelectorAll("main select")).filter(e=>e.querySelector("option[value=quiet]")).forEach(e=>{e.value="quiet";e.dispatchEvent(new Event("change",{bubbles:true}))})')
  await evalJs('document.querySelector(".approval input").click()')
  await click('Choose destination and run');await choose(out)
  await until('document.querySelector(".progress span")?.innerText.includes("elapsed")')
  await click('Pause at checkpoint')
  await until('document.querySelector(".progress button")?.textContent==="Resume"')
  await sleep(1250)
  assert.equal(await evalJs('document.querySelector(".progress button")?.textContent'),'Resume')
  await click('Resume')
  await until('document.querySelector(".result h2")?.textContent==="Batch complete"')
  const quantities=await evalJs('Array.from(document.querySelectorAll(".result dd"),node=>node.textContent)')
  assert.deepEqual(quantities,['2','0','0 bytes'])
  assert.ok((await evalJs('document.querySelector(".result .output-location code").textContent')).startsWith(out))
  assert.equal(await evalJs('document.querySelector("pre")===null'),true)
  const batchDir=await evalJs('document.querySelector(".result .output-location code").textContent')
  const batchReport=join(testing,'batch-report.json')
  await click('Export report as JSON');await pickFile(batchReport)
  await until('document.querySelector("[role=status] .output-location code")?.textContent==='+JSON.stringify(batchReport))
  const exported=JSON.parse(await readFile(batchReport,'utf8'))
  assert.equal(exported.verified,2)
  assert.equal(exported.worker_limits.windows_job_verified,true)
  assert.equal(exported.worker_limits.processes,1)
  assert.equal(exported.worker_limits.process_commit_bytes,384*1024*1024)
  assert.equal(exported.worker_limits.cpu_rate_per_10000,3500)
  assert.equal(exported.directory,batchDir)
  await click('Load an interrupted batch plan');await pickFile(join(batchDir,'approved-plan.json'))
  await until('document.querySelector(".approval")?.textContent.includes("resuming")')
  assert.equal(await evalJs('document.querySelector(".approval input").checked'),false)
  await evalJs('document.querySelector(".approval input").click()')
  await click('Choose destination and run');await choose(out)
  await until('document.querySelector(".result")?.textContent.includes("reused 2 verified archives")')
  await click('Operation History');await click('Open batch journal');await pickFile(join(batchDir,'journal.jsonl'))
  await until('document.querySelector(".result ol")?.textContent.includes("2 verified, 0 failed")')
  await click('Open local recovery vault')
  await until('document.querySelector(".result h2")?.textContent==="Local recovery vault"')
  assert.ok(await evalJs('document.querySelector(".result").textContent.includes('+JSON.stringify(batchDir)+')'))
  await click('Review files to restore')
  await until('document.querySelector(".result h2")?.textContent==="Recover archived files"')
  const vaultName=await evalJs('document.querySelector(".result li b").textContent')
  const vaultCopy=join(testing,'vault-restore.txt')
  assert.ok(vaultName.startsWith(input))
  await click('Verify and restore a copy');await pickFile(vaultCopy)
  await until('document.querySelector(".result h2")?.textContent==="File restored and verified"')
  assert.deepEqual(await readFile(vaultCopy),await readFile(vaultName))
  if(process.env.OMNIPACK_TEST_SCANNERS==='1'){
    await click('Security')
    await until('document.querySelector("main")?.innerText.includes("Microsoft Defender")')
    for(const mode of ['quick','full']){
      assert.equal(await evalJs('Array.from(document.querySelectorAll("button")).find(b=>b.textContent==="Start '+mode+' scan").disabled'),true)
    }
    assert.ok(await evalJs('Array.from(document.querySelectorAll("button")).some(b=>b.textContent==="Review quarantine and detection history")'))
    await evalJs('document.querySelector("main input[type=checkbox]").click()')
    await until('Array.from(document.querySelectorAll("button")).some(b=>b.textContent==="Start full scan" && !b.disabled)')
    await click('Overview');await click('Security')
    await until('Array.from(document.querySelectorAll("button")).some(b=>b.textContent==="Start full scan" && b.disabled)')
    await click('Read Defender protection and definition status')
    await until('document.querySelector(".result h2")?.textContent==="Microsoft Defender status"')
    await click('Scan folder');await choose(input)
    await until('document.querySelector(".result h2")?.textContent==="Folder scan result"')
    assert.equal(await evalJs('document.querySelectorAll(".result dd")[1].textContent'),'0')
    await click('Check ClamAV version and signatures')
    await until('document.querySelector(".result")?.innerText.includes("Signature database detected")')
    await evalJs('Array.from(document.querySelectorAll("button")).filter(b=>b.textContent==="Scan file")[1].click()')
    await pickFile(join(input,'settings.json'))
    await until('document.querySelector(".result h2")?.textContent==="File scan result"',750)
    const counts=await evalJs('Array.from(document.querySelectorAll(".result dd"),n=>n.textContent)')
    assert.equal(counts[0],"ClamAV")
    assert.equal(counts[1],"0")
    assert.deepEqual(counts.slice(-2),['1','0'])
    console.log('Defender folder scan, ClamAV file scan, definitions and system scan consent passed.')
  }
  await click('Benchmark Laboratory');await click('Benchmark a file');await pickFile(join(input,'sensor-notes.txt'))
  await until('document.querySelectorAll("main tbody tr").length===4')
  await click('Smart Cleanup');await until('document.body.textContent.includes("No matching files")')
  await click('AI Models');await until('document.body.textContent.includes("No matching files")')
  await click('Compression')
  await evalJs('Array.from(document.querySelectorAll("main summary")).find(x=>x.textContent.includes("separate OmniPack archive")).click()')
  const source=join(input,'sensor-notes.txt'), archive=join(testing,'fixture.omni'), restored=join(testing,'restored.txt')
  await click('Save .omni archive');await pickFile(source);await pickFile(archive)
  await until('document.querySelector(".result h2")?.textContent==="Archive saved and verified"')
  assert.equal(await evalJs('document.querySelector(".result .output-location code").textContent'),archive)
  await click('Recovery');await click('Verify an archive');await pickFile(archive)
  await until('document.querySelector(".result h2")?.textContent==="Archive verified"')
  await click('Restore to a new file');await pickFile(archive);await pickFile(restored)
  await until('document.querySelector(".result h2")?.textContent==="File restored and verified"')
  assert.deepEqual(await readFile(restored),await readFile(source))
  await click('Compression')
  const frame = 'document.querySelector("iframe").contentDocument'
  await until('Boolean('+frame+'?.querySelector("#lab h2"))')
  assert.equal(await evalJs('typeof document.querySelector("iframe").contentWindow.showOpenFilePicker'),'function')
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
  const {chromium}=createRequire(new URL('../../website/package.json',import.meta.url))('playwright')
  const inspected=await chromium.connectOverCDP('http://127.0.0.1:'+port)
  try {
    const lab=inspected.contexts().flatMap(context=>context.pages()).flatMap(page=>page.frames())
      .find(frame=>frame.url().includes('/lab/index.html'))
    assert.ok(lab,'Shared compression frame must be loaded')
    await checkReplacement(lab)
  } finally {await inspected.close()}
  await click('Settings');await evalJs('document.querySelector("main select").value="light";document.querySelector("main select").dispatchEvent(new Event("change",{bubbles:true}))')
  await until('document.documentElement.dataset.theme==="light"')
  console.log('Packaged desktop passed path confirmation, scan, keyboard navigation, SQLite and JSON exports, duplicates, batch resume, vault file restore, history, benchmarks, archive saving and recovery, JPEG and gzip replacement, and settings.')
}finally{
  ws?.close();if(app.exitCode===null)app.kill()
  await sleep(1200)
  try{await rm(testing,{recursive:true,force:true,maxRetries:8,retryDelay:300})}catch(e){console.warn('Isolated test directory still in use:',e.code)}
}
