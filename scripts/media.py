"""Local public metadata cache. No credentials, account state or project uploads."""
import os, re, json, time, sys, html, io, subprocess, hashlib, tarfile, zipfile
from pathlib import Path
from urllib.parse import urlparse
from PIL import Image, ImageOps
from html.parser import HTMLParser
HOME = Path(os.environ["SHELF_HOME"])
MEDIA = HOME/"media"
MEDIA.mkdir(parents=True,exist_ok=True)
ROOT = Path(os.environ["SHELF_ROOT"])
STORES = {
 "apol collar":"https://apolassets.gumroad.com/l/APOLCollar",
 "rexouium": "https://rezilloryker.gumroad.com/l/MYutV",
 "novabeast": "https://kittomatic.gumroad.com/l/Novabeast",
 "nardoragon": "https://nardoiri.gumroad.com/l/Nardoragon",
 "casual sporty": "https://silbyaws.gumroad.com/l/CasualSportyOutfit",
 "pathfinder tech set": "https://inkblitz.gumroad.com/l/pathnard",
 "adventure shorts rex": "https://jinxxy.com/ShepShep/s4xnH",
 "christmas_outfit_for_nardoragon_3_1":"https://burnstoshine.gumroad.com/l/xmas",
 "novabeast_vrcft_dlc": "https://adjerry91.gumroad.com/l/NovabeastFaceTracking",
 "delphy":"https://zelfine.gumroad.com/l/delphykobo",
 "naali":"https://jinxxy.com/Marakusa/naali",
 "zinika":"https://aidenart.gumroad.com/l/zinika",
 "belika":"https://aidenart.gumroad.com/l/belikahairstyle",
 "luna miami":"https://lunavrc.gumroad.com/l/NovaMiami",
 "gigahoodie":"https://polycrow.gumroad.com/l/NovaHoodie",
 "club outfit rex":"https://typavia.gumroad.com/l/TechWear",
 "short mane":"https://heavenlyassets.gumroad.com/l/ShortNovaMane",
 "fast fur lite":"https://warrenwolfy.gumroad.com/l/atntv",
 "joylife dress":"https://joylifemg.gumroad.com/l/NovaDress",
 "urban punk":"https://lunavrc.gumroad.com/l/NovaUrbanPunk",
 "shaggyhair":"https://tanukidoragon.gumroad.com/l/nardoragon-shaggy-hairstyle",
}
sys.path.insert(0,str(Path(__file__).resolve().parent))
import reviewed
STORES.update(reviewed.STORES)
def load(p):
    try:return json.loads(p.read_text('utf-8-sig'))
    except (OSError,ValueError):return {}
def save(p,data):
    tmp=p.with_suffix('.tmp'+str(os.getpid()))
    tmp.write_text(json.dumps(data,ensure_ascii=False),encoding='utf8')
    tmp.replace(p)
def key(s):return hashlib.sha256(s.encode()).hexdigest()[:32]
VERIFIED=load(HOME/'verified-products.json')
for product in VERIFIED.values():
    url=product.get('url','')
    if re.fullmatch(r'https://(?:[\w-]+\.gumroad\.com/l/[\w-]+|jinxxy\.com/[\w.-]+/[\w-]+)',url):
        STORES['verified-'+key(url)]=url
def pic(k):return MEDIA/(k+'.jpg')
def thumb(data,k):
    with Image.open(io.BytesIO(data)) as im:
        if im.width*im.height>45_000_000:raise ValueError()
        im.thumbnail((680,480))
        img=ImageOps.exif_transpose(im).convert("RGBA")
        dst=Image.new("RGB",img.size,"#1b1e2d")
        dst.paste(img,mask=img.getchannel("A"))
        tmp=pic(k).with_suffix('.part'+str(os.getpid()))
        dst.save(tmp,"JPEG",quality=87)
        tmp.replace(pic(k))
