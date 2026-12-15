"""Exercise the packaged stdio tools and Filee on disposable files only."""
from pathlib import Path
import json, subprocess, sys, tempfile

repo = Path(__file__).resolve().parents[1]
bin_dir = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else repo/'target/release'
with tempfile.TemporaryDirectory(prefix='Atlas Filee ') as tmp:
    root = Path(tmp)
    # Use Atlas's own multi-resolution icon as a local source to produce a real PSD.
    image = root/'עיצוב test.ico'
    image.write_bytes((repo/'crates/rf-app/assets/atlas.ico').read_bytes())
    subprocess.run([bin_dir/'Filee/filee-cli.exe','convert',image,'--to','psd','--quiet'], check=True)
    psd = next(root.glob('*.psd'))
    before = psd.read_bytes()
    assert before.startswith(b'8BPS')
    prior = psd.with_suffix('.jpg')
    prior.write_bytes(b'keep this')
    with subprocess.Popen([bin_dir/'atlas-agent.exe',root],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,encoding='utf-8') as agent:
        def call(tool, **args):
            request = {'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':tool,'arguments':args}}
            agent.stdin.write(json.dumps(request)+'\n')
            agent.stdin.flush()
            return json.loads(agent.stdout.readline())['result']
        assert 'jpg' in call('filee_formats',path=psd.name)['structuredContent']['targets']
        for path in ('../outside.psd',str(psd),'*.psd','.',psd.name+':stream'):
            assert call('filee_convert',path=path,to='jpg')['isError']
        for extra in (dict(to='--overwrite'),dict(to='jpg',overwrite=True),dict(to='not-a-format')):
            assert call('filee_convert',path=psd.name,**extra)['isError']
        result=call('filee_convert',path=psd.name,to='JPEG')
        assert 'structuredContent' in result,result
        out=result['structuredContent']['outputs'][0]
        jpg=root/out['path']
        assert jpg.parent==root and jpg.read_bytes().startswith(b'\xff\xd8\xff')
        assert jpg.stat().st_size==out['bytes'] and prior.read_bytes()==b'keep this' and psd.read_bytes()==before
        print(json.dumps(result['structuredContent']))
        agent.stdin.close()
        assert agent.wait(timeout=10)==0
