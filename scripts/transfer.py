"""Preview and apply conservative Unity package changes with optional live editor coordination."""
import sys,os,re,json,tarfile,hashlib,time,shutil,tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
import editor
from media import HOME,save
HISTORY=HOME/'transfers'
GUID=re.compile(rb'(?m)^guid:\s*([a-f0-9]{32})\s*$')
REF=re.compile(rb'guid:\s*([a-f0-9]{32})')
def check(ok,msg):
    if not ok:raise ValueError(msg)
def digest(f):
    with f.open('rb') as stream:return hashlib.file_digest(stream,'sha256').hexdigest()
def guid(meta):
    with meta.open('rb') as stream:m=GUID.search(stream.read(4096))
    return m[1].decode() if m else ''
def local(root,name):
    parts=name.split('/')
    check(len(parts)>1 and parts[0]=='Assets' and all(x and x not in ('.','..') and x==x.strip(' .') and not re.search(r'[\\:<>|?*"\x00-\x1f]',x) and not os.path.isreserved(x) for x in parts) and not name.lower().endswith('.meta'),'Небезопасный путь в пакете')
    f=root.joinpath(*parts)
    check(f.resolve()==f.absolute() and f.is_relative_to(root/'Assets') and len(str(f))<248,'Ссылка или длинный путь: '+name)
    return f
def preview_difference(f,entry):
    result=dict(oldBytes=f.stat().st_size,newBytes=entry['assetBytes'])
    data=entry.get('sample')
    if not data or result['oldBytes']>262144 or f.suffix.lower() not in ('.prefab','.mat','.unity','.anim','.controller','.asset','.json','.txt','.shader','.cs'):return result
    raw=f.read_bytes()
    if b'\0' in raw or b'\0' in data:return result
    try:
        old=raw.decode('utf-8-sig').splitlines()
        new=data.decode('utf-8-sig').splitlines()
    except UnicodeError:return result
    for i in range(max(len(old),len(new))):
        before=old[i] if i<len(old) else ''
        after=new[i] if i<len(new) else ''
        if before!=after:
            result.update(line=i+1,beforeLine=before.strip()[:160],afterLine=after.strip()[:160])
            break
    return result

def unpack(pack,scratch,apply,preview=False):
    budget=8*1024**2
    entries={};size=0
    with tarfile.open(pack,'r:*',**({'stream':True} if sys.version_info>=(3,13) else {})) as t:
        for i,m in enumerate(t):
            check(i<180000 and m.offset<7*1024**3,'Превышен лимит архива')
            if m.isdir():continue
            check(m.isfile(),'Ссылки внутри пакета не поддерживаются')
            match=re.fullmatch(r'(?:\./)?([a-f0-9]{32})/(asset|asset\.meta|pathname)',m.name)
            if not match:continue
            k,what=match.groups();r=entries.setdefault(k,{})
            check(what not in r,'Повтор записи в архиве')
            stream=t.extractfile(m)
            if what=='pathname':
                check(m.size<4096,'Слишком длинное имя')
                r[what]=stream.read().decode('utf-8-sig').strip('\x00\r\n').removesuffix('\n00').removesuffix('\r')
                continue
            if what=='asset':
                r['assetBytes']=m.size
                if preview and m.size<=min(262144,budget):
                    r['sample']=bytearray();budget-=m.size
            h=hashlib.sha256();size+=m.size
            with (scratch/(k+what)).open('xb') if apply or what=='asset.meta' else open(os.devnull,'wb') as out:
                while data:=stream.read(1024**2):
                    h.update(data);out.write(data)
                    if what=='asset' and 'sample' in r:r['sample'].extend(data)
            r[what]=h.hexdigest();r['size']=r.get('size',0)+m.size
        while t.fileobj.read(1048576):
            check(t.fileobj.tell()<8*1024**3,'Превышен размер пакета')
    check(entries,'Файлы Unity не найдены')
    return entries
