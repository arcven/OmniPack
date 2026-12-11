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
    case 'started': return 'Started '+label(item.source)+' → '+label(item.archive)
    case 'verified': return name+' verified · '+number(fields(item.proof).logical_bytes)+' original bytes'
    case 'failed': return name+' failed · '+label(item.message)
    case 'finished': return 'Batch finished · '+number(fields(item.summary).verified)+' verified, '+number(fields(item.summary).failed)+' failed'
    default: return typeof item.event==='string' ? item.event.replaceAll('_',' ') : 'Unrecognized journal entry'
  }
}
export function OutputLocation({path,open}:{path:string,open:(p:string)=>void}) {
  return <div className="output-location"><code>{path}</code><button onClick={()=>open(path)}>Show in folder</button></div>
}
export function OperationResult({kind,value,open}:{kind:string,value:unknown,open:(p:string)=>void}) {
  const v=fields(value)
  if(kind==='benchmark' || kind==='duplicates') return <MeasuredReport key={kind} value={v}/>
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
    <p>Originals remain in place. The output folder contains the archives and batch journal.</p><OutputLocation path={label(v.directory)} open={open}/></section>
  if(kind==='history') return <section className="result"><h2>Batch history</h2><p>{number(v.events)} recorded events. Most recent first.</p>
    <ol>{(Array.isArray(v.recent)?v.recent:[]).map((item,i)=><li key={i}>{historyLine(fields(item))}</li>)}</ol></section>
  if(kind==='security_scan') return <section className="result"><h2>Folder scan result</h2><p>{label(v.status)}</p>
    <Details items={[[ 'Scanner',v.engine==='defender'?'Microsoft Defender':'ClamAV'],['Exit code',number(v.exit_code)],['Elapsed time',number(v.elapsed_seconds)+' seconds']]}/></section>
  if(kind==='defender_status') return <section className="result"><h2>Microsoft Defender status</h2>
    <Details items={[[ 'Antivirus',flag(v.AntivirusEnabled)],['Real-time protection',flag(v.RealTimeProtectionEnabled)],['Defender service',flag(v.AMServiceEnabled)],
      ['Definition version',label(v.AntivirusSignatureVersion)],['Definition age',number(v.AntivirusSignatureAge)+' days'],['Definitions out of date',v.DefenderSignaturesOutOfDate===true?'Yes':v.DefenderSignaturesOutOfDate===false?'No':'Unknown']]}/></section>
  if(kind==='native_apply') {
    const change=fields(v.change),after=fields(change.after),before=fields(change.before)
    return <section className="result"><h2>{after.compressed?'NTFS compression applied':'NTFS compression removed'}</h2>
      <Details items={[[ 'Disk allocation before',number(before.allocated_bytes)+' bytes'],['Disk allocation after',number(after.allocated_bytes)+' bytes'],['File contents',matchingHash(change.sha256,change.restored_sha256)?'SHA-256 verified':'Checksum unconfirmed']]}/>
      <h3>Operation journal</h3><OutputLocation path={label(v.journal)} open={open}/></section>
  }
  return null
}
