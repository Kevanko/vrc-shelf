"""Opt-in mounted storage. Verify new copies before publishing, never overwrite a conflict."""
import os,shutil,time,tempfile,hashlib,json
from pathlib import Path
from media import ROOT,HOME,load,save
from library import sha
import drives,sources,setup_library
BACK=Path(os.environ.get("SHELF_BACKUPS",ROOT/"VRC Shelf/Backups"))
CFG=HOME/"mounted.json"
PLAN=HOME/"switch-plan.json"

def pick(folder=True):
    from tkinter import Tk,filedialog
    app=Tk()
    app.withdraw()
    try:
        app.attributes("-topmost", True)
        name=(filedialog.askdirectory if folder else filedialog.askopenfilename)(parent=app)
        return Path(name) if name else None
    finally:app.destroy()

def separate(p):
    if not sources.supports(p) or any(p.is_relative_to(b) or b.is_relative_to(p) for b in (ROOT,BACK,HOME,*sources.roots())):
        raise ValueError("Выбери отдельную папку вне библиотеки.")
    if any((d/"ProjectSettings/ProjectVersion.txt").exists() for d in (p,*p.parents)):
        raise ValueError("Папка находится внутри проекта.")

def copy_file(p,dest):
    if not p.is_file() or p.resolve()!=p or dest.resolve()!=dest:raise ValueError("Проверь путь или ссылку")
    if dest.exists():
        if dest.is_file() and p.stat().st_size==dest.stat().st_size and sha(dest)==sha(p):return False
        raise ValueError("Файл с таким именем отличается · "+dest.name)
    dest.parent.mkdir(parents=True,exist_ok=True)
    if dest.resolve()!=dest or shutil.disk_usage(dest.parent).free<p.stat().st_size:raise ValueError("Проверь свободное место")
    with tempfile.TemporaryDirectory(dir=dest.parent,prefix=".shelf-stage-") as tmp:
        stage=Path(tmp)/"copy"
        stamp=p.stat()
        shutil.copyfile(p,stage)
        if sha(stage)!=sha(p) or p.stat().st_mtime_ns!=stamp.st_mtime_ns or dest.resolve()!=dest or dest.exists():
            raise ValueError("Файлы изменились во время копирования")
        if os.name=="nt":stage.rename(dest)
        else:
            # FUSE mounts may not implement hard links.
            with dest.open("xb") as f:pass
            stage.replace(dest)
        return True

def mounted():
    config=load(CFG)
    if not config.get('root'):raise ValueError("Подключи облачную папку")
    root=Path(config['root'])
    separate(root)
    return root,config

def sync():
    root,cfg=mounted()
    dest=root/'VRC Shelf/Backups'
    state=load(HOME/'mirror.json')
    count=0
    for p in sorted(BACK.iterdir()):
        if p.suffix not in ('.zip','.delta','.json') or not p.is_file():continue
        target=dest/p.name
        stamp=[p.stat().st_size,p.stat().st_mtime_ns]
        if target.is_file() and state.get(str(target))==stamp+[target.stat().st_mtime_ns] and target.stat().st_size==stamp[0]:continue
        count+=int(copy_file(p,target))
        state[str(target)]=stamp+[target.stat().st_mtime_ns]
        save(HOME/'mirror.json',state)
    cfg.update(last=int(time.time()))
    save(CFG,cfg)
    return count

def key(p):
    return hashlib.sha256(str(p).encode()).hexdigest()[:32]

def browse(op,token):
    root,cfg=mounted()
    directory=Path(cfg.get("directory",str(root)))
    if not directory.is_relative_to(root) or not directory.is_dir() or directory.resolve()!=directory:directory=root
    if op=='up':directory=directory.parent if directory!=root else root
    if op in ('get','enter'):
        p=next((x for x in directory.iterdir() if key(x)==token),None)
        if not p or p.resolve()!=p or p.is_symlink():raise ValueError('Обнови список файлов')
        if op=='enter':
            if not p.is_dir():raise ValueError("Папка недоступна")
            directory=p
        else:
            if p.parent==root/'VRC Shelf/Backups':
                if p.suffix not in ('.json','.zip','.delta'):raise ValueError("Неизвестный формат")
                copy_file(p,BACK/p.name)
                return "Скачано в бекапы · "+p.name
            import inbox
            return inbox.receive(p)
    if op=='send':
        p=pick(False)
        if p:copy_file(p,directory/p.name)
    cfg['directory']=str(directory)
    save(CFG,cfg)
    rows=[]
    for p in directory.iterdir():
        if p.name.startswith('.') or p.is_symlink() or getattr(p,"is_junction",lambda:False)():continue
        folder=p.is_dir()
        rows.append(dict(name=p.name,id=key(p),folder=folder,bytes=0 if folder else p.stat().st_size,
                         allowed=p.suffix.lower() in (('.zip','.delta','.json') if directory==root/'VRC Shelf/Backups' else ('.zip','.rar','.7z','.unitypackage','.fbx','.prefab','.blend','.spp','.psd','.vrm'))))
    return dict(rows=sorted(rows,key=lambda x:(not x['folder'],x['name'].casefold())),path=str(directory),top=directory==root)