def project_files(start):
    check(start.resolve()==start.absolute(),'Ссылка вместо папки проекта')
    pending=[start]
    while pending:
        with os.scandir(pending.pop()) as items:
            for item in items:
                check(not item.is_symlink() and not item.is_junction(),'Обнаружена ссылка внутри проекта')
                if item.is_dir(follow_symlinks=False):pending.append(item.path)
                else:yield item

def project_index(root):
    index={}
    for item in project_files(root/'Assets'):
        if not item.name.endswith('.meta'):continue
        with open(item.path,'rb') as stream:match=GUID.search(stream.read(4096))
        if match:index.setdefault(match[1].decode(),[]).append(Path(item.path[:-5]))
    return index
def used(root,removed,targets):
    refs={}
    for folder in ('Assets','ProjectSettings','Packages'):
        start=root/folder
        if not start.exists():continue
        for item in project_files(start):
            if item.name.lower().endswith(('.jpg','.png','.fbx','.psd','.tga','.wav','.mp3','.mp4','.dll','.zip','.unitypackage')):continue
            if removed and Path(item.path) in removed:continue
            with open(item.path,'rb') as stream:
                tail=b'';offset=0;found=set()
                while data:=stream.read(1048576):
                    buf=tail+data
                    for hit in REF.finditer(buf) if b'guid:' in buf else ():
                        key=hit[1].decode()
                        if key not in targets or key in found:continue
                        found.add(key)
                        pos=stream.tell()
                        stream.seek(0)
                        remaining=offset-len(tail)+hit.start()
                        line=1
                        while remaining>0:
                            part=stream.read(min(remaining,1048576))
                            check(part,'Файл изменился во время проверки')
                            line+=part.count(b'\n');remaining-=len(part)
                        stream.seek(pos)
                        prefix=buf[max(0,hit.start()-180):hit.start()].split(b'\n')[-1]
                        field=re.search(rb'([\w.]+):\s*\{[^{}]*$',prefix)
                        refs.setdefault(key,[]).append(dict(path=Path(item.path).relative_to(root).as_posix(),line=line,field=field[1].decode() if field else 'GUID'))
                    offset+=len(data);tail=buf[-128:]
    return refs
def folder_plan(root,prefab,token=''):
    folder=prefab if prefab.is_dir() else prefab.parent
    check((root/'ProjectSettings/ProjectVersion.txt').is_file() and (prefab.is_dir() or prefab.is_file() and prefab.suffix.lower()=='.prefab') and folder!=root/'Assets','Выбери вложенную папку префаба')
    local(root,prefab.relative_to(root).as_posix())
    index=project_index(root)
    files=[Path(item.path) for item in project_files(folder)]
    targets={folder}
    for path in files:
        targets.update(p for p in path.parents if p.is_relative_to(folder))
        if path.name.endswith('.meta'):
            check(path.with_suffix('').exists(),'Отдельный .meta · '+str(path))
        else:targets.add(path)
    rows=[];changes=[]
    for path in sorted(targets):
        rel=path.relative_to(root).as_posix()
        local(root,rel)
        meta=file_at(root,rel+'.meta')
        check(meta.is_file(),'Нет .meta · '+rel)
        key=guid(meta)
        check(index.get(key)==[path],'Повтор или отсутствие GUID · '+rel)
        directory=path.is_dir()
        rows.append(dict(path=rel,status='remove',guid=key,size=meta.stat().st_size+(0 if directory else path.stat().st_size)))
        for f in ([meta] if directory else [path,meta]):
            changes.append(dict(path=f.relative_to(root).as_posix(),before=digest(f),after='-',backup=key+'asset'+('.meta' if f==meta else ''),folder=False,directory=directory))
    return process(root,dict(project=str(root),package=str(folder),mode='folder',rows=rows,scripts=False),changes,folder,token)

