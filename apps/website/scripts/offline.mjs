// Build a single-file edition of the same lab for offline local use.
import { build } from 'esbuild'
import { createHash } from 'node:crypto'
import { readFile, writeFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const base = fileURLToPath(new URL('../', import.meta.url))
const target = process.argv[2]
if (!target) throw Error('Usage: node scripts/offline.mjs DESTINATION.html')
const common = { absWorkingDir: base, bundle:true, minify:true, write:false, format:'iife', target:'es2022', legalComments:'inline' }
const worker = (await build({...common, entryPoints:['src/lab.worker.mjs']})).outputFiles[0].text
const assets = await build({...common, entryPoints:['src/main.tsx'], jsx:'automatic', outfile:'app.js',
  define:{'process.env.NODE_ENV':'"production"'},
  plugins:[{ name:'local-worker',setup(plugin){
    plugin.onLoad({filter:/createLabWorker\.ts$/},()=>({contents:
      'export function createLabWorker(){const url=URL.createObjectURL(new Blob(['+JSON.stringify(worker)+'],{type:"text/javascript"}));try{return new Worker(url)}finally{URL.revokeObjectURL(url)}}'}))
  }}]})
const logo='data:image/svg+xml;base64,'+(await readFile(resolve(base,'public/mark.svg'))).toString('base64')
const shot='data:image/png;base64,'+(await readFile(resolve(base,'public/desktop-scan.png'))).toString('base64')
const script=assets.outputFiles.find(f=>f.path.endsWith('.js')).text.replaceAll('./mark.svg',logo).replaceAll('./desktop-scan.png',shot).replace(/<\/script/gi,'<\\/script')
const style=assets.outputFiles.find(f=>f.path.endsWith('.css')).text
const hash=s=>"'sha256-"+createHash('sha256').update(s).digest('base64')+"'"
const policy="default-src 'none'; script-src "+hash(script)+"; style-src "+hash(style)+"; img-src data: blob:; worker-src blob:; connect-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'"
const notices=(await readFile(resolve(base,'public/THIRD-PARTY.txt'),'utf8')).replaceAll('--','—')
const html='<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="'+policy+'"><title>OmniPack · Local storage intelligence</title><link rel="icon" href="'+logo+'"><style>'+style+'</style></head><body><a class="skip" href="#lab">Skip to compression lab</a><div id="root"></div><script>'+script+'</script><!--'+notices+'--></body></html>'
await writeFile(resolve(target),html)
console.log('Offline lab built:', Buffer.byteLength(html), 'bytes')