def run(mode):
    _,op,*args=mode.split('-')
    if op=='plan':
        target=pick()
        return plan(target) if target else None
    if op=='switch':return switch(args[0])
    if op=='connect':
        root=pick()
        if root:
            separate(root)
            save(CFG,dict(root=str(root),auto=False))
    if op=='disconnect':save(CFG,{})
    cfg=load(CFG)
    if op=='auto':
        mounted()
        cfg['auto']=args[0]=='1'
        save(CFG,cfg)
    if op=='tick' and not cfg.get('auto'):return 0
    if op in ('sync','tick'):return sync()
    if op in ('get','enter','send','up','browse'):return browse(op,args[0] if args else '')
    if cfg.get('root'):
        try:
            root,_=mounted()
            d=shutil.disk_usage(root)
            cfg.update(total=d.total,free=d.free)
        except (OSError,ValueError):cfg.update(offline=True)
    return cfg

def inventory(src):
    ignored={Path(link):Path(key) for key,(link,digest) in load(HOME/"shortcuts.json").items() if digest=="link" and Path(link).is_relative_to(ROOT/"VRC Shelf")}
    return drives.inventory(src,ignored)

def inputs():
    yield ROOT,Path('.')
    if not BACK.is_relative_to(ROOT):yield BACK,Path('VRC Shelf/Backups')

def plan(target):
    separate(target)
    key=hashlib.sha256(str(target).casefold().encode()).hexdigest()[:24]
    if (setup_library.CONFIG/"libraries"/key/"index.json").exists():raise ValueError("Эта папка уже использовалась для библиотеки. Выбери новую.")
    if any(target.iterdir()):raise ValueError("Выбери пустую папку назначения")
    cfg=load(CFG)
    if cfg.get('root'):
        cloud=Path(cfg['root'])
        if target.is_relative_to(cloud) or cloud.is_relative_to(target):raise ValueError("Для библиотеки выбери локальную папку")
    sizes=[]
    signatures=[]
    for src,_ in inputs():
        data=inventory(src)
        if any(Path(k).name.lower()=='unitylockfile' for k in data):raise ValueError("Закрой открытые проекты перед переносом")
        sizes.append(sum(max(0,n) for n,_ in data.values()))
        signatures.append(drives.stamp(data))
    result=dict(target=str(target),source=str(ROOT),bytes=sum(sizes),external=len(sources.roots()),free=shutil.disk_usage(target).free,signatures=signatures,id=os.urandom(16).hex())
    save(PLAN,result)
    return result

def switch(token):
    preview=load(PLAN)
    if preview.get('id')!=token or preview.get('source')!=str(ROOT):raise ValueError("Обнови план")
    target=Path(preview['target'])
    current=plan(target)
    if current['signatures']!=preview['signatures'] or current['free']<current['bytes']+67108864:
        raise ValueError("Проверь изменения и свободное место")
    with tempfile.TemporaryDirectory(dir=target,prefix=".shelf-stage-") as tmp:
        stage=Path(tmp)
        for (src,rel),sig in zip(inputs(),current['signatures']):
            data=inventory(src)
            if drives.stamp(data)!=sig:raise ValueError("Изменения в исходной папке")
            for name,(n,_) in data.items():
                p=src/name
                dest=stage/rel/name
                if n<0:dest.mkdir(parents=True,exist_ok=True)
                else:
                    if dest.exists() or p.resolve()!=p:raise ValueError("Конфликт имён или ссылка · "+name)
                    shutil.copy2(p,dest)
                    if sha(p)!=sha(dest):raise ValueError("Ошибка проверки · "+name)
        if any(drives.stamp(inventory(src))!=sig for (src,_),sig in zip(inputs(),current['signatures'])):
            raise ValueError("Библиотека изменилась во время переноса")
        for p in list(stage.iterdir()):
            dst=target/p.name
            if dst.exists() or dst.resolve()!=dst:raise ValueError("Папка назначения занята")
            p.rename(dst)
    _,newhome=setup_library.prepare(target)
    originals=load(HOME/'origins.json')
    with (HOME/'index.json').open('rb') as f:
        projects=json.loads(f.readline().split(b',"items":[',1)[0]+b'}')['info']['projects']
    redirects={}
    for name in load(HOME/"catalog.json"):
        if Path(name).is_relative_to(ROOT):redirects[name]=str(target/Path(name).relative_to(ROOT))
    for row in projects:
        src=Path(row['path'])
        if src.is_relative_to(ROOT):
            moved=str(target/src.relative_to(ROOT))
            originals[moved]=originals.get(str(src),str(src))
            redirects[str(src)]=moved
    save(newhome/"redirects.json",redirects)
    save(newhome/'origins.json',originals)
    for name in ('sources.json','discovery.json','mounted.json','verified-products.json','public.json'):
        if (HOME/name).is_file():shutil.copyfile(HOME/name,newhome/name)
    owned=load(HOME/'shortcuts.json')
    for link,digest in owned.values():
        link=Path(link)
        if link.is_relative_to(ROOT) and link.suffix=='.lnk':
            copy=target/link.relative_to(ROOT)
            if copy.is_file() and copy.resolve()==copy and sha(copy)==digest:copy.unlink()
    (newhome/'welcome').write_text('links',encoding='ascii')
    tmp=setup_library.CONFIG/'root.next'
    tmp.write_text(str(target),encoding='utf8')
    tmp.replace(setup_library.CONFIG/'root.txt')
    return str(target)