def operation(root,pack,mode,token=''):
    if mode=='folder':return folder_plan(root,pack,token)
    check(mode in ('add','remove','replace','bundle','purge','extended'),'Неизвестная операция')
    remove=mode in ('remove','bundle','purge','extended')
    check(root.resolve()==root.absolute() and (root/'ProjectSettings/ProjectVersion.txt').is_file() and (root/'Assets').is_dir(),'Нет проекта Unity')
    check(pack.is_file() and pack.suffix.lower()=='.unitypackage' and pack.resolve()==pack.absolute(),'Пакет недоступен')
    from media import load
    meta=load(HOME/'catalog.json').get(str(pack),{})
    check(not meta.get('broken'),'Пакет повреждён. Выбери исправную версию или замени файл и обнови библиотеку.')
    HISTORY.mkdir(exist_ok=True,parents=True)
    with tempfile.TemporaryDirectory(dir=HISTORY) as temp:
        scratch=Path(temp);entries=unpack(pack,scratch,bool(token) and not remove,mode=="replace" and not token);index=project_index(root)
        rows=[];jobs=[];seen=set();scripts=False;folders=[]
        # A folder may already have moved in the editor. Resolve by GUID first.
        mapped={}
        for k,r in entries.items():
            path=r.get('pathname','')
            old=index.get(k,[])
            if 'asset' not in r and path!='Assets' and len(old)==1 and old[0].is_dir():
                mapped[local(root,path)]=old[0]
        for k,r in entries.items():
            name=r.get('pathname','')
            if name=='Assets' and 'asset' not in r:continue
            f=local(root,name)
            for parent in f.parents:
                if parent in mapped:
                    name=(mapped[parent]/f.relative_to(parent)).relative_to(root).as_posix()
                    f=local(root,name)
                    break
            meta=Path(str(f)+'.meta')
            check(meta.resolve()==meta.absolute() and f not in seen,'Повтор пути или ссылка: '+name)
            seen.add(f)
            check('asset.meta' in r and guid(scratch/(k+'asset.meta'))==k,'Некорректный GUID: '+name)
            old=index.get(k,[])
            if 'asset' not in r:
                check(b'folderAsset: yes' in (scratch/(k+'asset.meta')).read_bytes(),'Неполная запись: '+name)
                check(not f.exists() or f.is_dir(),'Путь папки занят файлом: '+name)
                if not remove and not f.exists() and not old and not meta.exists():folders.append((f,meta,k))
                continue
            if old and len(old)==1 and old[0].is_file():
                f=old[0];meta=Path(str(f)+'.meta');name=f.relative_to(root).as_posix()
                check(f.resolve()==f.absolute(),'Ссылка: '+name)
                r['before']=digest(f);r['beforeMeta']=digest(meta)
                if r['before']!=r['asset']:status='replace' if mode=='replace' else 'changed'
                elif remove and digest(meta)!=r['asset.meta']:status='changed'
                else:status='remove' if remove else 'same'
            elif old or f.exists() or meta.exists():status='conflict'
            else:status='absent' if remove else 'add'
            modified=status=='changed' and remove
            if modified and mode in ('bundle','purge','extended'):status='remove'
            row=dict(path=name,status=status,size=f.stat().st_size+meta.stat().st_size if modified else r['size'],guid=k,modified=modified)
            rows.append(row)
            if status in ('add','remove','replace'):
                scripts|=f.suffix.lower() in ('.cs','.dll','.asmdef','.asmref','.js','.exe','.bat','.ps1')
                jobs.append((f,meta,k))
        if mode=='extended' and jobs:
            for f,m,k in local_extras(root,index,mapped,jobs,entries):
                entries[k]={'before':digest(f),'beforeMeta':digest(m),'asset':None,'asset.meta':None}
                rows.append(dict(path=f.relative_to(root).as_posix(),guid=k,status='remove',modified=True,extra=True,size=f.stat().st_size+m.stat().st_size))
                jobs.append((f,m,k))
                scripts|=f.suffix.lower()=='.shader'
        changes=[]
        for f,m,k in jobs+folders:
            r=entries[k]
            for x,kind,old in ((f,'asset','before'),(m,'asset.meta','beforeMeta')):
                if kind not in r or (old=='beforeMeta' and 'before' in r and not remove):continue
                changes.append(dict(path=x.relative_to(root).as_posix(),backup=k+kind,before=r.get(old,'-'),after='-' if remove else r[kind],folder='asset' not in r,guard=r.get('beforeMeta') if mode=='replace' and kind=='asset' else None))
        plan=dict(project=str(root),package=str(pack),mode=mode,rows=rows,scripts=scripts,folders=[str(f.relative_to(root)) for f,_,_ in folders])
        result=process(root,plan,changes,scratch,token)
        if mode=='replace' and not token:
            for row in rows:
                if row['status']=='replace':
                    row.update(preview_difference(file_at(root,row['path']),entries[row['guid']]))
        return result

