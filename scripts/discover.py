"""Public storefront lookups. Only short product search terms leave this process."""
import sys,re,html,json,time,os
from pathlib import Path
from urllib.parse import quote
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0,str(Path(__file__).resolve().parent))
from media import HOME,load,save,get,Tags,key,pic,thumb,gallery
CACHE=HOME/'matches'
CACHE.mkdir(exist_ok=True)
def terms(s):
    s=re.sub(r'([a-z])([A-Z])',r'\1 \2',s)
    s=re.sub(r'(?i)vrmodels_store_|\.unitypackage|(?:^|[\s_+-])v?\d+(?:[._]\d+)*\b|[0-9a-f]{16,}',' ',s)
    s=re.sub(r'[^a-zA-Z0-9 ]',' ',s).lower()
    s=re.sub(r'nova beast','novabeast',s)
    return list(dict.fromkeys(x for x in s.split() if len(x)>1 and x not in 'for vrchat vrc unity package prefab the by avatar vrcfury version original'.split()))
def results(query):
    sources=[
        ('https://gumroad.com/discover?query=',r'<a href="(https://[\w-]+\.gumroad\.com/l/[\w-]+)(?:\?[^"]*)?">([^<]+)</a>',''),
        ('https://jinxxy.com/market/browse?search_query=',r'href="(/[\w.-]+/[\w.-]+)"><div[^>]*></div><div[^>]*><img [^>]*?alt="([^"]+)"','https://jinxxy.com')]
    def search(pair):
        url,pat,prefix=pair
        try:page=get(url+quote(query)).decode('utf8','ignore')
        except Exception:return []
        return [(prefix+href,html.unescape(title).strip()) for href,title in re.findall(pat,page)]
    with ThreadPoolExecutor(max_workers=2) as pool:
        for hits in pool.map(search,sources):yield from hits
def score(query,title,url,bases):
    title=re.sub(r' by .+ on Jinxxy$','',title,flags=re.I)
    a=set(terms(query));b=set(terms(title));author=url.split('/')[3] if 'jinxxy.com/' in url else url.split('//')[1].split('.')[0]
    b.update(set(terms(author))&a)
    known={'rexouium','novabeast','nardoragon','naali','mayu','hyenid','winterpaw','canis','delphy','druffle','stellaura','pupper','regulus','bennett','zinpia','nanami','biscotti','usagi'}
    target=set(terms(' '.join(bases)))|a.intersection(known)
    if target and b&known and not b.intersection(target):return 0
    words=a-known
    if not words:return 100 if a==b-{'pc','quest','android'} else 0
    if not words&b:return 0
    cover=len(a&b)/len(a)
    precision=len(a&b)/max(1,len(b-target|a&b))
    return round(100*(.72*cover+.28*precision)) if cover>=.6 else 0
def inspect(url):
    page=get(url).decode('utf8','replace');parser=Tags();parser.feed(page)
    t=parser.tags;image=t['og:image'];code=key(image)
    if not pic(code).is_file():thumb(get(image),code)
    desc=(t.get('og:description') or t.get('description') or '')[:360]
    version=re.search(r'(?i)(?:latest version|current version|version:)\s*v?(\d+\.\d+(?:\.\d+)?)',desc)
    return dict(url=url,name=t['og:title'],desc=desc,pic=code,gallery=gallery(page,image),version=version[1] if version else '')
def confident(items,query,row):
    if not items or items[0]['score']<94 or len(terms(query))<2:return False
    def author(item):
        url=item['url'].split('/')
        slug=url[3] if url[2]=='jinxxy.com' else url[2].split('.')[0]
        return re.sub('[^a-z0-9]','',slug.lower())
    best=items[0];creator=author(best)
    if len(items)>1 and items[1]['score']+8>best['score'] and creator!=author(items[1]):return False
    evidence=' '.join(row.get('evidence',[])+row.get('objects',[]))
    normalized=re.sub('[^a-z0-9]','',evidence.lower())
    by_author=len(creator)>=4 and creator in normalized
    by_base=bool(set(terms(' '.join(row['bases'])))&set(terms(best['name'])))
    aliases={'texture','retexture','textures','addon','bundle','pack','patch','conversion','edit','dlc','preset','outfit'}
    q=set(terms(query))
    if (set(terms(best['name']))-q)&aliases:return False
    if any(v['score']>=best['score']-6 and author(v)!=creator for v in items[1:]):return False
    shared=(q&set(terms(evidence)))-set(terms(' '.join(row['bases'])))-{'hair','ears','tail','shirt','pants','jacket','pack','set','outfit','eyes'}
    same_seller=len(items)>1 and author(items[1])==creator and items[1]['name']==best['name'] and items[1]['url'].split('/')[2]!=best['url'].split('/')[2]
    return by_author or (by_base and (same_seller or len(shared)>=2))
def identity(row):
    return key(json.dumps([row.get(k) for k in ('title','bases','objects','evidence')],ensure_ascii=False))
def find(path,row,manual=''):
    dest=CACHE/(row['sha']+'.json')
    query=' '.join(terms(manual or row.get('title') or Path(path).stem)[:7])[:72]
    old=load(dest)
    if not manual and old.get('identity')==identity(row) and time.time()-old.get('checked',0)<(604800 if old.get('items') else 86400):return old
    if len(query)<4 or (not manual and len(terms(query))<2):
        result=dict(items=[],query=query,auto=False,identity=identity(row),checked=int(time.time()))
        if not manual:save(dest,result)
        return result
    hits={}
    for url,title in results(query):
        if not url.isascii():continue
        n=score(query,title,url,row['bases'])
        if n:hits[url]=n
    items=[]
    for url in sorted(hits,key=hits.get,reverse=True)[:(4 if manual else 2)]:
        try:
            item=inspect(url)
            item['score']=min(hits[url],score(query,item['name'],url,row['bases']))
            if item['score']:items.append(item)
        except Exception:continue
    items.sort(key=lambda i:-i['score'])
    result=dict(items=items,query=query,auto=confident(items,query,row) and not manual,identity=identity(row),manual=bool(manual),checked=int(time.time()))
    if items or not old.get('items'):save(dest,result)
    return result
def automatic():
    rows=load(HOME/'catalog.json')
    todo=[]
    for path,r in rows.items():
        if not path.lower().endswith('.unitypackage') or r.get('store') or r.get('broken') or r['category'][:2] not in ('01','02','03','04','05','06','07','09','10'):continue
        words=terms(r.get('title') or Path(path).stem)
        if len(words)<2 or any(w in words for w in ('backup','private','personal','copy')):continue
        old=load(CACHE/(r['sha']+'.json'))
        if time.time()-old.get('checked',0)<(604800 if old.get('items') else 86400):continue
        todo.append((path,r))
    queries={}
    for path,r in sorted(todo,key=lambda x:(not x[1].get('title'),x[1]['category'])):
        group=(r.get('title') or Path(path).stem,tuple(r['bases']))
        if group in queries:
            res=dict(queries[group],identity=identity(r))
            res['auto']=not res.get('manual') and confident(res['items'],res['query'],r)
            save(CACHE/(r['sha']+'.json'),res)
            continue
        if len(queries)>=5:break
        queries[group]=find(path,r);time.sleep(.6)
if __name__=='__main__':
    if len(sys.argv)==1:automatic()
    else:
        path=sys.argv[1]
        print(json.dumps(find(path,load(HOME/'catalog.json')[path],bytes.fromhex(sys.argv[2]).decode())))
