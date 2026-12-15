
// The renderer submits only opaque row numbers from the last completed scan.
type Entry = {key:number; path:string; size:number; modified:number; root:string; identity:string; category:string};
let report = new Map<number,Entry>();
let serial = 0;
let busy = false;
let binOffered = false;
export async function scanJunk(progress:Progress):Promise<JunkCategory[]> {
  if (busy) throw Error('A scan or cleanup is already running.');
  busy=true;
  try {
    const next = new Map<number,Entry>();
    const seen = new Set<string>();
    const groups:JunkCategory[]=[];
    const defs=platformDefs();
    for (const [i,d] of defs.entries()) {
      const tick=(current?:string)=>progress({task:'junk',phase:d.name,done:i,total:defs.length,current});
      tick();
      const files:NonNullable<JunkCategory['files']>=[];
      const c:JunkCategory={id:d.id,name:d.name,icon:d.icon,description:d.description,safe:d.safe,size:0,count:0,locations:[],files};
      groups.push(c);
      if(d.kind==='recycle'){ Object.assign(c,await measureRecycleBin()); continue; }
      const download=d.kind==='downloads';
      try {
        const roots=download ? await dirs([knownFolder('downloads')]) : await d.roots?.() ?? [];
        const before=Date.now()-(download?OLD_DOWNLOAD_MS:d.keepNewerThanMs??0);
        for(const root of roots){
          const base=await fsp.realpath(root.path);
          if(!samePath(base,root.path)||path.parse(base).root===base||samePath(base,home())){ c.partial=true;continue; }
          const exclude=new Set(root.exclude?.map(lower));
          c.locations.push(displayPath(base));
          const stats=await walk(base,{
            maxEntries:SCAN_CAP,
            skipDir:(_p,name,depth)=>depth===1 && (download || exclude.has(lower(name))),
            onTick:(_n,p)=>tick(displayPath(p)),
            onFile:f=>{
              if(!f.identity?.endsWith(':1')||!f.size||seen.has(lower(f.path)))return;
              if(f.depth===1 && exclude.has(lower(f.name)))return;
              if(download && (DOWNLOAD_IGNORE.has(lower(f.name))||!isSafeUserPath(f.path)))return;
              if(Math.max(f.mtimeMs,f.birthtimeMs,download?f.atimeMs:0)>=before)return;
              seen.add(lower(f.path));
              const row={key:++serial,path:f.path,size:f.size,modified:f.mtimeMs};
              next.set(row.key,{...row,identity:f.identity,root:base,category:d.id});
              files.push(row);
              c.size+=f.size;
              c.count++;
            }
          });
          if(stats.truncated)c.partial=true;
        }
      } catch { c.partial=true; }
      files.sort((a,b)=>b.size-a.size);
    }
    report=next;
    binOffered=groups.some(c=>c.id==='recycle-bin'&&c.count>0);
    return groups;
  } finally { busy=false; }
}

export async function cleanJunk(ids:string[],progress:Progress,selection?:number[]):Promise<CleanResult>{
  if(busy||!Array.isArray(ids))throw Error('Wait for the current scan.');
  busy=true;
  try{
    if(ids.length===1 && ids[0]==='recycle-bin' && binOffered && !selection){
      binOffered=false;
      const r=await emptyRecycleBin();
      return {freed:r.freed,removed:r.removed,failed:r.ok?0:1,skipped:r.ok?[]:['Some items could not be removed']};
    }
    const safe=new Set(platformDefs().filter(d=>d.safe).map(d=>d.id));
    const rows=selection===undefined ? [...report.values()].filter(r=>safe.has(r.category)&&ids.includes(r.category))
      : [...new Set(selection)].map(key=>{
        const row=report.get(key);
        if(!row||!ids.includes(row.category))throw Error('Report changed. Scan again.');
        return row;
      });
    const result:CleanResult={freed:0,removed:0,failed:0,skipped:[]};
    let done=0;
    await mapLimit(rows,8,async r=>{
      try{
        const real=await fsp.realpath(r.path);
        if(!samePath(real,r.path)||!isInside(r.root,real))throw Error();
        const st=await fsp.lstat(real);
        if(!st.isFile()||st.isSymbolicLink()||st.nlink!==1||st.size!==r.size||st.mtimeMs!==r.modified||
          [st.dev,st.ino,st.ctimeMs,st.nlink].join(':')!==r.identity)throw Error();
        await fsp.unlink(real);
        report.delete(r.key);
        result.freed+=r.size;result.removed++;
      }catch{result.failed++;}
      done++;
      if(done%100===0||done===rows.length)progress({task:'clean',phase:'Deleting selected files',done,total:rows.length});
    });
    if(result.failed)result.skipped.push(result.failed+' changed, protected or in use');
    return result;
  }finally{busy=false;}
}
