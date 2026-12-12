import { collectBounded, hashBytes } from './codec.mjs'
const table=Uint32Array.from({length:256},(_,v)=>{for(let i=0;i<8;i++)v=v&1?(v>>>1)^0xedb88320:v>>>1;return v>>>0})
function crc(data){let v=0xffffffff;for(const b of data)v=(v>>>8)^table[(v^b)&255];return (v^0xffffffff)>>>0}
function number(n){const b=new Uint8Array(4);new DataView(b.buffer).setUint32(0,n);return b}
export async function optimizePng(file){
  if(file.size>64*1024*1024)throw Error('PNG optimization supports inputs up to 64 MiB. Exact archive can stream larger files.')
  const bytes=new Uint8Array(await file.arrayBuffer()),view=new DataView(bytes.buffer)
  if(![137,80,78,71,13,10,26,10].every((b,i)=>bytes[i]===b))throw Error('Invalid PNG signature.')
  const parts=[bytes.subarray(0,8)],idats=[]
  let offset=8,expected=0,marker=-1,ended=false,closed=false,chunks=0
  while(offset+12<=bytes.length){
    if(++chunks>65536)throw Error('PNG chunk count exceeds the inspection budget.')
    const length=view.getUint32(offset),end=offset+12+length
    if(end>bytes.length)throw Error('Truncated PNG chunk.')
    const type=String.fromCharCode(...bytes.subarray(offset+4,offset+8))
    if(crc(bytes.subarray(offset+4,end-4))!==view.getUint32(end-4))throw Error('PNG checksum mismatch.')
    if(offset===8 && type!=='IHDR')throw Error('Invalid PNG header.')
    if(type==='IHDR'){
      if(offset!==8||length!==13)throw Error('Invalid PNG header.')
      const width=view.getUint32(offset+8),height=view.getUint32(offset+12),depth=bytes[offset+16],color=bytes[offset+17]
      const channels=({0:1,2:3,3:1,4:2,6:4})[color]
      if(!width||!height||!channels||depth!==8||bytes.slice(offset+18,offset+21).some(Boolean))throw Error('Choose a non-interlaced, 8-bit PNG or use exact archive.')
      expected=(1+width*channels)*height
      if(expected>128*1024*1024)throw Error('Decoded PNG exceeds the optimization budget. Use exact archive.')
    }
    if(type==='acTL')throw Error('Animated PNG requires exact archive.')
    if(type==='IDAT'){
      if(closed)throw Error('Discontinuous PNG image data.')
      if(marker<0)marker=parts.length
      idats.push(bytes.subarray(offset+8,end-4))
    }else{
      if(marker>=0)closed=true
      parts.push(bytes.subarray(offset,end))
      if(type==='IEND'){if(length!==0||end!==bytes.length)throw Error('Invalid PNG ending.');ended=true;break}
    }
    offset=end
  }
  if(!ended||marker<0)throw Error('Incomplete PNG.')
  const inflate=blob=>collectBounded(blob.stream().pipeThrough(new DecompressionStream('deflate')),expected)
  const raw=await inflate(new Blob(idats))
  if(raw.length!==expected)throw Error('Unexpected PNG scanline length.')
  const encoded=await new Response(new Blob([raw]).stream().pipeThrough(new CompressionStream('deflate'))).arrayBuffer()
  if(await hashBytes(raw)!==await hashBytes(await inflate(new Blob([encoded]))))throw Error('PNG scanline verification failed.')
  const payload=new Uint8Array(4+encoded.byteLength);payload.set([73,68,65,84]);payload.set(new Uint8Array(encoded),4)
  parts.splice(marker,0,number(encoded.byteLength),payload,number(crc(payload)))
  return new Blob(parts,{type:'image/png'})
}
