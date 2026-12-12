// Render fixture responses in isolation. No Windows command or real history access.
import { build } from 'esbuild'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'
import assert from 'node:assert/strict'
import { renderToStaticMarkup } from 'react-dom/server'
import { createElement } from 'react'

const source=fileURLToPath(new URL('../src/OperationResult.tsx',import.meta.url))
const {outputFiles}=await build({entryPoints:[source],platform:'node',format:'cjs',jsx:'automatic',
  bundle:true,write:false,external:['react','react-dom']})
const mod={exports:{}}
new Function('module','exports','require',outputFiles[0].text)(mod,mod.exports,createRequire(import.meta.url))
const render=(kind,value)=>renderToStaticMarkup(createElement(mod.exports.OperationResult,{kind,value}))
const records=[
  {Time:'2026-12-01',ThreatID:42,ThreatStatusID:3,status_label:'Quarantined',ActionSuccess:true},
  {Time:'2026-12-02',ThreatID:43,ThreatStatusID:102,status_label:'Quarantine failed',ActionSuccess:false,ThreatStatusErrorCode:5,needs_review:true}
]
const page=render('defender_history',{quarantine_events:1,needs_review:1,records})
for(const s of ['Quarantined','Quarantine failed','action failed','action succeeded','error 5','Windows Security'])assert.ok(page.includes(s),s)
assert.ok(!/<button/.test(page),'History must never execute remediation')
assert.match(render('defender_history',{records:[]}),/no detection records/)
for(const mode of ['quick','full']){
  const report=render('defender_scan',{engine:'defender',mode,elapsed_seconds:5,exit_code:2,
    status:'Detection or incomplete scan',review_required:true})
  assert.match(report,/role="alert"/)
  assert.ok(report.includes(mode+' scan result') && report.includes('incomplete scan'))
}
console.log('Defender review rendered empty, quarantined and failed cases and both system scan result fixtures.')
