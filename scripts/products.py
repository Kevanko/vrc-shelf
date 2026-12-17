"""Group editions conservatively, keep source trees together and store evidence."""
import sys,os,re,time,json
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from media import HOME, ROOT, load,save,STORES,VERIFIED,key
BROKEN=load(HOME/'broken-distributions.json')
OBJECTS=load(HOME/'object-evidence.json')
from library import candidates,sha
from reviewed import update
# Names verified against local distributions and product pages.
families={
 'novabeast_shading':('Novabeast Shading',''),
 'nardoshading':('NardoShading',''),
 'banana lensshader':('Banana Lens Shader',''),
 'banana_lensshader':('Banana Lens Shader',''),
 'nb_partypunk':('Party Punk · Polycrow',''),
 'novatechpants':('Nova Tech Pants · Sesilaso',''),
 'techravenova':('Tech Rave · Rancher',''),
 'casual sporty':('Casual Sporty','casual sporty'),
 'rexouiumunity':('Rexouium','rexouium'),
 'nardoragon 3.1 base':('Nardoragon','nardoragon'),
 'naali_unity':('Naali','naali'),
 'disko v':('Disko Rex',''),
 'oversizedtshirt':('Oversized T-Shirt · Polycrow',''),
 'vrcft_addon':('Rexouium · Face Tracking',''),
 'novabeast_vrcft_dlc':('Novabeast · Face Tracking','novabeast_vrcft_dlc'),
 'gigahoodie':('Big Hoodie','gigahoodie'),
 'novabeast+short+mane':('Short Mane','short mane'),
 'lunaVRC nova miami':('Novabeast Miami','luna miami'),
 'lunavrc_urban_punk':('Novabeast Urban Punk','urban punk'),
 'joylife dress':('Sport Dress','joylife dress'),
 'club outfit rex':('Tech Wear · Rex & Magpie','club outfit rex'),
 'shaggyhair':('Shaggy Hairstyle','shaggyhair'),
 'fast fur lite':('Fast Fur Shader · Lite','fast fur lite'),
 'zinika':('Zinika','zinika'),'belika':('Belika Hairstyle','belika'),
 'poi_pro':('Poiyomi Pro',''),'poi pro':('Poiyomi Pro',''),'poi.pro':('Poiyomi Pro',''),
 'poi_toon':('Poiyomi Toon',''),'vrcft_templates':('VRCFaceTracking Templates',''),
 'adjerry91.vrcft.templates':('VRCFaceTracking Templates',''),
 'd4rkavataroptimizer':('d4rkAvatarOptimizer',''),
 'facs.utilities':('FACS Utilities',''),'vrcquesttools':('VRCQuestTools',''),
 'vrchat-avatars-sdk':('VRChat Avatars SDK',''),'goloco':('GoGo Loco',''),
 'pumkinsavatar':('Pumkins Avatar Tools',''),'vhierarchy 2':('vHierarchy 2',''),
 'tmp examples & extras':('TMP Examples & Extras',''),
 'polytool':('Polytool',''),'av3manager':('Avatars 3.0 Manager',''),'avatars_3.0_manager':('Avatars 3.0 Manager',''),
 'global purr package':('Global Purr',''),'pathfinder tech set':('Pathfinder Tech Set','pathfinder tech set'),
 'adventure shorts rex':('Adventure Shorts','adventure shorts rex'),
 'christmas_outfit_for_nardoragon':('Christmas Outfit','christmas_outfit_for_nardoragon_3_1'),
 'tappy for ':('Tappy',''),'dracky for ':('Dracky',''),
}
# Treat known multi-file distributions as bundles.
folders={"Casual Sporty","Just a Slit"}
def bundle(p,title):
    s=p.stem.lower()
    if title in folders:return title
    if 'ghostflow' in s:return 'ghostflow'
    if 'sandevistan' in s:return 'sandevistan'
    if 'dronevisor' in s:return 'dronevisor'
    if s.startswith(('smartgun','smart_gun','final_ik_v1.9_stub')):return 'smartgun'
    if s.startswith(('cyberpunkych exported','cyberpunk ych substance')):return 'cybertexture'
    if s=='just a slit':return 'Just a Slit'
    if 'strongest sorcerer' in s:return 'the strongest sorcerer'
    return next((k for k in ('aether wings','etoilehalo','afk_animations') if k in s),'')
