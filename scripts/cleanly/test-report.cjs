// Run after build.py. No real cleanup roots, real home folders or shell calls.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const stage = path.resolve(__dirname, '../../target/cleanly-ui');
const esbuild = require(path.join(stage,'node_modules/esbuild'));
const dir=fs.mkdtempSync(path.join(stage,'test-'));
const cache=path.join(dir,'Cache'), downloads=path.join(dir,'Downloads');
for (const d of [cache,downloads]) fs.mkdirSync(d);
const original=fs.readFileSync(path.join(stage,'electron/services/junk.ts'),'utf8');
const from=original.indexOf('function platformDefs()'),to=original.indexOf('const lower =',from);
assert(from>0&&to>from);
const code=original.slice(0,from)+
  "function platformDefs():Def[]{return [{id:'test',name:'Fixture',safe:true,kind:'cache',roots:async()=>[{path:"+JSON.stringify(cache)+"}]},oldDownloadsDef('bin')];}\n"+
  original.slice(to);
async function test(){
 const file=path.join(dir,'isolated.cjs');
 await esbuild.build({stdin:{contents:code,loader:'ts',resolveDir:path.join(stage,'electron/services')},
   platform:'node',bundle:true,outfile:file,plugins:[{name:'isolate',setup(build){
     build.onResolve({filter:/^electron$/},()=>({path:'electron',namespace:'fixture'}));
     build.onLoad({filter:/.*/,namespace:'fixture'},()=>({contents:'export const shell={};export const app={getPath:()=>'+JSON.stringify(downloads)+'}'}));
   }}]});
 const {scanJunk,cleanJunk}=require(file);
 const write=(base,name,body='test')=>fs.writeFileSync(path.join(base,name),body);
 for(let i=0;i<205;i++)write(cache,'file'+i);
 write(downloads,'old');
 const scan=()=>scanJunk(()=>{});
 const clean=keys=>cleanJunk(['test','old-downloads'],()=>{},keys);
 const realNow=Date.now;
 Date.now=()=>realNow()+40*86400000;
 const groups=await scan();
 assert.deepEqual(groups.map(g=>g.count),[205,1]);
 const list=groups.flatMap(g=>g.files);
 assert(list.every(f=>path.dirname(f.path)===cache||path.dirname(f.path)===downloads));
 const keys=list.map(f=>f.key);
 await assert.rejects(clean([-1]));
 assert.equal((await clean(keys.slice(0,1))).removed,1);
 await assert.rejects(clean(keys.slice(0,1)));
 write(cache,'after');
 fs.appendFileSync(list[1].path,'changed');
 const r=await clean(keys.slice(1));
 assert.deepEqual([r.removed,r.failed,r.freed],[204,1,816]);
 assert.deepEqual(fs.readdirSync(downloads),[]);
 assert.equal(fs.readdirSync(cache).length,2);
 await scan();
 await assert.rejects(clean(keys));
 console.log('PASS: multi-page selection, permanent cleanup, old downloads, stale IDs, new and changed files.');
}
test().catch(e=>{console.error(e);process.exitCode=1});
