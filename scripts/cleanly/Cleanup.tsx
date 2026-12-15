import {useEffect,useMemo,useRef,useState} from 'react';
import type {JunkCategory} from '../../shared/types';
import {useStore} from '../state';
import {Icon} from '../components/Icon';
import {api} from '../api';
import {formatBytes as fmt, shortPath} from '../lib/format';
import './atlas.css';

const colors=['#bf9eff','#7ba8ff','#55d6c0','#f6b86a','#ed91c0','#82c6ef','#d6d568','#ff8c83'];
const num=(n:number)=>n.toLocaleString('en-US');
const rows=(c:JunkCategory)=>c.files??[];
type Choice='all'|'selected'|'bin';
function Check({n,total,toggle,label}:{n:number;total:number;toggle:()=>void;label:string}){
 return <input type="checkbox" className="check" aria-label={label} disabled={!total} checked={!!total&&n===total}
   ref={el=>{if(el)el.indeterminate=n>0&&n<total}} onChange={toggle}/>;
}
export default function Cleanup(){
 const {junk,smartScan,progress,scanning,cleaning,cleanJunk,system,toast}=useStore();
 const [selected,pick]=useState(new Set<number>());
 const [detail,open]=useState('');
 const [query,search]=useState('');
 const [page,move]=useState(0);
 const [confirm,ask]=useState<Choice|null>(null);
 const [message,note]=useState('');
 const list=useRef<HTMLDivElement>(null);
 const dialog=useRef<HTMLDialogElement>(null);
 const groups=useMemo(()=> (junk??[]).filter(c=>c.id!=='recycle-bin').sort((a,b)=>b.size-a.size),[junk]);
 const bin=junk?.find(c=>c.id==='recycle-bin');
 const all=useMemo(()=>groups.flatMap(rows),[groups]);
 const safe=useMemo(()=>new Set(groups.filter(c=>c.safe).flatMap(rows).map(f=>f.key)),[groups]);
 useEffect(()=>{pick(safe);ask(null);open('');search('');move(0)},[safe]);
 useEffect(()=>{if(confirm)dialog.current?.showModal();else dialog.current?.close()},[confirm]);
 const current=groups.find(c=>c.id===detail);
 const filter=query.trim().toLowerCase();
 const matching=useMemo(()=>{
   if(!current)return all;
   const files=rows(current);
   return filter?files.filter(f=>f.path.toLowerCase().includes(filter)):files;
 },[current,filter,all]);
 // Progress updates and search keystrokes don't change the selection across categories.
 const {counts,amount}=useMemo(()=>{
   let amount=0;
   const counts=groups.map(c=>{
     let count=0;
     for(const f of rows(c))if(selected.has(f.key)){count++;amount+=f.size}
     return count;
   });
   return {counts,amount};
 },[groups,selected]);
 const bytes=groups.reduce((n,c)=>n+c.size,0);
 const active=useMemo(()=>matching===all?selected.size:
   matching.reduce((n,f)=>n+Number(selected.has(f.key)),0),[all,matching,selected]);
 const busy=scanning||cleaning;
 const set=(files:typeof all,on:boolean)=>pick(old=>{const s=new Set(old);for(const f of files)if(on)s.add(f.key);else s.delete(f.key);return s});
 const go=(id:string)=>{open(id);move(0);search('');list.current?.scrollTo(0,0)};
 useEffect(()=>{
   const key=(e:KeyboardEvent)=>{
     if(busy||confirm||e.target instanceof HTMLInputElement && e.target.type==='search')return;
     if(e.ctrlKey&&e.key.toLowerCase()==='a'){e.preventDefault();set(matching,true)}
     if(e.key==='Escape'&&current)go('');
   };
   window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);
 },[matching,busy,confirm,current]);
 const scan=()=>{note('');go('');void smartScan()};
 const targets=useMemo(()=>confirm==='all'?all:confirm==='selected'?all.filter(f=>selected.has(f.key)):[],[confirm,all,selected]);
 const categories=groups.filter((c,i)=>confirm==='all'?c.count:counts[i]);
 const run=async()=>{
   const isBin=confirm==='bin';
   ask(null);
   const r=await cleanJunk(isBin?['recycle-bin']:categories.map(c=>c.id),isBin?undefined:targets.map(f=>f.key));
   if(r)note(num(r.removed)+' deleted · '+fmt(r.freed)+' freed'+(r.failed?' · '+num(r.failed)+' skipped':''));
 };
 let offset=0;
 const segments=groups.map((c,i)=>{const start=offset;offset+=100*c.size/(bytes||1);return colors[i%colors.length]+' '+start+'% '+offset+'%'}).join(',');
 const pct=progress?.total?100*progress.done/progress.total:0;
 const perPage=100;
 return <section className="ac">
  <header><div><h1>Cleanup</h1><p>{message||'Review files by category before deleting them permanently.'}</p></div>
    {(busy||junk)&&<button className="btn primary" disabled={busy} onClick={scan}><Icon name="scan"/>{scanning?'Scanning…':'Scan all'}</button>}</header>
  {busy||!junk?<div className="ac-start"><div className={'ac-orbit '+(busy?'spin':'')}><Icon name="broom"/></div>
    <h2>{busy?(progress?.phase??(cleaning?'Cleaning…':'Scanning…')):'Find space to reclaim'}</h2>
    {busy?<><progress max={100} value={pct}/><p>{progress?.current||'Checking your computer'}</p></>:<>
    <p>Check temporary files, browser and app caches, old downloads, crash reports, update files and developer caches.</p>
    <button className="btn primary" onClick={scan}>Scan all</button></>}</div>:
  <>
    {!current?<div className="ac-summary">
     <div className="ac-ring" style={{background:bytes?'conic-gradient('+segments+')':'var(--line)'}}><span><Icon name="broom"/></span></div>
     <div><small>RECLAIMABLE</small><strong>{fmt(bytes)}</strong><p>{num(all.length)} files · {groups.filter(c=>c.count).length} {groups.filter(c=>c.count).length===1?'category':'categories'}</p></div>
     <div className="ac-legend">{groups.filter(c=>c.size).slice(0,3).map((c,i)=><button key={c.id} onClick={()=>go(c.id)}><i style={{background:colors[i]}}/>{c.name}<b>{fmt(c.size)}</b></button>)}</div>
    </div>:<div className="ac-detail"><button className="btn small" onClick={()=>go('')}>‹ Report</button>
      <div><h2>{current.name}</h2><p>{num(current.count)} files · {fmt(current.size)}</p></div>
      <input type="search" placeholder="Filter by name or path" value={query} onChange={e=>{search(e.target.value);move(0);list.current?.scrollTo(0,0)}}/></div>}
    <div className="ac-tools">
     <Check label="Select all files" total={matching.length} n={active} toggle={()=>set(matching,active!==matching.length)}/>
     <b>{current?num(matching.length)+' files':'Scan report'}</b>
     <button onClick={()=>set(matching,true)}>{query?'Select matches':'Select all'}</button>
     {!current&&<button onClick={()=>pick(safe)}>Safe only</button>}
     <button onClick={()=>set(matching,false)}>Clear selection</button>
    </div>
    <div className="ac-list" ref={list}>
    {current?<>
     {matching.slice(page*perPage,(page+1)*perPage).map(f=><div className="ac-file" key={f.key}>
      <Check n={Number(selected.has(f.key))} total={1} toggle={()=>set([f],!selected.has(f.key))} label={f.path}/>
      <button title={f.path} onClick={()=>set([f],!selected.has(f.key))}><b>{f.path.split('\\').pop()}</b><p>{shortPath(f.path,system?.homeDir)}</p></button>
      <time>{new Date(f.modified).toLocaleDateString()}</time><b>{fmt(f.size)}</b>
      <button title="Show in folder" onClick={()=>api.revealPath(f.path).catch(()=>toast('Could not show file','err'))}>↗</button></div>)}
     {!matching.length&&<p>No matching files</p>}</>:
     <>{groups.map((c,i)=><div key={c.id} className="ac-group">
       <Check label={c.name} total={c.count} n={counts[i]} toggle={()=>set(rows(c),counts[i]!==c.count)}/>
       <button onClick={()=>go(c.id)} disabled={!c.count} title={c.description}>
        <span className="ac-symbol" style={{color:colors[i]}}><Icon name={c.icon}/></span>
        <div><b>{c.name}</b><p>{c.partial?'Partial scan · ':''}{num(c.count)} files{counts[i]?' · '+num(counts[i])+' selected':''}{c.id==='old-downloads'?' · 30+ days':''}</p></div>
        <em className={c.safe?'safe':''}>{c.safe?'Safe':'Review'}</em><strong>{fmt(c.size)}</strong><span>›</span>
       </button></div>)}
       {bin&&<div className="ac-bin">Recycle Bin · {fmt(bin.size)} · excluded from Clean all
        <button disabled={!bin.count} onClick={()=>ask('bin')}>Empty bin</button></div>}</>}
    </div>
    {current&&matching.length>perPage&&<div className="ac-pages">{['Previous','Next'].map((label,i)=><button key={label} disabled={i?(page+1)*perPage>=matching.length:!page} onClick={()=>{move(page+(i?1:-1));list.current?.scrollTo(0,0)}}>{label}</button>)} Page {page+1} / {Math.ceil(matching.length/perPage)}</div>}
    <footer><div><b>{fmt(amount)} selected</b><p>{num(selected.size)} of {num(all.length)} files · all categories</p></div>
      <button className="btn" disabled={!selected.size} onClick={()=>ask('selected')}>Clean selected</button>
      <button className="btn primary" disabled={!all.length} onClick={()=>ask('all')}><Icon name="broom"/>Clean all</button></footer>
  </>}
  <dialog ref={dialog} onCancel={()=>ask(null)}>
    <h2>{confirm==='bin'?'Empty the Recycle Bin?':'Permanently delete '+num(targets.length)+' files?'}</h2>
    {confirm!=='bin'&&<strong>{fmt(confirm==='all'?bytes:amount)} · {categories.length} categories</strong>}
    <p>{confirm==='bin'?'All items currently in the bin will be permanently removed.':confirm==='all'?'All categories, including unchecked files.':'Only the selected files will be removed.'} This cannot be undone.</p>
    {confirm!=='bin'&&categories.map(c=><div key={c.id}>{c.name}<b>{num(confirm==='all'?c.count:counts[groups.indexOf(c)])} files</b></div>)}
    <footer><button className="btn" autoFocus onClick={()=>ask(null)}>Cancel</button><button className="btn danger" disabled={busy} onClick={()=>void run()}>Delete permanently</button></footer>
  </dialog>
 </section>
}