def get(url):
    host=urlparse(url).hostname or ''
    if host in ('i.ytimg.com','assetstore.unity.com','assetstorev1-prd-cdn.unity3d.com','www.poiyomi.com','modularmember.wzyss.dev','booth.pm','booth.pximg.net','github.com','repository-images.githubusercontent.com','opengraph.githubassets.com','private-user-images.githubusercontent.com') and url.startswith('https://'):
        return fetch_public(url)
    if not url.startswith('https://') or not any(host==x or host.endswith('.'+x) for x in ('vrchat.com','vrchat.cloud','gumroad.com','gumroadusercontent.com','jinxxy.com','gumlet.io','jinxxycdn.com','jinxxy-cdn.com','nardoragon.com','cloudfront.net','imgix.net')):raise ValueError(host)
    return fetch_public(url)
def fetch_public(url):
    p=subprocess.run([(os.environ['SystemRoot']+'/System32/curl.exe' if os.name=='nt' else 'curl'),'-q','--proto','=https','--proto-redir','=https','--max-redirs','4','--max-time','14','--max-filesize','32000000','-fsSL','-A','VRCShelf/0.5 (Windows local library)',url],capture_output=True,creationflags=0x08000000 if os.name=="nt" else 0)
    if p.returncode:raise ValueError(p.returncode)
    return p.stdout
class Tags(HTMLParser):
    def __init__(self):
        super().__init__()
        self.tags={}
    def handle_starttag(self,tag,attrs):
        if tag=='meta':
            d=dict(attrs)
            self.tags.setdefault(d.get('property',d.get('name')),d.get('content',''))
def gallery_urls(page,cover):
    source=html.unescape(page).replace(r'\"','"').replace(r'\u003c','<').replace(r'\u003e','>')
    urls=[]
    if 'jinxxy-cdn.com/' in cover:
        folder=cover.split('?')[0].rsplit('/',1)[0]+'/'
        if folder.count('/')>=7:
            urls=re.findall(re.escape(folder)+r'[\w-]+\.(?:png|webp|jpe?g|gif)',source,re.I)
    else:
        for match in re.finditer(r'"covers":\s*(?=\[)',source):
            try:items,_=json.JSONDecoder().raw_decode(source,match.end())
            except ValueError:continue
            urls.extend(item.get('url','') for item in items if isinstance(item,dict) and item.get('type')=='image')
            break
        urls.extend(re.findall(r'<img\s+[^>]*?src="(https://public-files.gumroad.com/[\w-]+)"',source))
        urls=[u for u in urls if (urlparse(u).hostname or '').endswith(('.gumroad.com','.gumroadusercontent.com'))]
    return [u for u in dict.fromkeys(urls) if u and u!=cover][:40]

def gallery(page,cover):
    from concurrent.futures import ThreadPoolExecutor
    def fetch(u):
        try:
            code=key(u)
            if not pic(code).is_file():thumb(get(u),code)
            return code
        except Exception:return None
    with ThreadPoolExecutor(3) as pool:return [x for x in pool.map(fetch,gallery_urls(page,cover)) if x]
