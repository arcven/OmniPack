import { useEffect, useRef, useState } from 'react'
import { bytes, integer } from './format'
import { createLabWorker } from './createLabWorker'

type Output = { packed: string, restored: string, size: number, hash: string, ms: number }
type Update = { type: 'progress', phase: string, done: number } |
  { type: 'error', message: string } |
  { type: 'verified', packed: Uint8Array<ArrayBuffer>, restored: Uint8Array<ArrayBuffer>, originalHash: string, totalMs: number }
const cap = 8 * 1024 * 1024
const supported = Boolean(globalThis.crypto?.subtle && typeof Worker === 'function' && typeof CompressionStream === 'function' && typeof DecompressionStream === 'function')

export function Lab() {
  const [file, setFile] = useState<File | null>(null)
  const [phase, setPhase] = useState('')
  const [done, setDone] = useState(0)
  const [error, setError] = useState('')
  const [running, setRunning] = useState(false)
  const [result, setResult] = useState<Output | null>(null)
  const [dragging, setDragging] = useState(false)
  const worker = useRef<Worker | null>(null)
  const picker = useRef<HTMLInputElement>(null)
  const selection = useRef(0)
  useEffect(() => () => worker.current?.terminate(), [])
  useEffect(() => () => {
    if (result) {
      URL.revokeObjectURL(result.packed)
      URL.revokeObjectURL(result.restored)
    }
  }, [result])

  function stop(message: string) {
    worker.current?.terminate()
    worker.current = null
    setRunning(false)
    setPhase(message)
  }
  function select(next: File | null) {
    selection.current += 1
    stop('')
    setDone(0)
    setResult(null)
    setFile(next && next.size <= cap ? next : null)
    setError(next && next.size > cap ? 'This file exceeds the 8 MiB input limit.' : '')
  }
  async function loadSample() {
    const id = ++selection.current
    try {
      const { fixtures } = await import('./fixtures.mjs')
      if (id !== selection.current) return
      const sample = fixtures()[0]
      select(new File([sample.data], sample.file, { type: 'application/x-ndjson' }))
    } catch {
      if (id === selection.current) setError('The sample could not be loaded.')
    }
  }
  function run() {
    if (!file || worker.current || !supported) return
    setResult(null)
    setError('')
    setDone(0)
    setPhase('Opening worker')
    setRunning(true)
    try {
      const active = createLabWorker()
      worker.current = active
      active.onerror = () => {
        if (active !== worker.current) return
        stop('')
        setError('The compression worker failed. Check that this page is served over HTTPS or localhost.')
      }
      active.onmessage = ({ data }: MessageEvent<Update>) => {
        if (active !== worker.current) return
        if (data.type === 'progress') {
          setPhase(data.phase)
          setDone(data.done)
        } else if (data.type === 'error') {
          stop('')
          setError(data.message)
        } else {
          setResult({ packed: URL.createObjectURL(new Blob([data.packed], { type: 'application/gzip' })),
            restored: URL.createObjectURL(new Blob([data.restored], { type: 'application/octet-stream' })),
            size: data.packed.byteLength, hash: data.originalHash, ms: data.totalMs })
          stop('SHA-256 verified')
        }
      }
      active.postMessage(file)
    } catch {
      stop('')
      setError('The browser could not start a local worker.')
    }
  }
  const difference = file && result ? file.size - result.size : 0
  return <section id="lab" className="section lab-section" aria-labelledby="lab-title">
    <div className="section-heading"><div><span className="eyebrow">Local tools</span><h2 id="lab-title">Compression laboratory</h2></div><span className="unit">GZIP / SHA-256</span></div>
    <p className="intro">Measure a file, compress it, then reconstruct it and compare both hashes. Everything runs inside this browser.</p>
    {!supported ? <p role="status" className="notice">The lab needs Web Workers, compression streams and Web Crypto. Open this page in a compatible browser over HTTPS or localhost.</p> : <div className="lab-grid">
      <div className="lab-pane"><h3>Input file</h3>
        <div className={'drop' + (dragging ? ' drag' : '')} onDragOver={e => {e.preventDefault(); setDragging(true)}} onDragLeave={() => setDragging(false)} onDrop={e => {
          e.preventDefault(); setDragging(false)
          if (e.dataTransfer.files.length === 1) select(e.dataTransfer.files[0])
          else { select(null); setError('Choose one file at a time.') }
        }}>
          <svg viewBox="0 0 32 32" width="30" height="30" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true"><path d="M8 3h11l6 6v20H8zM19 3v7h6M12 16h9m-9 5h9"/></svg>
          <strong>{file ? file.name : 'Drop a file here'}</strong><span>{file ? bytes(file.size) : 'One file, up to 8 MiB'}</span>
          <button className="secondary" onClick={() => picker.current?.click()}>{file ? 'Change file' : 'Choose file'}</button>
          <input ref={picker} type="file" hidden aria-label="File to compress" onChange={e => {
            const next = e.target.files?.[0]
            if (next) select(next)
            e.target.value = ''
          }}/>
        </div>
        <div className="actions">{running ? <button className="primary" onClick={() => stop('Cancelled')}>Cancel</button> :
          <button className="primary" disabled={!file} onClick={run}>Compress &amp; verify</button>}
          <button className="text-button" onClick={loadSample}>Use a sample</button>
        </div>
      </div>
      <div className="lab-pane result"><h3>Verification report</h3>
        <p role="status" className={result ? 'success' : ''}>{phase || (file ? 'Ready to measure' : 'Awaiting a file')}</p>
        {running && <div><progress aria-label={phase} max={phase === 'Compressing' ? (file?.size || 1) : undefined} value={phase === 'Compressing' ? done : undefined}/>{phase === 'Compressing' && <p className="mono">{bytes(done)} read</p>}</div>}
        {error && <p role="alert" className="error">{error}</p>}
        {result && file ? <><dl className="readout">
          <div><dt>Original</dt><dd>{integer(file.size)} B</dd></div><div><dt>Gzip output</dt><dd>{integer(result.size)} B</dd></div>
          <div><dt>{difference < 0 ? 'Output grew by' : 'Output reduced by'}</dt><dd>{integer(Math.abs(difference))} B{file.size > 0 ? ' (' + integer(Math.abs(difference) / file.size * 100) + '%)' : ''}</dd></div>
          <div><dt>Round trip</dt><dd>{integer(result.ms)} ms</dd></div></dl>
          <details><summary>Matching SHA-256</summary><code>{result.hash}</code></details>
          <div className="actions"><a className="secondary" download={file.name + '.gz'} href={result.packed}>Save gzip</a><a className="text-button" download={'restored-' + file.name} href={result.restored}>Save restored file</a></div></> :
          <p className="muted">Output sizes, elapsed time and download links appear after verification.</p>}
      </div></div>}
  </section>
}
