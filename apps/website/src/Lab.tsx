import { useEffect, useRef, useState } from 'react'
import { bytes, integer } from './format'
import { createLabWorker } from './createLabWorker'
import { prepareScratch } from './scratch'
import { pageJpeg } from './jpeg'
import { hashFile, replaceMedia, replaceWithGzip } from './replacement'
import type { ChosenHandle, PickerWindow } from './replacement'

type Mode = 'archive' | 'media'
type Output = { packed:string, restored?:string, size:number, hash?:string, ms:number, keptOriginal?:boolean }
type Update = {type:'inspected',format:string,tracks:string[]}|{type:'progress', phase:string, done:number} | {type:'error', message:string} | {type:'page-jpeg'} |
  {type:'verified', packed:Blob, restored:Blob, originalHash:string, totalMs:number} |
  {type:'media', packed:Blob, keptOriginal:boolean, totalMs:number}
const supported = Boolean(globalThis.crypto?.subtle && typeof Worker === 'function' && typeof CompressionStream === 'function' && typeof DecompressionStream === 'function')
const mediaName = (file: File | null) => !!file && /\.(jpe?g|png|mp4|webm|mov)$/i.test(file.name)
type Scratch = Awaited<ReturnType<typeof prepareScratch>>

export function Lab() {
  const [file,setFile] = useState<File | null>(null)
  const [mode,setMode] = useState<Mode>('archive')
  const [phase,setPhase] = useState('')
  const [done,setDone] = useState(0)
  const [error,setError] = useState('')
  const [running,setRunning] = useState(false)
  const [inspection,setInspection]=useState<{format:string,tracks:string[]}>();
  const [result,setResult] = useState<Output | null>(null)
  const [review,setReview] = useState(false)
  const [writing,setWriting] = useState(false)
  const [replaced,setReplaced] = useState(false)
  const original = useRef<ChosenHandle | null>(null)
  const ready = useRef<{blob:Blob, digest:string} | null>(null)
  const writingNow = useRef(false)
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
    if (writingNow.current) return
    release(); ready.current=null; setReview(false); setReplaced(false)
    setRunning(false); setPhase(message); setDone(0); setError(''); setResult(null)
  }
  function select(next:File|null, handle:ChosenHandle|null=null) {
    if (writingNow.current) return
    reset(); setInspection(undefined); original.current=handle; setFile(next); setMode(mediaName(next) ? 'media' : 'archive')
  }
  const pickers = window as PickerWindow
  async function choose() {
    if (!pickers.showOpenFilePicker) {picker.current?.click(); return}
    try {
      const [handle] = await pickers.showOpenFilePicker({multiple:false})
      const selected = await handle.getFile()
      select(selected, handle)
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return
      picker.current?.click()
    }
  }
  function offerReplacement(blob:Blob, digest:string, selected:File) {
    if (original.current && blob.size < selected.size && (mode === 'media' || pickers.showDirectoryPicker)) {
      ready.current={blob,digest}
      setReview(true)
    }
  }
  async function replace() {
    const handle=original.current, prepared=ready.current
    if (!review || !handle || !prepared || !file || writingNow.current) return
    writingNow.current=true; setWriting(true); setError('')
    try {
      if (mode==='archive') {
        if (!pickers.showDirectoryPicker) throw Error('This browser supports saving a separate archive.')
        const folder = await pickers.showDirectoryPicker({mode:'readwrite',startIn:handle})
        await replaceWithGzip(folder,handle,file,prepared.digest,prepared.blob)
      } else await replaceMedia(handle,file,prepared.digest,prepared.blob)
      setPhase(mode==='archive' ? 'Original replaced with '+file.name+'.gz' : 'Original replaced and verified')
      ready.current=null; original.current=null; setReplaced(true)
      if (window.parent!==window) window.parent.postMessage({type:'omnipack-file-replaced'},location.origin)
    } catch (e) {
      setError(e instanceof DOMException && e.name==='AbortError' ? 'Replacement cancelled.' : e instanceof Error ? e.message : 'Could not complete replacement.')
    } finally {writingNow.current=false; setWriting(false); setReview(false)}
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
  async function run(inspect=false) {
    if (!file || running || writingNow.current || !supported) return
    reset();setInspection(undefined); setRunning(true); setPhase('Preparing local storage')
    const id=job.current
    try {
      let temp:Scratch|null = null
      if (!inspect && ((file.size > 8*1024*1024 && mode === 'archive') || (mode === 'media' && !/\.(jpe?g|png)$/i.test(file.name)))) {
        try {temp = await prepareScratch()}
        catch { /* A standalone HTML file can use browser-managed Blob storage. */ }
      }
      if (id !== job.current) {void temp?.dispose(); return}
      scratch.current=temp
      const sourceHash = !inspect && mode==='media' && original.current ? await hashFile(file) : ''
      if (id !== job.current) return
      const active=createLabWorker()
      worker.current=active
      function fail(message:string) {
        if (job.current !== id) return
        reset(); setError(message)
      }
      active.onerror = () => fail('The local worker could not finish. Check available memory, disk space and browser codec support.')
      active.onmessage = async ({data}:MessageEvent<Update>) => {
        if (job.current !== id) return
        if(data.type==='inspected'){active.terminate();worker.current=null;setInspection(data);setRunning(false);setPhase('Media tracks inspected');return}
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
            offerReplacement(output,sourceHash,file)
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
          offerReplacement(data.packed,data.originalHash,file)
        } else {
          setResult({packed:url, size:data.packed.size, ms:data.totalMs, keptOriginal:data.keptOriginal})
          setPhase(data.keptOriginal ? 'The original is already smaller or equal' : 'Same-format copy checked')
          offerReplacement(data.packed,sourceHash,file)
        }
      }
      setPhase(inspect?'Reading tracks':mode === 'archive' ? 'Compressing' : 'Encoding media')
      active.postMessage({file,mode:inspect?'inspect':mode,directory:temp?.dir})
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
        onDrop={async e=>{e.preventDefault();setDragging(false);if(writingNow.current)return
          if(e.dataTransfer.files.length!==1){select(null);setError('Choose one file at a time.');return}
          const dropped=e.dataTransfer.files[0]
          const item=e.dataTransfer.items[0] as DataTransferItem & {getAsFileSystemHandle?:()=>Promise<ChosenHandle|null>}
          const reading=item?.getAsFileSystemHandle?.().catch(()=>null)
          select(dropped)
          const id=job.current
          const handle=await reading
          if (id===job.current && handle?.kind==='file') original.current=handle}}>
        <strong>{file ? file.name : 'Drop a file here'}</strong><span>{file ? bytes(file.size) : 'One file at a time'}</span>
        <button className="secondary" disabled={writing} onClick={choose}>{file ? 'Change file' : 'Choose file'}</button>
        <input ref={picker} type="file" hidden aria-label="File to compress" onChange={e=>{if(e.target.files?.[0])select(e.target.files[0]);e.target.value=''}}/>
      </div>
      {file && <fieldset className="modes" disabled={running || writing || replaced}><legend>Output</legend>
        {mediaName(file) && <label><input type="radio" name="mode" checked={mode==='media'} onChange={()=>{reset();setMode('media')}}/> Same file format</label>}
        <label><input type="radio" name="mode" checked={mode==='archive'} onChange={()=>{reset();setMode('archive')}}/> Exact archive (.gz)</label>
        <p>{mode==='media' && /\.png$/i.test(file.name) ? 'Pixel-lossless PNG recompression preserves scanlines and metadata chunks.' : mode==='media' ? 'Re-encoding keeps the extension and can change quality and metadata.' : 'Gzip preserves the file bytes. Already compressed files can grow.'} {original.current ? 'If the result is smaller, review it before replacing your original.' : 'Save the result as a separate download.'}</p></fieldset>}
      <div className="actions">{running ? <button className="primary" onClick={()=>reset('Cancelled')}>Cancel</button> :
        <button className="primary" disabled={!file || writing || replaced} onClick={()=>run()}>{mode==='media'?'Create same-format copy':'Compress & verify'}</button>}
        {file && !running && /\.(mp4|mov|webm|mkv|wav|flac|mp3|aac|m4a)$/i.test(file.name) && <button disabled={writing} onClick={()=>run(true)}>Inspect media tracks</button>}
        <button className="text-button" disabled={writing} onClick={sample}>Use a sample</button></div></div>
    <div className="lab-pane result"><h3>Result</h3><p role="status" className={result?'success':''}>{phase || (file?'Ready':'Awaiting a file')}</p>
      {running && <div><progress aria-label={phase} max={file?.size || 1} value={done || undefined}/>{done>0 && <p className="mono">{phase==='Encoding video' ? integer(done/(file?.size||1)*100)+'%' : bytes(done)}</p>}</div>}
      {error && <p role="alert" className="error">{error}</p>}
      {inspection && <div><strong>{inspection.format}</strong><ul>{inspection.tracks.map((t,i)=><li key={i}>{t}</li>)}</ul><p>Choose Exact archive to preserve all tracks and original file bytes.</p></div>}
      {result && file && <><dl className="readout">
        <div><dt>Original</dt><dd>{integer(file.size)} B</dd></div><div><dt>{mode==='archive'?'Gzip output':'Same-format output'}</dt><dd>{integer(result.size)} B</dd></div>
        <div><dt>{difference<0?'Output grew by':'Output reduced by'}</dt><dd>{integer(Math.abs(difference))} B</dd></div>
        <div><dt>Elapsed</dt><dd>{integer(result.ms)} ms</dd></div></dl>
        {result.hash && <details><summary>Matching SHA-256</summary><code>{result.hash}</code></details>}
        <div className="actions"><a className="secondary" download={mode==='archive'?file.name+'.gz':file.name} href={result.packed}>{mode==='archive'?'Save gzip':result.keptOriginal?'Save original':'Save smaller copy'}</a>
        {result.restored && <a className="text-button" download={file.name} href={result.restored}>Save restored file</a>}
        {ready.current && !replaced && <button disabled={writing} onClick={()=>setReview(true)}>Review replacement</button>}
        <button className="text-button" disabled={writing} onClick={()=>replaced?select(null):reset()}>Clear result</button></div>
        {!original.current && !replaced && difference>0 && <p className="muted">Save the compressed copy above. Direct replacement requires a file opened with write access in a compatible browser.</p>}
        </>}
      {review && file && result && <dialog className="replacement" aria-label="Replace original file" ref={el=>{if(el && !el.open)el.showModal()}}
        onCancel={e=>{e.preventDefault();if(!writing)setReview(false)}}>
        <h3>Replace the original file?</h3><p><strong>{file.name}</strong> · {bytes(file.size)} → {bytes(result.size)}. Save {bytes(difference)}.</p>
        <p>{mode==='media' && /\.png$/i.test(file.name) ? 'This overwrites the original with a smaller PNG after verifying identical scanlines.' : mode==='media' ? 'The smaller version will use the same name. Re-encoding can change quality and metadata. This overwrites the original.'
          : 'Choose the folder containing this file. OmniPack will save '+file.name+'.gz there, verify recovery of the original file bytes, then remove '+file.name+'. The archive contains the primary file contents. Additional streams, permissions and timestamps require a separate backup.'}</p>
        <div className="actions"><button className="secondary" autoFocus disabled={writing} onClick={()=>setReview(false)}>Keep original</button>
          <button className="primary" disabled={writing} onClick={replace}>{writing?'Verifying and saving…':'Replace original'}</button></div>
      </dialog>}
    </div></div>}
  </section>
}
