"""Build a private Atlas panel from the locally supplied Cleanly 0.2.0 tree."""
import json, shutil, subprocess, sys
from pathlib import Path
here=Path(__file__).resolve().parent
target=here.parents[1]/'target'
src=Path(sys.argv[1]).resolve()
assert sys.argv[2] in ('debug','release')
out=target/sys.argv[2]/'Cleanly'
stage=target/'cleanly-ui'
pkg=json.loads((src/'package.json').read_text(encoding='utf8'))
assert pkg['name']=='cleanly' and pkg['version']=='0.2.0'
for name in ('src','electron','shared'):
    shutil.copytree(src/name,stage/name,dirs_exist_ok=True)
(stage/'scripts').mkdir(exist_ok=True)
for name in ('scripts/build-electron.mjs','package.json','tsconfig.json','tsconfig.node.json','vite.config.ts','index.html'):
    shutil.copyfile(src/name,stage/name)
if not (stage/'node_modules').exists():
    subprocess.run(['cmd.exe','/d','/c','mklink','/J',str(stage/'node_modules'),str(src/'node_modules')],check=True)
def read(p): return (stage/p).read_text(encoding='utf8')
def save(p,s): (stage/p).write_text(s,encoding='utf8')
def edit(p,a,b):
    s=read(p)
    if a not in s: raise RuntimeError(f'Unexpected Cleanly source: {p}: {a}')
    save(p,s.replace(a,b))
m='electron/main.ts'
s=read(m).replace('const devServer = process.env.VITE_DEV_SERVER_URL;',"""if (!process.argv.includes('--atlas-embedded')) app.exit();
app.disableHardwareAcceleration();
app.setPath('userData', path.join(app.getPath('appData'), 'Atlas-Cleanly'));""")
s=s[:s.index("  if (process.platform !== 'darwin') win.setTitleBarOverlay")]+s[s.index('\n}',s.index('win.setTitleBarOverlay')):]
s=s[:s.index('  const isMac =',s.index('function createWindow'))]+"""  win = new BrowserWindow({
    width: 1100, height: 700, show: false, frame: false, skipTaskbar: true,
    backgroundColor: chrome().background,
"""+s[s.index('    webPreferences:'):]
s=s.replace("  win.once('ready-to-show', () => win?.show());","""  win.on('page-title-updated', e => e.preventDefault());
  win.webContents.once('did-finish-load', () => {
    win?.setTitle('Atlas-Cleanly-' + process.pid);
    const fit = () => {
      const [w,h] = win!.getContentSize();
      win!.webContents.setZoomFactor(Math.max(0.65,Math.min(1,w/1050,h/675)));
    };
    win?.on('resize',fit);
    win?.hookWindowMessage(0x8000 + 41, () => win?.showInactive());
    fit();
  });""")
s=s[:s.index('if (!app.requestSingleInstanceLock())')]+'{\n'+s[s.index('  app.whenReady()'):]
save(m,s.replace('cleanJunk: (ids) => cleanJunk(ids, progress)','cleanJunk: (ids, selection) => cleanJunk(ids, progress, selection)'))
edit(m,'    if (devServer) return u.origin === new URL(devServer).origin;','')
edit(m,'if (devServer) void win.loadURL(devServer);\n  else void win.loadFile(indexHtml);','void win.loadFile(indexHtml);')
# This build is Electron only. A missing preload must never show a fictional scan.
save('src/api.ts',"""import type { CleanlyApi } from '../shared/types';
const bridge = (window as Window & { cleanly?: CleanlyApi }).cleanly;
if (!bridge) {
  document.body.textContent = 'Cleanly could not connect to Atlas. Reinstall Atlas to restore the missing bridge.';
  throw new Error('Cleanly preload unavailable');
}
export const api: CleanlyApi = bridge;
""")
tsconfig=json.loads(read('tsconfig.json'))
tsconfig['exclude']=['src/components/Titlebar.tsx','src/mock.ts']
save('tsconfig.json',json.dumps(tsconfig))
edit('src/App.tsx',"import { Titlebar } from './components/Titlebar';",'')
edit('src/App.tsx','<Titlebar />','')
for f in ['src/components/Sidebar.tsx','src/screens/Settings.tsx']: edit(f,'Yossy Kedmy','Cleanly')
edit('src/components/Sidebar.tsx','const { screen, go, reclaimable, disk, disks } = useStore();',"""const { screen, go, junk, disk, disks } = useStore();
  const reclaimable = (junk ?? []).reduce((n,c)=>n+(c.id==='recycle-bin'?0:c.size),0);""")
