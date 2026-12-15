"""Read ZIP versions and selectively restore checked Unity file pairs."""
import sys,os,zipfile,zlib,hashlib,json,difflib,shutil,tempfile
from pathlib import Path
from contextlib import ExitStack
sys.path.insert(0,str(Path(__file__).resolve().parent))
import snapshot
from transfer import check,used,GUID,project_index

def valid(name):
    parts=name.split('/')
    check(len(parts)>1 and parts[0] in snapshot.PARTS and all(
        p and p==p.rstrip(' .') and not os.path.isreserved(p) and '\\' not in p
        for p in parts),'Небезопасный путь · '+name)
    check(not name.lower().endswith(('.tmp','.temp')) and not parts[-1].startswith('~$') and parts[-1].lower()!='thumbs.db','Временный файл · '+name)

def manifest(z):
    result={};seen=set()
    for f in z.infolist():
        if f.is_dir():continue
        n=f.filename
        if n.lower().endswith(('.tmp','.temp','/thumbs.db')) or n.split('/')[-1].startswith('~$'):continue
        valid(n)
        check(n.casefold() not in seen,'Повтор пути · '+n)
        seen.add(n.casefold());result[n]=(f.file_size,f.CRC)
    check('ProjectSettings/ProjectVersion.txt' in result,'Нет версии Unity в архиве')
    return result

def live(root,full=False):
    from concurrent.futures import ThreadPoolExecutor
    before=snapshot.inventory(root)
    cache=snapshot.cache_path(root)
    try:old={} if full else json.loads(cache.read_bytes())
    except (OSError,ValueError):old={}
    result={};pending=[]
    for path,(length,stamp) in before.items():
        k=old.get(path)
        if k and k[:2]==[length,stamp]:result[path]=k[2]
        else:pending.append(path)
    def hash_batch(batch):
        for path in batch:
            crc=0
            with open(path,'rb') as f:
                while chunk:=f.read(1048576):crc=zlib.crc32(chunk,crc)
            result[path]=crc
    if pending:
        with ThreadPoolExecutor(max_workers=4) as pool:list(pool.map(hash_batch,[pending[i::4] for i in range(4)]))
        check(before==snapshot.inventory(root),'Проект изменился при сравнении. Повтори проверку.')
        snapshot.cache_inventory(root,before,result)
    offset=len(str(root))+1
    return {path[offset:].replace(os.sep,'/'):(info[0],result[path]) for path,info in before.items()}

def compare(a,b):
    names=sorted({n.removesuffix('.meta') for n in a.keys()|b.keys() if a.get(n)!=b.get(n)})
    def total(src,n):return sum(src.get(x,(0,))[0] for x in (n,n+'.meta'))
    rows=[]
    for n in names:
        old=n in a or n+'.meta' in a
        new=n in b or n+'.meta' in b
        rows.append([n,'change' if old and new else 'add' if new else 'drop',total(a,n),total(b,n),a.get(n+'.meta')!=b.get(n+'.meta'),n not in a and n not in b])
    return rows

def checked(root,n):
    valid(n)
    f=root/n
    check(f.resolve()==f.absolute() and not f.is_symlink() and not f.is_junction(),'Ссылка · '+n)
    return f

def textdiff(root,a,b,name):
    def lines(src):
        if src:
            if name not in src.NameToInfo:return []
            check(src.getinfo(name).file_size<=2**21,'Файл больше 2 МиБ')
            raw=src.read(name)
        else:
            f=checked(root,name)
            if not f.is_file():return []
            with f.open('rb') as stream:raw=stream.read(2**21+1)
        check(len(raw)<=2**21 and b'\0' not in raw,'Двоичный или большой файл')
        return raw.decode('utf-8-sig').splitlines()
    try:
        x,y=lines(a),lines(b)
        check(len(x)+len(y)<50000,'Слишком много строк')
        rows=[]
        for s in difflib.unified_diff(x,y,'A','B',n=2,lineterm=''):
            if len(rows)>=400:rows.append('… Показаны первые 400 строк');break
            rows.append(s[:500])
        return rows or ['Строки совпадают. Возможны изменения кодировки, переносов или .meta.']
    except (UnicodeError,ValueError) as e:
        return ['Текстовое сравнение недоступно · '+('не UTF-8' if isinstance(e,UnicodeError) else str(e))]