def describe(p,row,ev):
    s=p.stem.lower()
    title,store=next((v for k,v in families.items() if k.lower() in s),('',row.get('store','')))
    if s in ('jas','jas for nova'):title='Just a Slit'
    if s=='collar' and any('APOL Collar' in x for x in ev.get('examples',[])):title,store='APOL Collar','apol collar'
    if 'shading' in s and title:
        row['category']='10 - Textures'
        row['fit']=next((k for k in ('Female','MaleToned','Male','Feminine','Masculine') if k.lower() in s),'')
    if re.fullmatch(r'(?:vrmodels_store_)?novabeast_v[\d_]+',s):title,store='Novabeast','novabeast'
    if title=='Disko Rex':row.update(category='01 - Avatars',bases=['Rexouium'])
    examples=' '.join(ev.get('examples',[]))
    bases=set(row.get('bases',[]))
    for k,n in ev.get('hits',{}).items():
        if n>0 and (k in ('Novabeast','Nardoragon','Rexouium') or not bases):bases.add(k)
    for k in ('Magpie','Hyenid','Lunabeast','Ziva','Ampwave','KFN'):
        if k.lower() in examples.lower() or k.lower() in s:bases.add(k)
    if 'shaggyhair' in s or 'oversizedtshirt' in s:bases.add('Nardoragon')
    if 'lunavrc_urban_punk' in s:bases.add('Novabeast')
    if title=='Just a Slit':bases={'Novabeast'} if 'nova' in s else set()
    if title=='Casual Sporty':row['fit']=p.stem.split(' - ')[-1]
    matches=re.findall(r'(?i)(?:^|[ _.-])v?(\d+(?:[._]\d+){1,3})(?=[^0-9]|$)',p.stem)
    if matches and title not in ('Casual Sporty','Nardoragon','Christmas Outfit','Rexouium','Novabeast') and not re.search('20[12][0-9]-',s):row['version']=matches[-1].replace('_','.')
    if 'gigahoodie1.3' in s:row['version']='1.3'
    explicit=re.search(r'v(\d+(?:[._]\d+){1,3}(?:-(?:alpha|beta|rc)[\d.]*)?)',s)
    if explicit and title not in ('Casual Sporty','Novabeast','Rexouium'):row['version']=explicit[1].replace('_','.')
    if 'gesturemanager3.8.8' in s:row['version']='3.8.8'
    if 'nb_partypunk1.0' in s:row['version']='1.0'
    if 'cheerleader_fukaoni_v1.0.0_1.2' in s:row.update(version='1.0.0',fit='1.2')
    if s.startswith(('allshorts11.30.24','2.2 liltoon','3.1 vrcfury-installer')):row['version']=''
    if 'oversizedtshirt' in s:row['version']='2.1' if '2.1' in s else '2.0'
    if 'disko v1_4' in s:row['version']='1.4'
    if title=='Casual Sporty':row['version']=''
    if title=='Rexouium':row['version']='V'+s.split('_v')[-1]
    row.update(title=title,bases=sorted(bases),store=store,evidence=ev.get('examples',[])[:3],bundle=bundle(p,title))
    row=update(p,row)
    evidence=' '.join(ev.get('examples',[]))
    normalized=re.sub(r'[_+.-]+',' ',s)
    roots={name.lower() for name,_ in ev.get('roots',[])}
    if 'azukitiger' in roots and normalized.startswith('vrc mayu '):
        row.update(title='Mayu',author='AzukiTiger',bases=['Mayu'],store='azuki-mayu',category='01 - Avatars',reviewed=True)
    if '!proto' in roots and re.match(r'^nebula (pc|quest) ',normalized):
        platform='Quest' if 'quest' in normalized else 'PC'
        tracking=' · FT' if re.search(r'facetracking|\bft\b',normalized) else ''
        row.update(title='Nebula the Foxigen',author='Foxipaws',bases=['Nebula'],store='foxipaws-nebula',category='01 - Avatars',fit=platform+tracking,reviewed=True)
    if 'kurai kitsune furworks' in roots and re.fullmatch(r'furworks_magpie_v[\d.]+',s):
        row.update(title='Magpie',bases=['Magpie'],author='Kurai Kitsune FurWorks',category='01 - Avatars',reviewed=True,store='')
    if row.get('store') in ('nardoragon','rexouium','novabeast') and row['category'][:2]!='01':
        row['store']=''
    if 'hypno eyes' in normalized and 'valuefactory' in evidence.lower():
        row.update(title='Hypno Eyes',author='ValueFactory',store='verified-valuef/hypno-eyes',category='05 - Shaders',reviewed=True,bases=[])
    if 'demiheart techwear' in normalized and 'mayu' in (normalized+evidence.lower()):
        row.update(bases=['Mayu'],store='',reviewed=False)
    if not row.get('reviewed'):
        scene=any(x.lower().endswith('.unity') for x in ev.get('examples',[]))
        hints=[
        ('01 - Avatars',r'^(?:vrc mayu \d|nebula pc v|disko fara v)'),
        ('07 - Tracking',r'facetracking|face tracking|\bft dlc|vrcft'),
        ('02 - Clothing',r'shirt|jacket|clothes|armor set|pants|gloves|cardigan|sleeves|onesie|boxer|scarf|cape\b|summer set|sportswear|bride |nova\s?maid|sweater|swimsuit|boots|bodysuit|comfy set|underwear|wetsuit|skirt|outfit|leggings|hoodie|suit\b'),
        ('03 - Hair',r'whiskers|hairstyle|\bhair\b|spikypunk'),
        ('04 - Accessories',r'antler|jewelry|beanie|witch hat|xmashat|bracelet|skateboard|charm|ring set|audio(?:ring|crown)|badge|ears\b|headgear|tailbags|star set'),
        ('06 - Effects',r'petal aura|christmas lights|snowflake|stepping effects|innerlight'),
        ('08 - Tools',r'polygonchecker|dynamic bones|icon pack|avatar optimizer'),
        ('09 - Systems',r'pose|dance|tictactoe|garncard|spooky craft|syn[d]?ance'),
        ('10 - Textures',r'textures|hellspawn nardoragon|rex furry style')]
        for c,pattern in hints:
            if re.search(pattern,normalized):
                row['category']=c;break
        else:
            if 'covergirl fit' in evidence.lower():row['category']='02 - Clothing'
            elif scene and re.search(r'\bavatar bundle\b',evidence,re.I):row['category']='01 - Avatars'
        if re.search(r'nova(?:kfn|sleeves|shirt|onesie)|nfn\b',normalized) and not row['bases']:row['bases']=['Novabeast']
        if 'disko fara' in normalized:row.update(title='Disko Fara',bases=['Fara'])
        if 'hypno eyes' not in normalized and not row.get('title'):
            clean=re.sub(r'^(?:(?:[a-f0-9]{10}_?)?vrmodels_store_)+','',p.stem,flags=re.I)
            clean=re.sub(r'\s*\(\d+\)$','',clean)
            clean=re.sub(r'(?i)[ +_-]+v\d+(?:[._]\d+){0,3}$','',clean)
            if clean and clean!=p.stem:row['title']=re.sub('[+_]+',' ',clean).strip()
    digest=row.get('sha')
    if digest in BROKEN:row['broken']=True
    obj=OBJECTS.get(digest,{})
    row['objects']=obj.get('objects',ev.get('objects',[]))[:24]
    verified=VERIFIED.get(digest)
    if verified:
        store='verified-'+key(verified['url'])
        if store in STORES:
            row.update(store=store,reviewed=True,title=verified['title'],author=verified['author'],
                       bases=verified['bases'],category=verified['category'])
    if row.pop('missingVolume',False):row.pop('broken',None)
    if p.suffix.lower()=='.zip' and p.with_suffix('.z02').exists() and not p.with_suffix('.z01').exists():
        row.update(broken=True,missingVolume=True)
    if row.get('store') in STORES:row['page']=STORES[row['store']]
    return row
