"""Metadata and reversible organization for standalone distribution archives."""
import os, sys, json, time, hashlib, re, tarfile, zipfile, shutil
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from media import ROOT, HOME, save, load, thumb, pic, STORES, key
BASES={'Rexouium':r'rexouium|rexouim|rex[o_ -]|rexdrone|magpierex|for rex\b|^rex\b|cyberpunk-rex|club outfit rex|shorts rex',
'Nardoragon':r'nardo|nardragon','Novabeast':r'nova[ _+]?beast|\bnb_|^nova\b|novatech|nova party|for nova\b|ravenova|k9nova|novapunk|v1_nova|lunavrc nova','Nebula':r'nebula','Naali':'naali','Delphy':'delphy','Winterpaw':'winterpaw','Druffle':'druffle','Bennett':'bennett','Biscotti':'biscotti','Nanami':'nanami','Canis':'canis woof','Mayu':'mayu','Usagi':'usagi'}
CATS={
'01 - Avatars':r'^rexouiumunity|^nardoragon .*base|^(vrmodels_store_)?novabeast[_ ]v\d|^naali_unity',
'02 - Clothing':r'outfit|clothes|sports?y|clothing|pants|hoodie|tshirt|skirt|sock|fishnet|warmers|swimwear|bodysuit|shorts|techwear|techware|techfit|harness|vest|dress|panties|uniform|cheerleader|pathfinder|punk|techrave|nova miami|party outfit',
'03 - Hair':r'hair|mane|bangs|ear fluff',
'04 - Accessories':r'accessor|wing|drone|visor|pierc|necklace|glasses|collar|earing|earring|strap|chain|tail|muzzle|teeth|band|follower|tracker|halo',
'05 - Shaders':r'shader|liltoon|poi[ ._]|toon_|fast fur|zekks|shading|eye_by_neon|saturation|starlighteye|spectrumeye|blackholeeye|^sev0',
'06 - Effects':r'particles?|vfx|fx|sfx|electrical|firepack|breathing|sneeze|heartbeat|portals|water|boop|glow|sandevistan|ghostflow|purr|spirals|drool|teleport|domain-expansion|vio_',
'07 - Tracking':r'vrcft|facetracking|tracking|facs\.',
'08 - Tools':r'sdk|installer|avataroptimizer|avatar.performance|performance.tools|tools|questtools|hierarchy|polytool|tmp |final.?ik|avataraccessory|manager|toggleassistant|emulator|buildsizeviewer|networkpinger|gesturemanager|av3|bootstrapper|dynamic bone|avatartools',
'09 - Systems':r'sps|system|loc[o0]|extension|animations?|kisses|ragdoll|dance|throwjoint|soundpad|hud|penet|orifice|chair|tracker|network|kiss|express|dancer|modularmembers|gogo|goloco|audio',
'10 - Textures':r'texture|basecolor|normalmap'}
def refine(p,row):
    s=p.stem.lower()
    if re.search('step particles|ysmrvfx|final.?ik|ghostflow|cybershader|heartness',s):row['bases']=[]
    custom={'08 - Tools':'bootstrapper|avataraccessorytools','09 - Systems':'wing expression|rock-it|mutecookie|vrchair|sps|^soup|just a slit','04 - Accessories':'blahaj|mantis|smart.?gun|dreamcatcher|^rose$','06 - Effects':'vfx_|ghostflow','03 - Hair':'hairstyle','02 - Clothing':'^jas |^jas$|s01&sk01','11 - Other':'^nms_'}
    for k,r in custom.items():
        if re.search(r,s):row['category']=k;break
    if re.search('^rexouiumunity',s):row['version']=s.split('_v')[-1]
    if 'nardoragon 3.1 base' in s:row['version']='3.1'
    if 'vrcft_addon' in s:row['version']=s.split('_v')[-1].split('_')[0]
    return row
def classify(p,paths):
    s=p.stem.lower()
    bases=[k for k,r in BASES.items() if re.search(r,s)]
    if not bases:
        relevant=' '.join(paths[:120]).lower()
        bases=[k for k,r in list(BASES.items())[:6] if len(re.findall(r,relevant))>=3]
    if not bases and 'cyberpunk-rex' in str(p).lower():bases=['Rexouium']
    if not bases and 'novaBeast + nardo'.lower() in str(p).lower():bases=['Novabeast','Nardoragon']
    if not bases and p.parent.parent.name in BASES:bases=[p.parent.parent.name]
    if not bases and p.parent.name in BASES:bases=[p.parent.name]
    cat=next((k for k,r in CATS.items() if re.search(r,s)),None)
    if not cat:
        relevant=' '.join(x for x in paths if x.lower().endswith(('.prefab','.fbx','.blend','.unity')) and not re.search('poiyomi|liltoon|vrcfury|/editor/|/shaders/',x,re.I))[:20000].lower()
        cat=next((k for k,r in CATS.items() if k[:2] in ('02','03','04','06','07','09') and re.search(r,relevant)),None)
        if not cat and not relevant:
            cat=next((k for k,r in CATS.items() if re.search(r,' '.join(paths[:6]).lower()) and k[:2] in ('05','10')),None)
    if not cat:cat='11 - Other'
    if cat=='01 - Avatars' and len(bases)==1:store=bases[0].lower()
    else:store=next((k for k in STORES if k not in ('rexouium','nardoragon','novabeast','delphy','naali','zinika','belika') and k in s),'')
    ver=re.search(r'(?:\b[vV]|_[vV]|[vV](?=\d))(\d+(?:[._]\d+){0,3})|(?<!\d)(\d+\.\d+\.\d+)',p.stem)
    return dict(bases=bases,category=cat,store=store,version=(ver[1] or ver[2]).replace('_','.') if ver else '')