def file_at(root,name):
    f=local(root,name.removesuffix('.meta'))
    path=root/name
    check(path.resolve()==path.absolute(),'Ссылка вместо файла')
    return path

def local_extras(root,index,mapped,jobs,entries):
    # Only follow linked resources within the GUID-matched product directory.
    common=Path(os.path.commonpath([str(f.parent) for f,_,_ in jobs]))
    if common==root/'Assets' or common not in mapped.values():return []
    candidates={}
    for key,paths in index.items():
        if len(paths)!=1 or key in entries:continue
        f=paths[0]
        if f.is_relative_to(common) and f.suffix.lower() in ('.mat','.shader','.anim','.controller','.overridecontroller','.mask') and f.is_file():
            local(root,f.relative_to(root).as_posix())
            candidates[key]=(f,Path(str(f)+'.meta'),key)
    if not candidates:return []
    connected={key for _,_,key in jobs}
    graph={}
    for f,m,key in jobs+list(candidates.values()):
        if f.suffix.lower() in ('.fbx','.png','.jpg','.wav','.mp4') or f.stat().st_size>32*1024**2:continue
        for match in REF.finditer(f.read_bytes()):
            other=match[1].decode()
            if other in candidates or other in connected:
                graph.setdefault(key,set()).add(other);graph.setdefault(other,set()).add(key)
    queue=list(connected)
    while queue:
        for key in graph.get(queue.pop(),()):
            if key not in connected:connected.add(key);queue.append(key)
    return [candidates[k] for k in sorted(connected) if k in candidates]

def dependency_plan(root,plan,targets):
    # A retained asset also retains every package file that it needs.
    by_path={r['path'].casefold():k for k,r in targets.items()}
    edges={};incoming={};internal=0
    for target,locations in used(root,set(),targets).items():
        for ref in locations:
            owner=by_path.get(ref['path'].removesuffix('.meta').casefold())
            if owner==target:continue
            if owner:
                edges.setdefault(owner,[]).append((target,ref));internal+=1
            else:incoming.setdefault(target,[]).append(ref)
    plan['internal']=internal
    for k,row in targets.items():
        for ref in row.pop('refs',[]):incoming.setdefault(k,[]).append(ref)
    keep=set(incoming)
    pending=list(keep)
    while pending:
        src=pending.pop()
        for dst,ref in edges.get(src,[]):
            if dst not in keep:
                keep.add(dst);pending.append(dst)
            if plan['mode']=='bundle':
                incoming.setdefault(dst,[]).append(dict(ref,indirect=True))
    for k,locations in incoming.items():
        row=targets[k]
        row['refs']=sorted(locations,key=lambda x:(x.get('indirect',False),x['path'],x.get('line',0)))
        if plan['mode']=='bundle':row['status']='shared'
        elif row['status']!='used':row['risk']=True
    plan['impact']=sorted({r['path'] for refs in incoming.values() for r in refs if not r.get('indirect')})
    return keep

