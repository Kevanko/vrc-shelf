"""Local project creation, file inventory and guarded Unity asset removal."""
import os,sys,json,shutil,tempfile,re,subprocess
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
import transfer as t
from transfer import check
VCC=Path(os.environ['LOCALAPPDATA'])/'VRChatCreatorCompanion'
LIB=Path(os.environ['SHELF_ROOT'])/'VRC Shelf/Projects/01 - Аватары'
def clean(s):
    check(s and len(s)<=90 and s==s.strip(' .') and not os.path.isreserved(s) and not re.search(r'[\\/:*?"<>|\x00-\x1f]',s),'Недопустимое имя')
    return s
def templates():
    result=[]
    for base in (VCC/'VRCTemplates',VCC/'Templates'):
        for p in base.glob('*'):
            f=p/'ProjectSettings/ProjectVersion.txt'
            if not f.is_file() or p.resolve()!=p.absolute():continue
            ver=f.read_text('utf8').splitlines()[0].split()[-1]
            result.append(dict(name=p.name,path=str(p),version=ver,installed=((Path('C:/Program Files/Unity/Hub/Editor')/ver/'Editor/Unity.exe' if os.name=='nt' else Path.home()/'Unity/Hub/Editor'/ver/'Editor/Unity')).is_file()))
    return result
def create(req,source=None):
    cat=LIB/clean(req.get('category') or 'Без категории')
    target=cat/clean(req['name'])
    check(cat.resolve()==cat.absolute() and not (cat/'ProjectSettings').exists() and not target.exists(),'Проверь категорию и имя. Папка уже занята или содержит проект.')
    if source is None:
        row=next((x for x in templates() if x['path']==req['template'] and x['version']==req['version']),None)
        check(row,'Нет подходящего шаблона VCC')
        source=Path(row['path'])
    check((source/'ProjectSettings/ProjectVersion.txt').is_file() and source.resolve()==source.absolute(),'Не найден проект')
    check(not (source/'Temp/UnityLockfile').exists(),'Сначала закрой исходный проект')
    from snapshot import inventory
    before=inventory(source)
    cat.mkdir(exist_ok=True,parents=True)
    with tempfile.TemporaryDirectory(dir=cat,prefix='.creating-') as tmp:
        stage=Path(tmp)/'new'
        for part in ('Assets','ProjectSettings','Packages'):(stage/part).mkdir(parents=True)
        for path in before:
            dest=stage/Path(path).relative_to(source)
            dest.parent.mkdir(parents=True,exist_ok=True)
            shutil.copy2(path,dest)
        check(inventory(source)==before,'Исходный проект изменился')
        stage.rename(target)
    return dict(path=str(target))
def files(root):
    check(root.resolve()==root.absolute(),'Проверь путь проекта')
    entries=[]
    for parent,dirs,names in os.walk(root,onerror=lambda e: (_ for _ in ()).throw(e)):
        p=Path(parent)
        dirs[:]=[d for d in dirs if not d.startswith('.') and d.lower() not in ('library','logs','temp','obj','node_modules','graphify-out') and not (p/d).is_junction() and not (p/d).is_symlink()]
        for n in names:
            if n.lower().endswith(('.meta','.tmp','.temp')):continue
            f=p/n
            if f.is_symlink():continue
            st=f.stat()
            entries.append([f.relative_to(root).as_posix(),st.st_size,int(st.st_mtime)])
    return entries
def duplicates(root):
    from collections import defaultdict
    groups=defaultdict(list);result=[]
    for n,size,_ in files(root):
        if size and n.startswith('Assets/'):groups[size].append(n)
    for size,items in groups.items():
        if len(items)<2:continue
        buckets=defaultdict(list)
        for n in items:buckets[t.digest(t.local(root,n))].append(n)
        result.extend([dict(files=g,size=size) for g in buckets.values() if len(g)>1])
    return sorted(result,key=lambda r:-r['size']*(len(r['files'])-1))
def other_refs(root,targets):
    remaining={key.encode('ascii') for key in targets if re.fullmatch('[a-f0-9]{32}',key)}
    found=set()
    for folder in ('Assets','ProjectSettings','Packages'):
        start=root/folder
        if not start.is_dir():continue
        for item in t.project_files(start):
            if not remaining:return sorted(found)
            if item.name.lower().endswith(('.unity','.prefab','.png','.jpg','.jpeg','.psd','.spp','.fbx','.wav','.mp3','.dll','.zip','.unitypackage','.blend','.tga','.exr','.mp4')):continue
            with open(item.path,'rb') as stream:
                tail=b''
                meta=item.name.lower().endswith('.meta')
                while chunk:=stream.read(262144):
                    buf=tail+chunk
                    if meta and stream.tell()==len(buf):
                        buf=t.GUID.sub(b'',buf,count=1)
                    if b'guid:' in buf:
                        for hit in t.REF.finditer(buf):
                            if hit[1] in remaining:
                                found.add(hit[1].decode());remaining.remove(hit[1])
                    tail=buf[-64:]
    return sorted(found)