def candidates():
    from sources import active,found
    yield from (p for p in found() if p.is_file())
    for top in [ROOT,*active()]:
        for parent,dirs,names in os.walk(top):
            d=Path(parent)
            if (d/'ProjectSettings/ProjectVersion.txt').exists() or (d/'package.json').exists():
                dirs.clear(); continue
            dirs[:]=[n for n in dirs if not n.startswith('.') and n.lower() not in ('temp','logs','library','obj','node_modules','vrchatcache','vrcshelf-backups') and not (d==top/'VRC Shelf' and n.lower() in ('backups','trash','import')) and not getattr(d/n,'is_junction',lambda:False)() and not (d/n).is_symlink() and n not in ('Library','Temp','ProjectSettings')]
            for n in names:
                p=d/n
                if p.suffix.lower() not in ('.unitypackage','.zip','.rar','.7z') or p.is_symlink() or Path(str(p)+'.meta').exists():continue
                if p.resolve()!=p.absolute() or not p.is_file():continue
                yield p
def sha(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def audit():
    groups={}
    for p in candidates():
        stat=p.stat()
        h=sha(p)
        groups.setdefault(h,[]).append([str(p),stat.st_size,stat.st_mtime_ns])
    save(HOME/'inventory.json',groups)
    print('files',sum(map(len,groups.values())),'distinct',len(groups),'duplicate bytes',sum(row[1] for group in groups.values() for row in group[1:]),flush=True)
def extract(p,h,details=None):
    paths={}; pics={}; note='';icons={};objects={};broken=False
    try:
        if p.suffix.lower()=='.unitypackage':
            with tarfile.open(p,'r:*',**({'stream':True} if sys.version_info>=(3,13) else {})) as ar:
                for n,m in enumerate(ar):
                    if m.offset>6*1024**3 or n>160000:break
                    if not m.isfile():continue
                    guid,_,name=m.name.rpartition('/')
                    guid=guid.split('/')[-1]
                    if details is not None and name=='asset' and 0<m.size<40*1024**2:
                        f=ar.extractfile(m)
                        lead=f.read(5)
                        if lead==b'%YAML':
                            digest=hashlib.sha256(lead)
                            from prefab_identity import OBJECT,NOISE
                            first=f.read(1048576)
                            digest.update(first)
                            names=(x.decode('utf8','replace') for x in OBJECT.findall(first)[:120])
                            objects[guid]=[x for x in names if not NOISE.match(x) and not re.search('avtr_|usr_|https:|@',x)][:60]
                            while chunk:=f.read(1048576):digest.update(chunk)
                            details['hashes'][guid]=digest.hexdigest()
                        elif m.size<60000:
                            raw=lead+f.read()
                            if b'\0' not in raw:
                                details['links'].update(x.decode() for x in re.findall(rb'https://(?:[\w-]+\.gumroad\.com/l/[\w-]+|jinxxy\.com/[\w-]+/[\w-]+)',raw))
                    if name=='pathname' and m.size<4096:paths[guid]=ar.extractfile(m).read().decode('utf8','replace').strip().removesuffix('\n00').removesuffix('\r')
                    if name=='asset' and 'ghostflow' in p.stem.lower() and m.size<500000 and len(icons)<160:icons[guid]=ar.extractfile(m).read()
                    if name=='preview.png' and 500<m.size<2000000 and len(pics)<160:pics[guid]=ar.extractfile(m).read()
                    if name=='asset' and m.size<150000 and m.size>15 and not note and paths.get(guid,'').lower().endswith('/package.json'):
                        try:note=json.loads(ar.extractfile(m).read()).get('description','')[:300]
                        except Exception:pass
                if ar.fileobj.__class__.__name__=='GzipFile':
                    while ar.fileobj.read(1048576):
                        if ar.fileobj.tell()>10*1024**3:raise ValueError('Превышен размер пакета')
        elif p.suffix.lower()=='.zip':
            with zipfile.ZipFile(p) as z:
                for m in z.infolist()[:3000]:
                    paths[m.filename]=m.filename
                    if len(pics)<20 and m.file_size<5000000 and m.filename.lower().endswith(('.jpg','.jpeg','.png')):pics[m.filename]=z.read(m)
    except Exception:broken=True
    if details is not None:
        details['objects']=list(dict.fromkeys(x for k,n in paths.items() if n.lower().endswith(('.prefab','.unity')) for x in objects.get(k,[])))[:120]
        details.update(paths=paths,pics=pics)
    for k,data in icons.items():
        if paths.get(k,'').lower().endswith('/gf_icon_ghostflow.png'):pics[k]=data
    def score(g):
        s=paths.get(g,'').lower()
        return (100 if s.endswith('.prefab') else 80 if re.search('preview|cover|thumb',s) else 70 if s.endswith('.fbx') else 10 if re.search('mask|normal|rough|metal|icon',s) else 30,len(pics[g]))
    out=classify(p,list(paths.values()))
    if broken:out['broken']=True
    out.update(sha=h,hasMesh=any(n.lower().endswith(".fbx") for n in paths.values()),entries=len(paths),prefabs=sum(n.lower().endswith('.prefab') for n in paths.values()),description=note)
    for guid in sorted(pics,key=score,reverse=True)[:10]:
        try:
            code=h[:32];thumb(pics[guid],code);out['pic']=code;break
        except Exception:pass
    return refine(p,out)
def enrich():
    db=load(HOME/'catalog.json')
    for h,group in load(HOME/'inventory.json').items():
        p=Path(group[0][0])
        if not p.exists():continue
        row=next((db.get(s) for s,_,_ in group if db.get(s,{}).get('sha')==h),None) or extract(p,h)
        for name,sz,t in group:db[name]=dict(row,size=sz,mtime=t//1000000000)
        save(HOME/'catalog.json',db)
    print('covers',sum('pic' in r for r in db.values()))
def inspect_new(p):
    from evidence import patterns
    from collections import Counter
    from products import describe
    stat=p.stat()
    h=sha(p)
    details=dict(hashes={},links=set())
    row=dict(extract(p,h,details),size=stat.st_size,mtime=int(stat.st_mtime),stamp=stat.st_mtime_ns)
    hits=Counter();examples=[];members={};roots=Counter()
    for guid,name in details['paths'].items():
        if not name.startswith('Assets/'):continue
        roots[name.split('/')[1]]+=1
        if name.lower().endswith(('.fbx','.prefab','.unity','.blend')):
            examples.append(name[7:])
            for k,pattern in patterns.items():
                if re.search(pattern,name.replace('_',' '),re.I):hits[k]+=1
        if name.lower().endswith('.prefab'):
            item=dict(name=Path(name).name,sha=details['hashes'].get(guid))
            if guid in details['pics']:
                try:
                    code=key(h+guid)
                    if not pic(code).exists():thumb(details['pics'][guid],code)
                    item['pic']=code
                except Exception:pass
            members[guid]=item
    ev=dict(roots=roots.most_common(5),objects=details['objects'],examples=examples[:8],hits=hits,count=len(examples),links=sorted(details['links'])[:10])
    if stat.st_mtime_ns!=p.stat().st_mtime_ns or stat.st_size!=p.stat().st_size:raise ValueError('Файл изменился')
    return describe(p,row,ev),ev,members

def incremental():
    from concurrent.futures import ThreadPoolExecutor
    db=load(HOME/'catalog.json')
    ev=load(HOME/'evidence.json');members=load(HOME/'prefabs.json')
    pending=[]
    for p in candidates():
        stat=p.stat()
        prev=db.get(str(p),{})
        if prev.get("mtime")==int(stat.st_mtime) and prev.get("size")==stat.st_size and prev.get("stamp",stat.st_mtime_ns)==stat.st_mtime_ns:continue
        pending.append((stat.st_size,p))
    def process(p):
        try:return p,inspect_new(p)
        except (ValueError,OSError,EOFError,tarfile.TarError):return p,None
    with ThreadPoolExecutor(2) as pool:
        for i,(p,data) in enumerate(pool.map(process,[p for _,p in sorted(pending)])):
            if data:
                row,evidence,prefabs=data
                db[str(p)]=row
                if p.suffix.lower()=='.unitypackage':
                    ev[row['sha']]=evidence
                    members[row['sha']]=prefabs
            if i%10==0 or i==len(pending)-1:
                save(HOME/'evidence.json',ev);save(HOME/'prefabs.json',members);save(HOME/'catalog.json',db)
if __name__=='__main__':
    if '--incremental' in sys.argv:
        from opened import run as openings
        openings()
        incremental()
        from prefabs import run
        run()
        from evidence import run as inspect_paths
        inspect_paths()
        from products import refresh
        refresh()
    else:
        audit()
        enrich()