def public(retry=()):
    path=HOME/'public.json'
    cache=load(path)
    with (HOME/'index.json').open(encoding='utf8') as f:info=json.loads(f.readline().split(',"items":[')[0]+'}')['info']
    tasks={}
    for p in info['projects']:
        for a in p['avatars']+[p.get('world') or {}]:
            uid=a.get('id','')
            if re.fullmatch(r'(?:avtr|wrld)_[0-9a-f-]{36}',uid):
                tasks[uid]='https://vrchat.com/home/'+('world/' if uid.startswith('wrld') else 'avatar/')+uid
    tasks.update(STORES)
    for k,url in tasks.items():
        if retry and k not in retry:continue
        old=cache.get(k,{})
        if retry:old=dict(old,checked=0)
        if (k not in STORES or old.get('gallerySchema')==2) and (not url.endswith(('/l/gogoloco','/l/pathnard','/l/Bonk')) or old.get('pic') and (old.get('gallery') or url.endswith('/l/Bonk'))) and old.get('url')==url and (k not in ('rexouium','novabeast','nardoragon') or old.get('version')) and time.time()-old.get('checked',0)<(86400*3 if old.get('pic') else 43200) and (not old.get('pic') or pic(old['pic']).is_file()):continue
        row=dict(old,url=url,checked=int(time.time()),gallerySchema=2)
        try:
            page=get(url).decode('utf8','replace')
            parser=Tags()
            parser.feed(page)
            t=parser.tags
            name=t.get('og:title','')
            img=t.get('og:image','')
            if k not in STORES:
                if not re.match(r'https://api\.vrchat\.cloud/api/1/(file|image)/file_',img) or ' by ' not in name:raise ValueError('unavailable')
                name=name.rsplit(' by ',1)[0]
            if not name or not img:raise ValueError('no preview')
            row.update(name=name,desc=(t.get('og:description') or t.get('description') or '')[:360])
            if k in STORES:
                version=re.search(r'(?i)(?:latest version|current version|version:)\s*v?(\d+\.\d+(?:\.\d+)?)',row['desc'])
                if version:row['version']=version[1]
                plain=re.sub('<[^>]+>',' ',page)
                if k=='novabeast':
                    releases=re.findall(r'(?i)Novabeast v(\d+\.\d+(?:\.\d+)?)',plain)
                    if releases:row['version']=max(releases,key=lambda x:list(map(int,x.split('.'))))
                if k=='rexouium':
                    found=re.search(r'(?i)Latest update of (\d+\.\d+(?:\.\d+)?)',plain)
                    if found:row['version']=found[1]
                if k=='nardoragon':
                    try:
                        log=re.sub('<[^>]+>',' ',get('https://nardoragon.com/changelog/').decode('utf8','replace'))
                        found=re.search(r'Version (\d+\.\d+(?:\.\d+)?)\s*·\s*latest',log,re.I)
                        if found:row['version']=found[1]
                    except Exception:pass
            if url=='https://modularmember.wzyss.dev/':
                row.pop('pic',None)
                raise ValueError('collection')
            if url.endswith(('/l/gogoloco','/l/pathnard','/l/Bonk')):
                match=re.search(r'"thumbnail_url":"(https://public-files.gumroad.com/[\w-]+)"', html.unescape(page))
                if match:
                    original=img
                    thumb_code=key(match[1])
                    if not pic(thumb_code).is_file():thumb(get(match[1]),thumb_code)
                    row['pic']=thumb_code
                    row['gallery']=list(dict.fromkeys([key(original)] if pic(key(original)).is_file() else []))
                    row['gallery']+=gallery(page,original)
                    row.pop('error',None)
                    cache[k]=row
                    save(path,cache)
                    continue
            code=key(img)
            if '.gumroad.com/l/' in url or 'jinxxy.com/' in url:
                images=gallery(page,img)
                if images or not old.get('gallery'):row['gallery']=images
            try:
                if not pic(code).exists():thumb(get(img),code)
            except Exception:
                if '.gumroad.com/l/' not in url:raise
                match=re.search(r'"thumbnail_url":"(https://public-files.gumroad.com/[\w-]+)"', html.unescape(page))
                if match:
                    code=key(match[1])
                    if not pic(code).is_file():thumb(get(match[1]),code)
                elif row.get('gallery'):code=row['gallery'][0]
                else:raise
            row['pic']=code
            row.pop('error',None)
        except Exception as e:
            row['error']=str(e)[:70]
            if str(e)=='22' and not old.get('pic'):row.pop('pic',None)
        cache[k]=row
        save(path,cache)
        time.sleep(1)
    print(sum('pic' in x for x in cache.values()),len(cache))
if __name__=='__main__':
    public()
    sys.path.insert(0,str(Path(__file__).resolve().parent))
    from discover import automatic
    automatic()