def closed(root):
    check(not (root/'Temp/UnityLockfile').exists(),'Для отката закрой этот проект в Unity.')

def signature(stream):
    return hashlib.file_digest(stream,'sha256').hexdigest()

def plan(root,z,a,selected,allow):
    check(0<len(selected)<=5000,'Выбери от 1 до 5000 строк')
    jobs=[];ignored=set();lost=set();newids={};destinations=set()
    index=None;folders=set()
    for name in sorted(set(selected)):
        path=checked(root,name)
        check(not name.lower().endswith('.meta') and not path.is_dir(),'Выбери файл, не метаданные папки · '+name)
        check(name in a or path.is_file(),'Файл отсутствует · '+name)
        check(name in a or allow,'Убранные файлы требуют отдельного подтверждения')
        check(name in a or (not any(p.lower().endswith('.temp') for p in name.split('/')) and name!='ProjectSettings/ProjectVersion.txt'),'Нельзя убирать служебные файлы или содержимое .temp · '+name)
        if name.startswith('Assets/'):
            check((name in a)==(name+'.meta' in a) and path.exists()==Path(str(path)+'.meta').exists(),'Неполная пара с .meta · '+name)
        extra=[]
        for parent in path.parents:
            if parent.is_dir():break
            check(not parent.exists() and parent!=root,'Путь занят · '+str(parent))
            if parent in folders:continue
            folders.add(parent)
            meta=parent.relative_to(root).as_posix()+'.meta'
            check(not (root/meta).exists(),'Обнаружены отдельные метаданные · '+meta)
            check(meta in a or not meta.startswith('Assets/'),'Нет метаданных папки · '+meta)
            if meta in a:extra.append(meta)
        for n in (*extra,name,name+'.meta'):
            f=checked(root,n)
            check(f not in destinations,'Повтор пути · '+n)
            destinations.add(f)
            old=new='';g=h=None
            if f.exists():
                with f.open('rb') as s:old=signature(s)
            if n in a:
                with z.open(n) as s:new=signature(s)
            if old==new:continue
            if n.endswith('.meta'):
                if old:
                    with f.open('rb') as s:g=GUID.search(s.read(4096))
                if new:
                    with z.open(n) as s:h=GUID.search(s.read(4096))
                if g and (not h or h[1]!=g[1]):lost.add(g[1].decode())
                if h and (not g or h[1]!=g[1]):
                    if index is None:index=project_index(root)
                    k=h[1].decode()
                    check(k not in newids and not index.get(k),'GUID уже занят · '+name)
                    newids[k]=name
            if not new:
                check(allow,'Потребуется убрать файл · '+n)
                ignored.add(f)
            jobs.append([n,old,new,a[n][0] if new else 0])
    check(jobs,'Выбранные файлы уже совпадают с версией.')
    # Replaced files are checked against the incoming bytes below.
    ignored.update(root/n for n,old,new,_ in jobs if old and new)
    refs=used(root,ignored,lost) if lost else {}
    if lost:
        from transfer import REF
        for n,_,new,size in jobs:
            if not new:continue
            with z.open(n) as s:
                tail=b''
                while chunk:=s.read(1048576):
                    for key in set(REF.findall(tail+chunk)):
                        if key.decode() in lost:refs.setdefault(key.decode(),[]).append({'path':n+' (из версии)'})
                    tail=chunk[-64:]
    blockers=sorted({r['path'] for group in refs.values() for r in group})
    folders=sorted(str(p.relative_to(root)) for p in folders)
    changed=set()
    for n,old,new,_ in jobs:
        if old and new:
            meta=root/(n.removesuffix('.meta')+'.meta')
            if meta.is_file():
                with meta.open('rb') as f:match=GUID.search(f.read(4096))
                if match:changed.add(match[1].decode())
    shared=used(root,destinations,changed) if changed else {}
    outside=sorted({r['path'] for group in shared.values() for r in group})
    return dict(shared=outside,jobs=jobs,folders=folders,blocked=blockers,token=hashlib.sha256(json.dumps([str(root),jobs,folders,blockers,outside]).encode()).hexdigest())

