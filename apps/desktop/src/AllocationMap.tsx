import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type Folder = {path:string,logical:number,allocated:number,files:number};
type Branches = Folder & {children:Folder[],count:number,direct_allocated:number,direct_files:number,direct_logical:number};
type Tile = {name:string,bytes:number,path?:string};
type Rect = {x:number,y:number,w:number,h:number};
const label=(path:string)=>path.split(/[\\/]/).filter(Boolean).at(-1)||path;
const size=(n:number)=>n.toLocaleString()+" B";

// Binary space partitioning preserves area exactly at each split.
function layout(items:Tile[],box:Rect):Array<Tile&Rect> {
  if(!items.length)return [];
  if(items.length===1)return [{...items[0],...box}];
  const total=items.reduce((n,item)=>n+item.bytes,0);
  let cut=1,part=items[0].bytes;
  while(cut<items.length-1 && Math.abs(total/2-part-items[cut].bytes)<Math.abs(total/2-part)){
    part+=items[cut++].bytes;
  }
  const share=part/total;
  const first={...box},second={...box};
  if(box.w>=box.h){first.w*=share;second.x+=first.w;second.w-=first.w;}
  else{first.h*=share;second.y+=first.h;second.h-=first.h;}
  return [...layout(items.slice(0,cut),first),...layout(items.slice(cut),second)];
}

export function AllocationMap(){
  const [trail,setTrail]=useState<string[]>([]),[offset,setOffset]=useState(0);
  const [data,setData]=useState<Branches>(),[error,setError]=useState("");
  useEffect(()=>{
    let active=true;setData(undefined);setError("");
    invoke<Branches>("folders",{parent:trail.at(-1)??null,offset}).then(v=>{if(active)setData(v);})
      .catch(e=>{if(active)setError(String(e));});
    return ()=>{active=false;};
  },[trail,offset]);
  function open(next:string[]){setOffset(0);setTrail(next);}
  if(error)return <p role="alert">{error}</p>;
  const tiles:Tile[]=data?.children.map(f=>({name:label(f.path),bytes:f.allocated,path:f.path}))??[];
  if(data){
    if(data.direct_allocated)tiles.push({name:"Files in this folder",bytes:data.direct_allocated});
    const rest=data.allocated-tiles.reduce((n,t)=>n+t.bytes,0);
    if(rest>0)tiles.push({name:"Folders on other pages",bytes:rest});
  }
  return <section aria-label="Folder allocation"><h2>Folder allocation</h2>
    <nav aria-label="Folder breadcrumbs"><button onClick={()=>open([])}>All selected roots</button>
    {trail.map((p,i)=><button key={p} onClick={()=>open(trail.slice(0,i+1))}>{label(p)}</button>)}</nav>
    {data && <><p>{size(data.allocated)} allocated · {size(data.logical)} logical · {data.files.toLocaleString()} files</p>
    {data.allocated>0 && <div className="allocation-map" aria-label="Area represents allocated bytes">
    {layout(tiles.filter(t=>t.bytes>0),{x:0,y:0,w:100,h:100}).map((t,i)=>{
      const style={left:t.x+"%",top:t.y+"%",width:t.w+"%",height:t.h+"%",backgroundColor:["#244764","#245845","#664f34","#51456b"][i%4]};
      const title=t.name+" · "+size(t.bytes);
      return t.path?<button key={t.path} style={style} title={title} aria-label={title} onClick={()=>open([...trail,t.path!])}>{t.name}</button>:
        <span key={t.name} style={style} title={title}>{t.name}</span>;
    })}</div>}
    <details><summary>Folder sizes and navigation</summary>
      {data.children.map(f=><p key={f.path}><button onClick={()=>open([...trail,f.path])}>{f.path}</button> {size(f.allocated)} allocated · {size(f.logical)} logical</p>)}
      <p>Files directly in this folder · {data.direct_files} files · {size(data.direct_allocated)} allocated · {size(data.direct_logical)} logical</p></details>
    {data.count>64 && <div><button disabled={!offset} onClick={()=>setOffset(offset-64)}>Previous folders</button> {offset+1}–{Math.min(offset+64,data.count)} of {data.count} <button disabled={offset+64>=data.count} onClick={()=>setOffset(offset+64)}>Next folders</button></div>}</>}
  </section>;
}
