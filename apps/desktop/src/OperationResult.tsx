import {MeasuredReport} from './Reports'
import type {ReactNode} from 'react'

type Fields = Record<string, unknown>
const fields = (v:unknown):Fields => v && typeof v==='object' && !Array.isArray(v) ? v as Fields : {}
const label = (v:unknown) => typeof v==='string' ? v : 'Unavailable'
const number = (v:unknown) => typeof v==='number' ? v.toLocaleString() : 'Unknown'
const flag = (v:unknown) => v===true?'On':v===false?'Off':'Unknown'
const matchingHash = (a:unknown,b:unknown) => typeof a==='string' && /^[a-f0-9]{64}$/i.test(a) && a===b

function Details({items}:{items:[string,ReactNode][]}) {
  return <dl className="outcomes">{items.map(([key,value])=><div key={key}><dt>{key}</dt><dd>{value}</dd></div>)}</dl>
}
function historyLine(item: Fields) {
  const name=typeof item.index==='number'?'File '+item.index:'File'
  switch (item.event) {
    case 'approved': return 'Approved a batch of '+number(item.files)+' files'
    case 'resumed': return 'Reopened approved batch'
    case 'started': return name+' started '+label(item.source)+' → '+label(item.archive)
    case 'verified': return name+' verified · '+number(fields(item.proof).logical_bytes)+' original bytes · SHA-256 '+label(fields(item.proof).original_sha256)
    case 'failed': return name+' failed · '+label(item.message)
    case 'timing': return name+' · '+number(item.observed_seconds)+' s · estimated remaining '+number(item.remaining_seconds)+' s'
    case 'finished': return 'Batch finished · '+number(fields(item.summary).verified)+' verified, '+number(fields(item.summary).failed)+' failed'
    default: return typeof item.event==='string' ? item.event.replaceAll('_',' ') : 'Unrecognized journal entry'
  }
}
export function OutputLocation({path,open}:{path:string,open:(p:string)=>void}) {
  return <div className="output-location"><code>{path}</code><button onClick={()=>open(path)}>Show in folder</button></div>
}
export function OperationResult({kind,value,open,vault}:{kind:string,value:unknown,open:(p:string)=>void,vault:(id:number,offset:number,index?:number)=>void}) {
  const v=fields(value)
  if(kind==='benchmark' || kind==='duplicates') return <MeasuredReport key={kind} value={v}/>
  if(kind==='vault_restore')kind='restore'
  if(kind==='pack_model')kind='pack'
  if(['pack','restore','verify'].includes(kind)) {
    const p=fields(v.proof)
    const saved=typeof p.logical_bytes==='number' && typeof p.archive_bytes==='number' ? p.logical_bytes-p.archive_bytes : null
    return <section className="result"><h2>{kind==='pack'?'Archive saved and verified':kind==='restore'?'File restored and verified':'Archive verified'}</h2>
      <Details items={[[kind==='pack'?'Original file':'Archive checked',label(v.source)],['Original size',number(p.logical_bytes)+' bytes'],['Archive size',number(p.archive_bytes)+' bytes'],
        ...(saved===null?[]:[[saved>=0?'Archive is smaller by':'Archive is larger by',number(Math.abs(saved))+' bytes']] as [string,string][]),
        ['Verification',matchingHash(p.original_sha256,p.restored_sha256)?'Restored bytes match the original SHA-256':'Checksum unconfirmed']]}/>
      {typeof v.output==='string' && <><h3>{kind==='restore'?'Restored file':'Saved archive'}</h3><OutputLocation path={v.output} open={open}/></>}
    </section>
  }
  if(kind==='apply') return <section className="result"><h2>{v.cancelled?'Batch cancelled':v.failed?'Batch finished with errors':'Batch complete'}</h2>
    <Details items={[[ 'Verified archives',number(v.verified)],['Failed files',number(v.failed)],['Disk space reclaimed',number(v.actual_reclaimed_bytes)+' bytes']]}/>
    {fields(v.worker_limits).windows_job_verified===true && <p>Windows verified the isolated worker limits.</p>}<p>Batch engine {number(v.engine_seconds)} s · profile estimate {number(v.estimated_with_profile_seconds)} s · reused {number(v.reused)} verified archives.</p>{typeof v.worker_cpu_seconds==="number" && <p>Worker CPU {number(v.worker_cpu_seconds)} s · process transfers {number(v.process_io_bytes)} bytes · private memory at finish {number(v.process_private_bytes)} bytes</p>}<p>Originals remain in place. The output folder contains the archives and batch journal.</p><OutputLocation path={label(v.directory)} open={open}/></section>
  if(kind==='cleanup_apply')return <section className="result"><h2>File moved to Recycle Bin</h2><p>{label(v.source)} · 0 bytes reclaimed. Restore using the Recycle Bin or this verified archive.</p><OutputLocation path={label(v.output)} open={open}/></section>
  if(kind==='wof_copy')return <section className="result"><h2>Verified WOF copy</h2><p>{number(v.allocated_before)} → {number(v.allocated_after)} allocated bytes · originals retained · 0 bytes reclaimed.</p><OutputLocation path={label(v.output)} open={open}/></section>
  if(kind==='exact_jpeg'||kind==='exact_flac') return <section className="result"><h2>Exact {kind==="exact_jpeg"?"JPEG":"WAV"} reconstruction verified</h2><p>{number(v.original_bytes)} original bytes · {number(v.packed_bytes)} archive bytes. File bytes and metadata matched.</p><p>{label(v.recovery)}</p><OutputLocation path={label(v.output)} open={open}/></section>
  if(kind==='inspect_model') return <section className="result"><h2>Model header checked</h2><p>{label(v.path)}</p><Details items={[["Format",label(v.format)],["Tensors",number(v.tensors)],["Tensor bytes",number(v.tensor_bytes)],["Header bytes",number(v.header_bytes)]]}/><p>Exact .omni archival preserves model weights and metadata.</p></section>
  if(kind==='vault_files'){
    const id=Number(v.id),offset=Number(v.offset)
    return <section className="result"><h2>Recover archived files</h2><p>Each restore checks the recorded SHA-256 and requires a new destination.</p>
      <ol>{(Array.isArray(v.entries)?v.entries:[]).map(item=>{
        const file=fields(item)
        return <li key={String(file.index)}><b>{label(file.source)}</b><p><code>{label(file.output)}</code></p>
          <p>SHA-256 <code>{label(file.sha256)}</code></p>
          {file.present===true?<button onClick={()=>vault(id,offset,Number(file.index))}>Verify and restore a copy</button>:<p>Archive missing or unfinished</p>}</li>
      })}</ol>
      {offset>0 && <button onClick={()=>vault(id,offset-50)}>Previous files</button>}
      {offset+50<Number(v.total) && <button onClick={()=>vault(id,offset+50)}>Next files</button>}
    </section>
  }
  if(kind==='vault')return <section className="result"><h2>Local recovery vault</h2><p>{number(v.total)} operations. Started entries have no final result recorded.</p><ol>{(Array.isArray(v.entries)?v.entries:[]).map(item=>{const r=fields(item),d=fields(r.details);return <li key={String(r.id)}><b>{label(r.kind)} · {r.state==="started"?"Interrupted or still running":label(r.state)}</b>
    {(r.kind==="archive batch" || ((r.kind==="archive copy"||r.kind==="recycle") && typeof d.output==="string")) && <button onClick={()=>vault(Number(r.id),0)}>Review files to restore</button>}<p>{new Date(Number(r.started)*1000).toLocaleString()}</p>{["source","output","directory","journal","sha256","status","error","reversal"].map(k=>typeof d[k]==="string"?<p key={k}>{k} · <code>{String(d[k])}</code></p>:null)}</li>})}</ol></section>
  if(kind==='history') return <section className="result"><h2>Batch history</h2><p>{number(v.events)} recorded events. Most recent first.</p>{v.incomplete===true && <p>Interrupted final event. Check the saved files before resuming.</p>}
    <ol>{(Array.isArray(v.recent)?v.recent:[]).map((item,i)=><li key={i}>{historyLine(fields(item))}</li>)}</ol></section>
  if(['security_scan','security_file','defender_scan'].includes(kind)){
    const stats=fields(v.summary)
    const entries=Array.isArray(stats.detections)?stats.detections:[]
    return <section className="result"><h2>{kind==='defender_scan' ? label(v.mode)+' scan result' : kind==='security_file' ? 'File scan result' : 'Folder scan result'}</h2>
      <p>{label(v.status)}</p>
      {typeof v.source==='string' && <code>{v.source}</code>}
      <Details items={[[ 'Scanner',v.engine==='defender'?'Microsoft Defender':'ClamAV'],['Exit code',number(v.exit_code)],['Elapsed time',number(v.elapsed_seconds)+' seconds']]}/>
      {v.engine==='clamav' && <><Details items={[[ 'Signatures',number(stats.signatures)],['Files scanned',number(stats.files)],['Findings',number(stats.findings)]]}/>
      {entries.length>0 && <><p>Review reported items in your antivirus. OmniPack leaves these files in place. Showing up to 50 recent findings.</p><ul>{entries.map((entry,i)=><li key={i}><code>{label(entry)}</code></li>)}</ul></>}</>}
      {v.review_required===true && <p role="alert">Review the scan before continuing. Avoid opening flagged files.</p>}
    </section>
  }
  if(kind==='clam_update'||kind==='clam_diagnostics')return <section className="result"><h2>ClamAV diagnostics</h2><p>{label(v.available?v.version_and_signatures:v.status)}</p>{v.available===true && <p>{v.signatures_present?'Signature database detected.':'Missing definitions. Update before scanning.'}</p>}</section>
  if(kind==='defender_history')return <section className="result"><h2>Defender protection history</h2>
    <Details items={[["Quarantine actions reported",number(v.quarantine_events)],["Events to review",number(v.needs_review)]]}/>
    <p>Up to 100 recent events. Use Windows Security to check current quarantine contents and manage items.</p>
    {Array.isArray(v.records)&&v.records.length?<ol>{v.records.map((r,i)=>{
      const row=fields(r)
      return <li key={i}><b>{label(row.status_label)}</b> · {label(row.Time)}
        <p>Threat {String(row.ThreatID??"unknown")} · status {number(row.ThreatStatusID)} · action {row.ActionSuccess===true?"succeeded":row.ActionSuccess===false?"failed":"unknown"}</p>
        {row.needs_review===true && <p>Review in Windows Security{row.ThreatStatusErrorCode?" · error "+String(row.ThreatStatusErrorCode):""}</p>}
      </li>
    })}</ol>:<p>Defender returned no detection records.</p>}</section>
  if(kind==='defender_status') return <section className="result"><h2>Microsoft Defender status</h2>
    <Details items={[[ 'Antivirus',flag(v.AntivirusEnabled)],['Real-time protection',flag(v.RealTimeProtectionEnabled)],['Defender service',flag(v.AMServiceEnabled)],
      ['Last quick scan',typeof v.QuickScanAge==='number'&&v.QuickScanAge<65535?number(v.QuickScanAge)+' days ago':'No date reported'],['Last full scan',typeof v.FullScanAge==='number'&&v.FullScanAge<65535?number(v.FullScanAge)+' days ago':'No date reported'],['Definition version',label(v.AntivirusSignatureVersion)],['Definition age',number(v.AntivirusSignatureAge)+' days'],['Definitions out of date',v.DefenderSignaturesOutOfDate===true?'Yes':v.DefenderSignaturesOutOfDate===false?'No':'Unknown']]}/></section>
  if(kind==='native_apply') {
    const change=fields(v.change),after=fields(change.after),before=fields(change.before)
    return <section className="result"><h2>{after.compressed?'NTFS compression applied':'NTFS compression removed'}</h2>
      <Details items={[[ 'Disk allocation before',number(before.allocated_bytes)+' bytes'],['Disk allocation after',number(after.allocated_bytes)+' bytes'],['File contents',matchingHash(change.sha256,change.restored_sha256)?'SHA-256 verified':'Checksum unconfirmed']]}/>
      <h3>Operation journal</h3><OutputLocation path={label(v.journal)} open={open}/></section>
  }
  return null
}