def apply(root,z,review,out,seq):
    closed(root)
    check(not review['blocked'],'Остались внешние ссылки')
    temp=root/'Temp'
    check(temp.resolve()==temp.absolute(),'Ссылка вместо Temp')
    temp.mkdir(exist_ok=True)
    stage=Path(tempfile.mkdtemp(prefix='ShelfDiff-',dir=temp))
    moved=[];written=[];created=[]
    try:
        for i,(n,old,new,_) in enumerate(review['jobs']):
            if new:
                with z.open(n) as s,(stage/f'n{i}').open('xb') as f:shutil.copyfileobj(s,f)
                with (stage/f'n{i}').open('rb') as f:check(signature(f)==new,'Архив изменился')
        backup=snapshot.capture(root,out,seq,True,reason='partial')
        for folder in review['folders']:
            closed(root)
            directory=checked(root,Path(folder).as_posix())
            directory.mkdir();created.append(directory)
        for i,(n,old,new,_) in enumerate(review['jobs']):
            closed(root)
            path=checked(root,n)
            if old:
                with path.open('rb') as s:check(signature(s)==old,'Изменён файл · '+n)
                saved=stage/f'o{i}';path.rename(saved);moved.append((saved,path))
            if new:
                check(not path.exists(),'Путь занят · '+n)
                (stage/f'n{i}').rename(path);written.append((path,stage/f'n{i}'))
        closed(root)
    except Exception:
        try:
            for path,saved in reversed(written):path.rename(saved)
            for saved,path in reversed(moved):saved.rename(path)
            for directory in reversed(created):directory.rmdir()
        except Exception as e:raise ValueError('Нужна проверка восстановления · '+str(stage)) from e
        shutil.rmtree(stage,ignore_errors=True)
        raise
    shutil.rmtree(stage,ignore_errors=True)
    return backup

def run(root,source,target,request,out=None,seq=None):
    check(root.absolute()==root.resolve() and (root/'ProjectSettings/ProjectVersion.txt').is_file(),'Проверь путь проекта')
    with ExitStack() as stack:
        def opened(path):
            import versions
            return versions.opened(stack,path)
        z=opened(source)
        op=request['op']
        if op=='deps':
            from unity_diff import dependencies
            data=dependencies(z,request['names'])
            names=[n for n in data['files'] if n.startswith('Assets/')]
            data['changed']=[]
            if names:
                disk=live(root)
                for n in names:
                    for part in (n,n+'.meta'):
                        entry=z.NameToInfo.get(part)
                        if disk.get(part)!=((entry.file_size,entry.CRC) if entry else None):
                            data['changed'].append(n);break
            return data
        if op in ('text','list','objects'):
            other=opened(target) if target else None
            if op=='objects':
                from unity_diff import semantic
                n=request['name'];valid(n)
                check(n.lower().endswith(('.prefab','.unity')),'Выбери сцену или префаб')
                def read_yaml(src):
                    if src:
                        if n not in src.NameToInfo:return ''
                        check(src.getinfo(n).file_size<64*1024**2,'Файл больше 64 МиБ')
                        raw=src.read(n)
                    else:
                        f=checked(root,n)
                        if not f.exists():return ''
                        check(f.stat().st_size<64*1024**2,'Файл больше 64 МиБ')
                        raw=f.read_bytes()
                    return raw.decode('utf-8-sig')
                return semantic(read_yaml(z),read_yaml(other))
            if op=='text':return textdiff(root,z,other,request['name'])
            return compare(manifest(z),manifest(other) if other else live(root,request.get("full",False)))
        check(op in ('plan','apply'),'Неизвестный режим')
        review=plan(root,z,manifest(z),request['names'],request.get('allow') is True)
        if op=='plan':return review
        check(review['token']==request['token'],'Файлы изменились. Сверь изменения ещё раз.')
        return apply(root,z,review,out,seq)

if __name__=='__main__':
    try:
        root,source,target,out,seq=sys.argv[1:]
        print(json.dumps(run(Path(root),Path(source),Path(target) if target else None,json.load(sys.stdin),Path(out),int(seq))))
    except Exception as e:print(json.dumps({'error':str(e)[:500]}))