def process(root,plan,changes,source,token):
    rows=plan['rows']
    targets={r['guid']:r for r in rows if r['status']=='remove'}
    bundle=plan['mode'] in ('bundle','purge','extended')
    if targets and not bundle:
        refs=used(root,{file_at(root,c['path']) for c in changes if c['after']=='-'},targets)
        for k,locations in refs.items():targets[k].update(status='used',refs=sorted(locations,key=lambda x:x['path']))
    plan['opened']=(root/'Temp/UnityLockfile').exists()
    dirs=[(file_at(root,c['path']).with_suffix(''),c['after']) for c in changes if c.get('directory')]
    if dirs and plan['opened']:plan['editorError']='Для операции с папкой закрой проект. Изменения не внесены.'
    elif plan['opened'] and changes:
        try:
            watched={r['path']:r for r in rows if r['status'] in ('remove','used','replace')}
            for name,location in sorted(editor.inspect(root,list(watched))):
                if name in watched:
                    row=watched[name];row['status']='used'
                    row.setdefault('refs',[]).append(dict(path=location,field='Unity'))
        except ValueError as e:plan['editorError']=str(e)
    if targets and bundle:
        keep=dependency_plan(root,plan,targets)
        if plan['mode']=='bundle':
            changes[:]=[c for c in changes if c['backup'][:32] not in keep]
    plan['blocked']=bool(plan.get('editorError')) or any(x['status'] in ('used','conflict') for x in rows)
    plan['token']=hashlib.sha256(json.dumps([plan,changes],sort_keys=True).encode()).hexdigest()
    if not token:return plan
    check(token==plan['token'] and not plan['blocked'] and any(not c['folder'] for c in changes),'План изменился или есть конфликты. Проверь изменения заново.')
    log=HISTORY/str(time.time_ns());log.mkdir(parents=True)
    save(log/'plan.json',plan);save(log/'changes.json',changes)
    temp=root/'Temp'
    check(temp.resolve()==temp.absolute(),'Ссылка вместо Temp')
    temp.mkdir(exist_ok=True)
    stage=Path(tempfile.mkdtemp(prefix='Shelf-',dir=temp))
    paths=[];uncertain=False
    try:
        for i,c in enumerate(changes):
            path=file_at(root,c['path']);paths.append(path)
            check(bool(re.fullmatch('[a-f0-9]{32}asset(?:[.]meta)?',c['backup'])),'Повреждён журнал')
            if c['before']!='-':
                shutil.copyfile(path,log/c['backup'])
                check(digest(log/c['backup'])==c['before'],'Изменён оригинал')
            if c['after']!='-':
                src=source/c['backup']
                check(src.resolve()==src.absolute(),'Ссылка в журнале')
                shutil.copyfile(src,stage/f'new{i}')
                check(digest(stage/f'new{i}')==c['after'],'Ошибка проверки файла')
        for path,c in zip(paths,changes):
            check((digest(path) if path.exists() else '-')==c['before'],'Изменён файл '+path.name)
            if c.get('guard'):check(digest(file_at(root,c['path']+'.meta'))==c['guard'],'Изменён GUID или настройки')
        check((temp/'UnityLockfile').exists()==plan['opened'],'Состояние редактора изменилось')
        uncertain=True
        if plan['opened']:
            (stage/'moves.tsv').write_text(''.join(f"{p}\t{c['before']}\t{c['after']}\t{'folder' if c['folder'] else 'file'}\n" for p,c in zip(paths,changes)),'utf8')
            try:editor.commit(root,stage)
            except ValueError:
                if not (stage/'committed').exists():raise ValueError('Нет подтверждения Unity. Проверь состояние проекта и журнал '+str(log))
            check((stage/'committed').exists(),'Unity остановила операцию. Проверь открытые объекты и повтори сверку.')
        else:
            written=[];removed=[];created=[]
            try:
                for i,(path,c) in enumerate(zip(paths,changes)):
                    check(not (temp/'UnityLockfile').exists(),'Проект открыт во время операции')
                    path.parent.mkdir(parents=True,exist_ok=True)
                    if c.get('directory') and c['after']!='-':
                        directory=path.with_suffix('')
                        directory.mkdir();created.append(directory)
                    if c['folder']:path.with_suffix('').mkdir(exist_ok=True)
                    if c['before']!='-':path.rename(stage/f'old{i}')
                    if c['after']!='-':
                        (stage/f'new{i}').rename(path);written.append(i)
                for directory,after in sorted(dirs,reverse=True):
                    if after=='-':
                        check(not (temp/'UnityLockfile').exists(),'Открыт проект')
                        directory.rmdir();removed.append(directory)
            except Exception:
                for directory in reversed(removed):directory.mkdir(exist_ok=True)
                for i in reversed(range(len(paths))):
                    if i in written:paths[i].rename(stage/f'new{i}')
                    if (stage/f'old{i}').exists():(stage/f'old{i}').rename(paths[i])
                for directory in reversed(created):directory.rmdir()
                uncertain=False
                raise
        count=sum(not c['path'].endswith('.meta') for c in changes)
        receipt=dict(id=log.name,project=str(root),package=plan['package'],mode=plan['mode'],count=count,when=int(time.time()),undoOf=plan.get('undoOf'))
        save(log/'done.json',receipt)
        uncertain=False
        return dict(count=count,log=str(log),id=log.name)
    finally:
        if not uncertain:shutil.rmtree(stage,ignore_errors=True)

