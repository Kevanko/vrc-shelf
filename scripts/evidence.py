"""Read local Unity tar metadata, keyed by digest. Never unpack or execute content."""
import os,sys,re,tarfile,collections,zlib
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from media import HOME,load,save
patterns={'Rexouium':r'rexouium|\brex\b|magpierex','Novabeast':r'nova[ _-]?beast|\bnova\b','Nardoragon':r'nardo(?:ragon)?','Winterpaw':'winterpaw','Delphy':'delphy','Naali':'naali','Mayu':r'\bmayu\b','Bennett':'bennett','Biscotti':'biscotti','Nanami':'nanami','Canis':r'\bcanis\b','Usagi':r'\busagi\b','Druffle':'druffle'}
def check(p):
    roots=collections.Counter();names=[];urls=set();hits=collections.Counter();count=0
    with tarfile.open(p,'r:*',**({'stream':True} if sys.version_info>=(3,13) else {})) as ar:
        for i,m in enumerate(ar):
            if i>180000 or m.offset>7*1024**3:break
            if not m.isfile():continue
            if m.name.endswith('/pathname') and m.size<4096:
                name=ar.extractfile(m).read().decode('utf8','replace').strip().removesuffix('\n00').removesuffix('\r')
                if not name.startswith('Assets/'):continue
                roots[name.split('/')[1]]+=1
                if name.lower().endswith(('.fbx','.prefab','.unity','.blend')):
                    names.append(name[7:]);count+=1
                    for k,r in patterns.items():
                        if re.search(r,name.replace('_',' '),re.I):hits[k]+=1
            if m.name.endswith('/asset') and m.size<60000:
                data=ar.extractfile(m).read()
                if b'\0' in data:continue
                for url in re.findall(rb'https://(?:[\w-]+\.gumroad\.com/l/[\w-]+|jinxxy\.com/[\w-]+/[\w-]+)',data):
                    urls.add(url.decode())
    return dict(roots=roots.most_common(5),examples=names[:8],hits=hits,count=count,links=sorted(urls)[:10])
def run():
    path=HOME/'evidence.json';out=load(path)
    for f,row in sorted(load(HOME/'catalog.json').items(),key=lambda x:x[1]['size']):
        p=Path(f);h=row['sha']
        if not p.is_file() or p.suffix.lower()!='.unitypackage' or h in out:continue
        try:out[h]=check(p)
        except (tarfile.TarError,OSError,EOFError,zlib.error):out[h]={'failed':True}
        save(path,out)
    print(len(out))
if __name__=='__main__':run()
