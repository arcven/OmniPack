import { useEffect, useRef, useState } from 'react'
import { bytes, integer } from './format'
import { createLabWorker } from './createLabWorker'
import { prepareScratch } from './scratch'
import { pageJpeg } from './jpeg'

type Mode = 'archive' | 'media'
type Output = { packed:string, restored?:string, size:number, hash?:string, ms:number, keptOriginal?:boolean }
type Update = {type:'progress', phase:string, done:number} | {type:'error', message:string} | {type:'page-jpeg'} |
  {type:'verified', packed:Blob, restored:Blob, originalHash:string, totalMs:number} |
  {type:'media', packed:Blob, keptOriginal:boolean, totalMs:number}
const supported = Boolean(globalThis.crypto?.subtle && typeof Worker === 'function' && typeof CompressionStream === 'function' && typeof DecompressionStream === 'function')
const mediaName = (file: File | null) => !!file && /\.(jpe?g|mp4|webm|mov)$/i.test(file.name)
type Scratch = Awaited<ReturnType<typeof prepareScratch>>

export function Lab() {
  const [file,setFile] = useState<File | null>(null)
  const [mode,setMode] = useState<Mode>('archive')
  const [phase,setPhase] = useState('')
  const [done,setDone] = useState(0)
  const [error,setError] = useState('')
  const [running,setRunning] = useState(false)
  const [result,setResult] = useState<Output | null>(null)
  const [dragging,setDragging] = useState(false)
  const picker = useRef<HTMLInputElement>(null)
  const job = useRef(0)
  const worker = useRef<Worker | null>(null)
  const scratch = useRef<Scratch | null>(null)
  const photo = useRef<AbortController | null>(null)
  function release() {
    ++job.current
    photo.current?.abort()
    photo.current = null
    worker.current?.terminate()
    worker.current = null
    void scratch.current?.dispose()
    scratch.current = null
  }
  useEffect(() => {
    window.addEventListener('pagehide',release)
    return () => {window.removeEventListener('pagehide',release); release()}
  }, [])
  useEffect(() => () => {
    if (result) {
      URL.revokeObjectURL(result.packed)
      if (result.restored) URL.revokeObjectURL(result.restored)
    }
  }, [result])
  function reset(message='') {
    release()
    setRunning(false); setPhase(message); setDone(0); setError(''); setResult(null)
  }
  function select(next:File|null) {
    reset(); setFile(next); setMode(mediaName(next) ? 'media' : 'archive')
  }
  async function sample() {
    reset()
    const id=job.current
    try {
      const {fixtures} = await import('./fixtures.mjs')
      const s = fixtures()[0]
      if (id === job.current) select(new File([s.data],s.file))
    } catch {if (id === job.current) setError('The sample could not be loaded.')}
  }
  async function run() {
    if (!file || running || !supported) return
    reset(); setRunning(true); setPhase('Preparing local storage')
    const id=job.current
    try {
      let temp:Scratch|null = null
      if ((file.size > 8*1024*1024 && mode === 'archive') || (mode === 'media' && !/\.jpe?g$/i.test(file.name))) {
        try {temp = await prepareScratch()}
        catch { /* A standalone HTML file can use browser-managed Blob storage. */ }
      }
      if (id !== job.current) {void temp?.dispose(); return}
      scratch.current=temp
      const active=createLabWorker()
      worker.current=active
      function fail(message:string) {
        if (job.current !== id) return
        reset(); setError(message)
      }
      active.onerror = () => fail('The local worker could not finish. Check available memory, disk space and browser codec support.')
      active.onmessage = async ({data}:MessageEvent<Update>) => {
        if (job.current !== id) return
        if (data.type === 'progress') {setPhase(data.phase); setDone(data.done); return}
        if (data.type === 'error') {fail(data.message); return}
        if (data.type === 'page-jpeg') {
          active.terminate(); worker.current = null
          const abort = new AbortController()
          photo.current = abort
          const started = performance.now()
          try {
            const output = await pageJpeg(file, abort.signal)
            if (id !== job.current) return
            const keptOriginal = output === file
            setResult({packed:URL.createObjectURL(output), size:output.size, ms:performance.now()-started, keptOriginal})
            setRunning(false)
            setPhase(keptOriginal ? 'The original is already smaller or equal' : 'Same-format copy checked')
            photo.current = null
          } catch (e) {fail(e instanceof Error ? e.message : 'JPEG encoding failed.')}
          return
        }
        active.terminate(); worker.current=null; setRunning(false)
        const url = URL.createObjectURL(data.packed)
        if (data.type === 'verified') {
          setResult({packed:url, restored:URL.createObjectURL(data.restored), size:data.packed.size, hash:data.originalHash, ms:data.totalMs})
          setPhase('SHA-256 verified')
        } else {
          setResult({packed:url, size:data.packed.size, ms:data.totalMs, keptOriginal:data.keptOriginal})
          setPhase(data.keptOriginal ? 'The original is already smaller or equal' : 'Same-format copy checked')
        }
      }
      setPhase(mode === 'archive' ? 'Compressing' : 'Encoding media')
      active.postMessage({file,mode,directory:temp?.dir})
    } catch (e) {
      if (id === job.current) {reset(); setError(e instanceof Error ? e.message : 'Could not start the job.')}
    }
  }
  const difference = file && result ? file.size - result.size : 0
  return <section id="lab" className="section lab-section" aria-labelledby="lab-title">
    <div className="section-heading"><div><span className="eyebrow">Local tools</span><h2 id="lab-title">Compression laboratory</h2></div></div>
    <p className="intro">Choose a photo, video or other file. Processing happens on this device. Large archives stream through temporary disk storage.</p>
    {!supported ? <p className="notice" role="status">Open this page in a current browser with compression streams and Web Workers.</p> : <div className="lab-grid">
    <div className="lab-pane"><h3>Input file</h3>
      <div className={'drop'+(dragging?' drag':'')} onDragOver={e=>{e.preventDefault();setDragging(true)}} onDragLeave={()=>setDragging(false)}
        onDrop={e=>{e.preventDefault();setDragging(false);if(e.dataTransfer.files.length===1) select(e.dataTransfer.files[0]);else {select(null);setError('Choose one file at a time.')}}}>
        <strong>{file ? file.name : 'Drop a file here'}</strong><span>{file ? bytes(file.size) : 'One file at a time'}</span>
        <button className="secondary" onClick={()=>picker.current?.click()}>{file ? 'Change file' : 'Choose file'}</button>
        <input ref={picker} type="file" hidden aria-label="File to compress" onChange={e=>{if(e.target.files?.[0])select(e.target.files[0]);e.target.value=''}}/>
      </div>
      {file && <fieldset className="modes" disabled={running}><legend>Output</legend>
        {mediaName(file) && <label><input type="radio" name="mode" checked={mode==='media'} onChange={()=>{reset();setMode('media')}}/> Same file format</label>}
        <label><input type="radio" name="mode" checked={mode==='archive'} onChange={()=>{reset();setMode('archive')}}/> Exact archive (.gz)</label>
        <p>{mode==='media' ? 'Creates a separate copy with the same extension. Re-encoding can reduce quality and remove metadata. The original is offered if the new copy is larger.' : 'Preserves every file byte. Restore the original name and format from gzip. Already compressed files can grow.'}</p></fieldset>}
      <div className="actions">{running ? <button className="primary" onClick={()=>reset('Cancelled')}>Cancel</button> :
        <button className="primary" disabled={!file} onClick={run}>{mode==='media'?'Create same-format copy':'Compress & verify'}</button>}
        <button className="text-button" onClick={sample}>Use a sample</button></div></div>
    <div className="lab-pane result"><h3>Result</h3><p role="status" className={result?'success':''}>{phase || (file?'Ready':'Awaiting a file')}</p>
      {running && <div><progress aria-label={phase} max={file?.size || 1} value={done || undefined}/>{done>0 && <p className="mono">{phase==='Encoding video' ? integer(done/(file?.size||1)*100)+'%' : bytes(done)}</p>}</div>}
      {error && <p role="alert" className="error">{error}</p>}
      {result && file && <><dl className="readout">
        <div><dt>Original</dt><dd>{integer(file.size)} B</dd></div><div><dt>{mode==='archive'?'Gzip output':'Same-format output'}</dt><dd>{integer(result.size)} B</dd></div>
        <div><dt>{difference<0?'Output grew by':'Output reduced by'}</dt><dd>{integer(Math.abs(difference))} B</dd></div>
        <div><dt>Elapsed</dt><dd>{integer(result.ms)} ms</dd></div></dl>
        {result.hash && <details><summary>Matching SHA-256</summary><code>{result.hash}</code></details>}
        <div className="actions"><a className="secondary" download={mode==='archive'?file.name+'.gz':file.name} href={result.packed}>{mode==='archive'?'Save gzip':result.keptOriginal?'Save original':'Save smaller copy'}</a>
        {result.restored && <a className="text-button" download={file.name} href={result.restored}>Save restored file</a>}
        <button className="text-button" onClick={()=>reset()}>Clear result</button></div></>}
    </div></div>}
  </section>
}