def read(f):return json.loads(f.read_text('utf8'))
def history(root):
    items=[]
    for f in HISTORY.glob('*/done.json'):
        if f.parent.name.isdigit() and f.resolve()==f.absolute():
            r=read(f)
            if r['project']==str(root) and r['id']==f.parent.name:items.append(r)
    undone={r['undoOf'] for r in items}
    return sorted([dict(r,undone=r['id'] in undone) for r in items],key=lambda r:r['id'],reverse=True)

def undo(root,ident,token=''):
    check(ident.isdigit() and any(r['id']==ident and not r['undone'] for r in history(root)),'Операция недоступна')
    log=HISTORY/ident
    old=read(log/'plan.json');index=project_index(root)
    rows={};changes=[]
    for c in read(log/'changes.json'):
        if c['folder']:continue
        c['before'],c['after']=c['after'],c['before']
        changes.append(c)
        name=c['path'].removesuffix('.meta');path=file_at(root,c['path']);key=c['backup'][:32]
        status='remove' if c['after']=='-' else 'add' if c['before']=='-' else 'replace'
        row=rows.setdefault(name,dict(path=name,status=status,size=0,guid=key))
        if (digest(path) if path.is_file() else '-')!=c['before'] or (path.exists() and not path.is_file()) or index.get(key,[])!=([] if status=='add' else [root/name]) or (c.get('guard') and digest(file_at(root,name+'.meta'))!=c['guard']):
            row['status']='conflict'
        if c['after']!='-':
            check(re.fullmatch('[a-f0-9]{32}asset(?:[.]meta)?',c['backup']) and digest(log/c['backup'])==c['after'],'Повреждён оригинал')
            row['size']+=(log/c['backup']).stat().st_size
        else:row['size']+=path.stat().st_size if path.is_file() else 0
    return process(root,dict(project=str(root),package=old['package'],mode='undo',undoOf=ident,rows=list(rows.values()),scripts=old['scripts']),changes,log,token)
if __name__=='__main__':
    try:
        root=Path(sys.argv[1]);arg,mode=sys.argv[2:4];token=sys.argv[4] if len(sys.argv)>4 else ''
        print(json.dumps(history(root) if mode=='history' else undo(root,arg,token) if mode=='undo' else operation(root,Path(arg),mode,token)))
    except Exception as e:print(json.dumps(dict(error=str(e)[:360])))
