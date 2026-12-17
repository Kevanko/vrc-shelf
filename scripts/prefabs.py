"""Read prefab identities and their own previews, without extracting packages."""
import sys,os,tarfile,hashlib,time,re,json
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from media import HOME,save,load,thumb,pic,key
def inspect(p,sig):
    names={};hashes={};pics={}
    try:
        with tarfile.open(p,'r:*',**({'stream':True} if sys.version_info>=(3,13) else {})) as ar:
            for n,m in enumerate(ar):
                if m.offset>6*1024**3 or n>160000:break
                if not m.isfile():continue
                guid,_,name=m.name.rpartition('/')
                guid=guid.split('/')[-1]
                if not re.fullmatch('[a-f0-9]{32}',guid):continue
                if name=='pathname' and m.size<4096:names[guid]=ar.extractfile(m).read().decode('utf8','replace').strip().removesuffix('\n00').removesuffix('\r')
                if name=='preview.png' and 500<m.size<2000000 and len(pics)<360:pics[guid]=ar.extractfile(m).read()
                if name=='asset' and 0<m.size<40*1024**2:
                    f=ar.extractfile(m)
                    if f.read(5)==b'%YAML':
                        digest=hashlib.sha256(b'%YAML')
                        while block:=f.read(262144):digest.update(block)
                        hashes[guid]=digest.hexdigest()
    except Exception:pass
    rows={}
    for guid,name in names.items():
        if not name.lower().endswith('.prefab'):continue
        row={'name':Path(name).name,'sha':hashes.get(guid)}
        if guid in pics:
            try:
                code=key(sig+guid)
                thumb(pics[guid],code)
                row['pic']=code
            except Exception:pass
        rows[guid]=row
    return rows
def run():
    out=HOME/'prefabs.json'
    known=load(out)
    db=load(HOME/'catalog.json')
    for path,meta in sorted(db.items(),key=lambda x:x[1]['size']):
        if not meta.get('prefabs') or meta['sha'] in known or not Path(path).exists():continue
        known[meta['sha']]=inspect(Path(path),meta['sha'])
        save(out,known)
    print(len(known),sum(len(x) for x in known.values()))
if __name__=='__main__':run()