def match_prefab_sets(rows,members):
    """Only inherit links for unambiguous complete sets, never shared helper prefabs."""
    known={}
    def fingerprint(r):
        prefabs=members.get(r['sha'],{})
        if r.get('broken') or not prefabs or len(prefabs)!=r.get('prefabs'):return None
        if not all(x.get('sha') for x in prefabs.values()):return None
        return tuple(sorted((guid,x['sha']) for guid,x in prefabs.items()))
    for r in rows.values():
        if r.pop('fromPrefabs',False):r['store']=''
        sig=fingerprint(r)
        if sig and r.get('store') in STORES:
            known.setdefault(sig,{})[STORES[r['store']]]=r
    for r in rows.values():
        if r.get('store') or r.get('reviewed'):continue
        matches=known.get(fingerprint(r),{})
        if len(matches)!=1:continue
        source=next(iter(matches.values()))
        if r['category']!=source['category'] or set(r['bases'])!=set(source['bases']):continue
        if abs(source['entries']-r['entries'])>max(1,source['entries']*.15):continue
        r.update(store=source['store'],fromPrefabs=True)
def refresh():
    catalog=load(HOME/'catalog.json')
    evidence=load(HOME/'evidence.json')
    rows={}
    for path in candidates():
        row=catalog.get(str(path))
        if not row:continue
        row=describe(path,row,evidence.get(row['sha'],{}))
        row.update(extras=[],extraBytes=0,protected=bool(row.get('bundle')) or not path.is_relative_to(ROOT/'VRC Shelf/Assets'))
        if path.suffix.lower()=='.zip' and row.get('category','').startswith('01 -') and path.parent.name.casefold()==row.get('title','').casefold():
            row['extraBytes']=sum(x.stat().st_size for x in path.parent.iterdir() if x.is_file() and not x.is_symlink() and x.suffix.lower() not in ('.zip','.unitypackage','.rar','.7z','.ini','.lnk'))
        rows[str(path)]=row
    match_prefab_sets(rows,load(HOME/'prefabs.json'))
    save(HOME/'catalog.json',rows)