def single(root,n,token=''):
    f=t.local(root,n)
    meta=t.file_at(root,n+'.meta')
    check(f.is_file() and meta.is_file(),'Нет файла или пары .meta. Удаление недоступно.')
    key=t.guid(meta)
    check(key and t.project_index(root).get(key)==[f],'Проверь идентификатор файла. Найдены дубли или повреждён .meta.')
    check(not (root/'Temp/UnityLockfile').exists(),'Для удаления отдельного файла закрой этот проект')
    rows=[dict(path=n,status='remove',size=f.stat().st_size,guid=key)]
    changes=[dict(path=n+suffix,before=t.digest(path),after='-',backup=key+'asset'+suffix,folder=False) for suffix,path in [('',f),('.meta',meta)]]
    return t.process(root,dict(project=str(root),mode='single',package=n,rows=rows,scripts=False),changes,root,token)
def links(root,n):
    f=t.local(root,n);meta=t.file_at(root,n+'.meta')
    check(f.is_file(),'Файл не найден')
    key=t.guid(meta) if meta.is_file() else ''
    refs=t.used(root,{f,meta},{key}).get(key,[]) if key else []
    keys=set()
    if f.suffix.lower() in ('.prefab','.mat','.unity','.anim','.asset','.controller','.overridecontroller','.playable','.shadergraph'):
        with f.open('rb') as stream:
            tail=b''
            while chunk:=stream.read(1048576):
                keys.update(k.decode() for k in t.REF.findall(tail+chunk))
                tail=chunk[-64:]
    idx=t.project_index(root) if keys else {}
    return dict(incoming=refs,outgoing=sorted({x.relative_to(root).as_posix() for k in keys for x in idx.get(k,[])}),meta=bool(key),missing=sum(k not in idx for k in keys))
def pick():
    import tkinter as tk
    from tkinter import filedialog
    win=tk.Tk();win.withdraw();win.attributes('-topmost',True)
    p=filedialog.askdirectory(parent=win,title='Папка VPM с package.json')
    win.destroy()
    if not p:return {}
    f=Path(p)/'package.json'
    check(f.resolve()==f.absolute() and f.is_file(),'Нужна папка пакета с package.json')
    d=json.loads(f.read_text('utf-8-sig'))
    check(re.fullmatch(r'[a-zA-Z0-9][\w.-]+',d['name']) and d.get('version'),'Нет имени или версии')
    return dict(path=p,name=d['name'],version=d['version'],hash=t.digest(f))
def run(root,req):
    op=req['op']
    if op=='templates':return dict(list=templates(),categories=sorted(p.name for p in LIB.iterdir() if p.is_dir() and not p.name.startswith('.') and not (p/'ProjectSettings').exists()))
    if op=='create':return create(req,root)
    if op=='pick':return pick()
    if op=='register':
        p=Path(req['path'])
        check(p.is_absolute() and p.resolve()==p and t.digest(p/'package.json')==req['hash'],'Папка пакета изменилась')
        proc=subprocess.run([str(Path(__file__).resolve().parent.parent/'outputs/vrc-get.exe'),'user-package','add',str(p)],capture_output=True,creationflags=0x08000000 if os.name=="nt" else 0)
        check(not proc.returncode,'Не удалось подключить папку. Проверь, добавлена ли она уже в VCC.')
        return True
    check(root and (root/'ProjectSettings/ProjectVersion.txt').is_file(),'Нет проекта')
    if op=='files':return files(root)
    if op=='duplicates':return duplicates(root)
    if op=='other_refs':return other_refs(root,req['targets'])
    if op=='links':return links(root,req['name'])
    if op=='folder':
        folder=t.local(root,req['name'])
        check(folder.is_dir() and folder!=root/'Assets' and not (root/'Temp/UnityLockfile').exists(),'Выбери папку внутри Assets и закрой проект перед удалением')
        return t.folder_plan(root,folder,req.get('token',''))
    if op=='single':return single(root,req['name'],req.get('token',''))
    if op=='show':
        n=req['name'];f=root/n
        check(f.is_file() and f.resolve()==f.absolute() and f.resolve().is_relative_to(root) and not Path(n).is_absolute() and '..' not in Path(n).parts,'Проверь путь')
        subprocess.Popen(['explorer.exe','/select,',str(f)] if os.name=='nt' else ['xdg-open',str(f.parent)])
        return True
    raise ValueError('Неизвестный запрос')
if __name__=='__main__':
    try:print(json.dumps(run(Path(sys.argv[1]) if sys.argv[1] else None,json.load(sys.stdin)),ensure_ascii=False))
    except Exception as e:print(json.dumps(dict(error=str(e)[:320])))
