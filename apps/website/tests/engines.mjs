import { chromium, firefox, webkit, devices } from 'playwright'
import { checkReplacement } from './replacement.mjs'
import { createServer } from 'node:http'
import { readFile, stat } from 'node:fs/promises'
import { createHash } from 'node:crypto'
import { resolve, relative, extname } from 'node:path'
import assert from 'node:assert/strict'
import { fileURLToPath } from 'node:url'
const dist=fileURLToPath(new URL('../dist/',import.meta.url))
const types={'.html':'text/html','.js':'text/javascript','.css':'text/css','.png':'image/png','.svg':'image/svg+xml'}
const server=createServer(async(req,res)=>{
  try{
    const p=resolve(dist,'.'+new URL(req.url,'http://localhost').pathname)
    if(relative(dist,p).startsWith('..'))throw Error()
    const file=(await stat(p)).isDirectory()?resolve(p,'index.html'):p
    res.writeHead(200,{'Content-Type':types[extname(file)]||'application/octet-stream'}).end(await readFile(file))
  }catch{res.writeHead(404).end()}
})
await new Promise(ok=>server.listen(0,'127.0.0.1',ok))
try{
 for(const [name,engine,context] of [['Firefox',firefox,{}],['WebKit mobile viewport',webkit,devices['iPhone 13']]]){
  let browser
  try{
    browser=await engine.launch()
    const page=await browser.newPage(context)
    page.setDefaultTimeout(45000)
    await page.goto('http://127.0.0.1:'+server.address().port)
    const data=Buffer.alloc(12*1024*1024+73,42)
    await page.locator('input[type=file]').setInputFiles({name:'portable.bin',mimeType:'application/octet-stream',buffer:data})
    await page.getByRole('button',{name:'Compress & verify'}).click()
    await page.waitForFunction(()=>document.querySelector('.result code, [role=alert]')!==null)
    assert.equal(await page.locator('[role=alert]').allTextContents().then(a=>a.join(' ')),'')
    assert.equal(await page.locator('.result code').textContent(),createHash('sha256').update(data).digest('hex'))
    await page.evaluate(async()=>{
      const canvas=document.createElement('canvas');canvas.width=480;canvas.height=260;
      const c=canvas.getContext('2d');for(let i=0;i<1000;i++){c.fillStyle='hsl('+i+' 83% 51%)';c.fillRect(i*47%470,i*17%251,12,14)}
      const image=await new Promise(done=>canvas.toBlob(done,'image/jpeg',1));const d=new DataTransfer();
      d.items.add(new File([image],'photo.jpg',{type:'image/jpeg'}));document.querySelector('.drop').dispatchEvent(new DragEvent('drop',{dataTransfer:d,bubbles:true}))
    })
    await page.getByRole('button',{name:'Create same-format copy'}).click()
    await page.waitForFunction(()=>!!document.querySelector('.result a[download], [role=alert]'))
    const error=await page.locator('[role=alert]').allTextContents()
    assert.equal(error.join(' '),'')
    assert.equal(await page.locator('.result a[download]').getAttribute('download'),'photo.jpg')
    assert.equal(await page.locator('.result a[download]').textContent(),'Save smaller copy')
    await page.locator('input[type=file]').setInputFiles({name:'invalid.jpg',mimeType:'image/jpeg',buffer:Buffer.from('plain text')})
    await page.getByRole('button',{name:'Create same-format copy'}).click()
    await page.locator('[role=alert]').waitFor()
    assert.equal(await page.locator('.result a[download]').count(),0)
    console.log(name+' passed streamed 12 MiB recovery and a same-format JPEG on the test host.')
  }finally{await browser?.close()}
 }
 const edge=await chromium.launch({channel:'msedge'})
 try {
   const page=await edge.newPage()
   await page.goto('http://127.0.0.1:'+server.address().port)
   await checkReplacement(page)
 } finally {await edge.close()}
}finally{server.closeAllConnections();await new Promise(done=>server.close(done))}
