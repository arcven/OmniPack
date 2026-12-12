// Local fixture only. Does not start an installer, change installed apps or edit the registry.
// Run with the two trusted installer paths and an isolated writable NTFS scratch directory.
import assert from 'node:assert/strict'
import {execFile,spawn} from 'node:child_process'
import {createRequire} from 'node:module'
import {mkdir,mkdtemp,readFile,rm,writeFile} from 'node:fs/promises'
import {join,resolve} from 'node:path'
import {promisify} from 'node:util'
import {setTimeout as sleep} from 'node:timers/promises'
import {createServer} from 'node:net'

const run=promisify(execFile)
const {chromium}=createRequire(new URL('../../website/package.json',import.meta.url))('playwright')
const seven=join(process.env.ProgramFiles,'7-Zip','7z.exe')
assert.equal(process.argv.length,4)
assert.ok(process.env.OMNIPACK_TEST_DIR)
const scratch=await mkdtemp(join(resolve(process.env.OMNIPACK_TEST_DIR),'omnipack-payload-'))
const appdir=join(scratch,'app')
const doc=join(scratch,'preserve.txt')
const text='Keep my document during application replacement.'
await mkdir(appdir)
await writeFile(doc,text)
async function launch(setup,profile,expected,next){
  await run(seven,['x','-y','-o'+appdir,resolve(setup),'omnipack-desktop.exe','resources\\third-party.zip','LICENSE'],{windowsHide:true})
  const socket=createServer()
  await new Promise(resolve=>socket.listen(0,'127.0.0.1',resolve))
  const port=socket.address().port
  await new Promise(resolve=>socket.close(resolve))
  const child=spawn(join(appdir,'omnipack-desktop.exe'),[],{windowsHide:true,env:{
    ...process.env,OMNIPACK_TEST_PROFILE:profile,
    WEBVIEW2_USER_DATA_FOLDER:join(profile,'webview'),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-address=127.0.0.1 --remote-debugging-port='+port
  }})
  let browser
  try{
    for(let n=0;n<90;n++){
      assert.equal(child.exitCode,null)
      try{
        const pages=await (await fetch('http://127.0.0.1:'+port+'/json/list')).json()
        if(pages.some(p=>p.url.includes('tauri.localhost')))break
      }catch{}
      await sleep(400)
    }
    browser=await chromium.connectOverCDP('http://127.0.0.1:'+port)
    const window=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'))
    assert.ok(window)
    await window.getByRole('heading',{name:'Overview',exact:true}).waitFor({timeout:20000})
    assert.equal(await window.locator('html').getAttribute('data-theme'),expected)
    await window.getByRole('button',{name:'Settings',exact:true}).click()
    await window.locator('main select').first().selectOption(next)
    await window.waitForFunction(theme=>document.documentElement.dataset.theme===theme,next)
    assert.equal(await readFile(doc,'utf8'),text)
    console.log('Extracted payload launched, WebView2',browser.version(),expected,'to',next)
    await sleep(1600)
  }finally{
    if(browser)await browser.close()
    if(child.exitCode===null)child.kill()
    await sleep(1500)
  }
}
try{
  const prior=join(scratch,'upgrade'),clean=join(scratch,'fresh')
  await mkdir(prior);await mkdir(clean)
  await launch(process.argv[2],prior,'dark','light')
  await launch(process.argv[3],prior,'light','dark')
  await launch(process.argv[3],clean,'dark','light')
  await rm(appdir,{recursive:true,force:true,maxRetries:6,retryDelay:400})
  assert.equal(await readFile(doc,'utf8'),text)
  console.log('Fresh and migrated WebView2 profiles passed. NSIS installation and uninstall were not run.')
}finally{
  await rm(scratch,{recursive:true,force:true,maxRetries:8,retryDelay:400})
}
