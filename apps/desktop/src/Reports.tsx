import {useState} from "react";

type Benchmark={sample_bytes:number,source_bytes:number,measurements:{codec:string,payload_bytes:number,encode_ms:number,decode_verify_ms:number,verified:boolean}[]};
type DuplicateReport={groups:{sha256:string,logical_bytes_each:number,paths:string[]}[],failed:number};
export function BenchmarkTable({report}:{report:Benchmark}){
  return <section><h2>Measured sample</h2><p>{report.sample_bytes.toLocaleString()} of {report.source_bytes.toLocaleString()} bytes · one in-memory trial per codec</p>
    <table><thead><tr><th>Codec</th><th>Payload bytes</th><th>Encode</th><th>Decode and verify</th><th>SHA-256</th></tr></thead>
    <tbody>{report.measurements.map(r=><tr key={r.codec}><td>{r.codec.toUpperCase()}</td><td>{r.payload_bytes.toLocaleString()}</td><td>{r.encode_ms.toFixed(2)} ms</td><td>{r.decode_verify_ms.toFixed(2)} ms</td><td>{r.verified?"Matched":"Mismatch"}</td></tr>)}</tbody></table></section>
}
export function DuplicateTable({report}:{report:DuplicateReport}){
  const [offset,setOffset]=useState(0);
  return <section><h2>{report.groups.length} matching groups</h2><p>{report.failed} unreadable candidates. Equal-size files are grouped by whole-file SHA-256.</p>
    {report.groups.slice(offset,offset+30).map(g=><details key={g.sha256}><summary>{g.paths.length} files · {g.logical_bytes_each.toLocaleString()} bytes each · {g.sha256.slice(0,12)}…</summary>
    <ul>{g.paths.slice(0,50).map(p=><li key={p}><code>{p}</code></li>)}</ul>{g.paths.length>50&&<p>Export the report for all {g.paths.length} paths.</p>}</details>)}
    {report.groups.length>30&&<div className="actions"><button disabled={!offset} onClick={()=>setOffset(offset-30)}>Previous groups</button><button disabled={offset+30>=report.groups.length} onClick={()=>setOffset(offset+30)}>Next groups</button></div>}</section>
}
export function MeasuredReport({value}:{value:unknown}){
  if(typeof value!=="object"||value===null)return null;
  if("measurements" in value && Array.isArray(value.measurements))return <BenchmarkTable report={value as Benchmark}/>;
  if("groups" in value && Array.isArray(value.groups))return <DuplicateTable report={value as DuplicateReport}/>;
  return null;
}
