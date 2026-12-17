"""Read bounded Unity YAML identity evidence without the editor."""
import re,tarfile,sys,json
from pathlib import Path
from collections import Counter
sys.path.insert(0,str(Path(__file__).resolve().parent))
import media
OBJECT=re.compile(rb'(?m)^  m_Name: ([^\r\n]{3,110})')
PRODUCT=re.compile(rb'https://(?:[a-zA-Z0-9_-]+\.gumroad\.com/l/[\w-]+|jinxxy\.com/[\w.-]+/[\w-]+)')
NOISE=re.compile(r'(?i)^(?:armature|root|avatar|camera|cube|sphere|end|body|default|gameobject|plane|light|hips|head|chest|spine|neck|empty|.*(?:finger|shoulder|thigh|calf|hand|toe|elbow|wrist|twist|upperarm|forearm|foot)[._ -]?[lr]?)\d*$')
def extract(path):
    paths={};objects={};links=set();used=0
    with tarfile.open(path,'r:*',**({'stream':True} if sys.version_info>=(3,13) else {})) as ar:
        for i,m in enumerate(ar):
            if i>180000 or m.offset>10*1024**3:raise ValueError('limit')
            if not m.isfile():continue
            guid,_,kind=m.name.rpartition('/')
            if kind=='pathname' and m.size<4096:
                paths[guid]=ar.extractfile(m).read().decode('utf8','replace').strip('\x00\r\n ')
            if kind!='asset' or used>128*1024**2:continue
            stream=ar.extractfile(m)
            lead=stream.read(32)
            if lead.startswith(b'%YAML') or (m.size<=150000 and b'\0' not in lead):
                block=lead+stream.read(4*1024**2)
                used+=len(block)
                links.update(x.decode() for x in PRODUCT.findall(block) if not x.endswith((b'/products',b'/shop')))
                if lead.startswith(b'%YAML'):objects[guid]=[x.decode('utf8','replace').strip('" ') for x in OBJECT.findall(block)[:256]]
    names=[];assets=[]
    for guid,p in paths.items():
        if not p.lower().endswith(('.prefab','.unity','.fbx')) or re.search('(?i)/(?:poiyomi|vrcfury|gogo|liltoon|_poiyomi|vrchat sdk|textmesh pro)',p):continue
        assets.append(p.removeprefix('Assets/'))
        names.extend(x for x in objects.get(guid,[]) if not NOISE.match(x) and not re.search(r'(?:avtr_|usr_|https:|[\x00-\x1f])',x))
    return dict(objects=list(dict.fromkeys(names))[:120],models=assets[:70],links=sorted(links)[:24])
def run():
    from concurrent.futures import ThreadPoolExecutor
    db=media.load(media.HOME/'catalog.json')
    file=media.HOME/'object-evidence.json'
    known=media.load(file)
    work={v['sha']:p for p,v in db.items() if p.lower().endswith('.unitypackage') and (v['sha'] not in known or known[v['sha']].get('error'))}
    def inspect(pair):
        h,p=pair
        try:return h,extract(p)
        except Exception as e:return h,dict(error=type(e).__name__)
    with ThreadPoolExecutor(2) as pool:
        for i,(h,row) in enumerate(pool.map(inspect,sorted(work.items(),key=lambda x:db[x[1]]['size']))):
            known[h]=row
            if i%20==0:media.save(file,known)
    media.save(file,known)
    print(len(known),sum(bool(x.get('objects')) for x in known.values()),sum(bool(x.get('links')) for x in known.values()),sum('error' in x for x in known.values()))
if __name__=='__main__':run()