edit('src/screens/Settings.tsx','Your own files always go to the Trash, so you can restore them.','Cleanup permanently deletes confirmed files. Large Files and Duplicates use separate Move to Trash actions.')
edit('src/screens/SmartScan.tsx','Your own files always go to Trash.','Old downloads are reviewed separately in Cleanup.')
edit('src/screens/Duplicates.tsx','<div className="fx-groups">','''<div className="fx-panel-head">
 <b>{groups.length - skip.size} of {groups.length} groups selected</b><span className="grow" />
 <button className="btn small" disabled={trashing || loading || confirming} onClick={() => setSkip(new Set())}>Select all</button>
 <button className="btn small" disabled={trashing || loading || confirming} onClick={() => setSkip(new Set(groups.map(g=>g.hash)))}>Clear selection</button>
 </div><div className="fx-groups">''')
f='src/state.tsx'
edit(f,"useState<Screen>('scan')","useState<Screen>('cleanup')")
edit(f,'(ids: string[])','(ids: string[], selection?: number[])')
edit(f,'api.cleanJunk(ids)','api.cleanJunk(ids, selection)')
edit(f,'setJunk((prev) => (prev ? prev.map((c) => (ids.includes(c.id) ? { ...c, size: 0, count: 0 } : c)) : prev));','setJunk(await api.scanJunk());')
edit('shared/types.ts','cleanJunk(ids: string[])','cleanJunk(ids: string[], selection?: number[])')
edit('shared/types.ts','export interface JunkCategory {','export interface JunkCategory {\n  files?: {key:number; path:string; size:number; modified:number}[];\n  partial?: boolean;')
edit('electron/services/walk.ts','export interface WalkFile {','export interface WalkFile {\n  identity?: string;')
edit('electron/services/walk.ts','      size: st.size,','      identity: [st.dev,st.ino,st.ctimeMs,st.nlink].join(":"),\n      size: st.size,')
j='electron/services/junk.ts'
s=read(j)
s=s[:s.index('const newest =')]+s[s.index('const RECYCLE_MEASURE'):s.index('async function measure(def')]+s[s.index('async function emptyRecycleBin'):s.index('const fmt =')]+(here/'report.ts').read_text(encoding='utf8')
s=s.replace(', type Dirent','').replace('deleteCacheEntry, isSafeUserPath, trashPaths','isSafeUserPath').replace('oldDownloadsDef(binName: string)', 'oldDownloadsDef(_binName: string)').replace('90 * DAY_MS','30 * DAY_MS')
s=s[:s.index('Files in Downloads you have')]+ 'Files untouched for 30+ days. Review before permanent deletion.'+s[s.index('restore them.' ,s.index('Files in Downloads you have'))+13:]
save(j,s)
for name in ['Cleanup.tsx','atlas.css']: shutil.copyfile(here/name,stage/'src/screens'/name)
subprocess.run(['npm.cmd','run','build'],cwd=stage,check=True)
if (out/'resources/app.asar').exists(): raise RuntimeError('Stale Cleanly archive')
if not (out/'Cleanly.exe').is_file():
    shutil.copytree(src/'release/win-unpacked',out,ignore=shutil.ignore_patterns('app.asar'),dirs_exist_ok=True)
app=out/'resources/app'
for name in ['dist','dist-electron']:
    dest=app/name
    if dest.exists():
        if dest.resolve().parent != app.resolve() or app.resolve().parents[3]!=target.resolve(): raise RuntimeError('Unexpected destination')
        shutil.rmtree(dest)
    shutil.copytree(stage/name,dest)
# The runtime uses bundled JS, not the standalone app's dev server or distribution tools.
runtime={k:pkg[k] for k in ('name','productName','version','license','private','type','main')}
(app/'package.json').write_text(json.dumps(runtime,indent=2),encoding='utf8')
