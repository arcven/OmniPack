// Real file handles in an isolated browser profile. Only the picker is substituted.
// The test reads the resulting bytes from the filesystem after each decision.
export async function checkReplacement(page) {
  const assert = (await import('node:assert/strict')).default
  await page.evaluate(async () => {
    const root=await navigator.storage.getDirectory()
    const dir=await root.getDirectoryHandle('replacement-test',{create:true})
    const wrong=await root.getDirectoryHandle('unrelated-test',{create:true})
    const put=async (name,data,where=dir)=>{
      const handle=await where.getFileHandle(name,{create:true})
      const write=await handle.createWritable()
      await write.write(data);await write.close()
      return handle
    }
    const handle=await put('notes.txt','private test fixture\n'.repeat(3000))
    window.fixture={dir,wrong,handle,put,folder:dir}
    window.showOpenFilePicker=async()=>[window.fixture.handle]
    window.showDirectoryPicker=async()=>window.fixture.folder
  })
  const open=async ()=>{
    await page.getByRole('button',{name:/^(Choose|Change) file$/}).click()
    await page.getByRole('button',{name:'Compress & verify'}).click()
    await page.getByRole('dialog',{name:'Replace original file'}).waitFor()
  }
  const replace=async()=>{
    await page.getByRole('dialog').getByRole('button',{name:'Replace original'}).click()
    await page.getByRole('dialog').waitFor({state:'hidden'})
  }
  const names=()=>page.evaluate(async()=>{const n=[];for await(const k of window.fixture.dir.keys())n.push(k);return n.sort()})
  await open()
  await page.getByRole('button',{name:'Keep original'}).click()
  assert.deepEqual(await names(),['notes.txt'])
  await page.getByRole('button',{name:'Review replacement'}).click()
  await page.evaluate(()=>{window.fixture.folder=window.fixture.wrong})
  await replace()
  assert.deepEqual(await names(),['notes.txt'])
  await page.evaluate(async()=>{const f=window.fixture;f.folder=f.dir;await f.put('notes.txt.gz','existing file')})
  await page.getByRole('button',{name:'Review replacement'}).click()
  await replace()
  assert.equal(await page.evaluate(async()=>await (await (await window.fixture.dir.getFileHandle('notes.txt.gz')).getFile()).text()),'existing file')
  await page.evaluate(async()=>await window.fixture.dir.removeEntry('notes.txt.gz'))
  await page.getByRole('button',{name:'Review replacement'}).click()
  await replace()
  assert.deepEqual(await names(),['notes.txt.gz'])
  const restored=await page.evaluate(async()=>{
    const archive=await (await window.fixture.dir.getFileHandle('notes.txt.gz')).getFile()
    return new Response(archive.stream().pipeThrough(new DecompressionStream('gzip'))).text()
  })
  assert.equal(restored,'private test fixture\n'.repeat(3000))

  await page.evaluate(async()=>{
    const c=document.createElement('canvas');c.width=300;c.height=200
    const ctx=c.getContext('2d')
    for(let i=0;i<900;i++){ctx.fillStyle='hsl('+i+' 90% 55%)';ctx.fillRect(i*43%290,i*11%192,13,9)}
    const jpeg=await new Promise(ok=>c.toBlob(ok,'image/jpeg',1))
    window.fixture.jpeg=jpeg
    window.fixture.handle=await window.fixture.put('portrait.jpg',jpeg)
  })
  const originalSize=await page.evaluate(()=>window.fixture.jpeg.size)
  await page.getByRole('button',{name:'Change file'}).click()
  await page.getByRole('button',{name:'Create same-format copy'}).click()
  await page.getByRole('dialog').waitFor()
  await page.evaluate(async()=>{await window.fixture.put('portrait.jpg','edited since review')})
  await replace()
  assert.equal(await page.evaluate(async()=>(await window.fixture.handle.getFile()).text()),'edited since review')
  await page.evaluate(async()=>{await window.fixture.put('portrait.jpg',window.fixture.jpeg)})
  await page.getByRole('button',{name:'Change file'}).click()
  await page.getByRole('button',{name:'Create same-format copy'}).click()
  await page.getByRole('dialog').waitFor()
  await replace()
  assert.equal(await page.locator('.result [role=status]').textContent(),'Original replaced and verified')
  const output=await page.evaluate(async()=>{
    const file=await window.fixture.handle.getFile()
    return {size:file.size,signature:[...new Uint8Array(await file.slice(0,3).arrayBuffer())]}
  })
  assert.ok(output.size<originalSize)
  assert.deepEqual(output.signature,[255,216,255])
  console.log('File replacement passed for JPEG and gzip, including declining, wrong folder, collision and changed-source checks.')
}
