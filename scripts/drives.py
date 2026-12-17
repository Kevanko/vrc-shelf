"""Storage accounting and explicit consolidation with same-volume atomic publication."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import tempfile
import time
from media import ROOT,HOME,load,save
from library import sha
import sources

MANAGED=ROOT/"VRC Shelf"


def drive(p):
    if p.drive:
        return p.drive.upper()
    while p.parent!=p and not os.path.ismount(p):
        p=p.parent
    return str(p)


def stats():
    records={}
    def bucket(p):
        key=drive(p)
        if key not in records:
            try:usage=shutil.disk_usage(p.anchor if p.drive else key)
            except OSError:return None
            records[key]=dict(name=key,total=usage.total,free=usage.free,projects=0,assets=0,backups=0,count=0)
        return records[key]
    bucket(ROOT)
    for path in sources.active():bucket(path)
    with (HOME/"index.json").open("rb") as f:
        info=json.loads(f.readline().split(b',"items":[',1)[0]+b'}')["info"]
        for item in info["projects"]:
            r=bucket(Path(item["path"]))
            if r:
                r["projects"]+=item.get("bytes",0)
                r["count"]+=1
        for line in f:
            if not line.startswith(b"["):continue
            path,kind,size,project,*_=json.loads(line.rstrip(b",\r\n"))
            if project is None:
                r=bucket(Path(path))
                if r:r["assets"]+=size
    backup=Path(os.environ.get("SHELF_BACKUPS",MANAGED/"Backups"))
    if backup.is_dir():
        r=bucket(backup)
        if r:r["backups"]=sum(x.stat().st_size for x in backup.iterdir() if x.is_file() and not x.is_symlink() and x.name.lower()!="desktop.ini")
    return list(records.values())


def inventory(p,ignored=None):
    result={}
    if p.is_symlink() or p.resolve()!=p or ".." in p.parts:
        raise ValueError("Недопустимый путь")
    def add(f):
        s=f.lstat()
        if stat.S_ISLNK(s.st_mode) or getattr(s,"st_file_attributes",0)&1024 or not (stat.S_ISDIR(s.st_mode) or stat.S_ISREG(s.st_mode)):
            raise ValueError("Обнаружена ссылка или специальный файл")
        result[str(f.relative_to(p))]=[s.st_size if f.is_file() else -1,s.st_mtime_ns]
    add(p)
    if p.is_dir():
        def fail(e):raise e
        for base,dirs,files in os.walk(p,onerror=fail):
            for name in dirs+files:
                file=Path(base)/name
                if ignored and file in ignored and file.is_symlink() and file.readlink()==ignored[file]:continue
                add(file)
    return result


def stamp(items):
    return hashlib.sha256(json.dumps(items,sort_keys=True).encode()).hexdigest()


def allowed(project,base):
    if project==base or (project/"Temp/UnityLockfile").exists():return False
    if not (project/"Assets").is_dir() or not (project/"ProjectSettings/ProjectVersion.txt").is_file():return False
    if any((d/".git").exists() for d in (project,*project.parents)):return False
    backups=Path(os.environ.get("SHELF_BACKUPS",MANAGED/"Backups"))
    return not any(p.name.casefold().startswith(project.name.casefold()+"-") for p in backups.iterdir())


def preview(root):
    import layout
    root=Path(root)
    exact=set(sources.found())
    bases=[ROOT,*sources.active()]
    if root not in bases and any(root.is_relative_to(b) or b.is_relative_to(root) for b in bases):
        raise ValueError("Выбери другую папку вне уже подключённых каталогов.")
    if not sources.supports(root) or any((p/"ProjectSettings/ProjectVersion.txt").exists() for p in (root,*root.parents)):
        raise ValueError("Выбери отдельную папку библиотеки.")
    dest=root/"VRC Shelf"
    if dest.exists() and not (dest/".library").is_file() and any(dest.iterdir()):
        raise ValueError("Папка VRC Shelf уже занята")
    with (HOME/"index.json").open("rb") as f:
        info=json.loads(f.readline().split(b',"items":[',1)[0]+b'}')["info"]
    if info.get("incomplete"):raise ValueError("Доступны не все файлы. Обнови индекс.")
    catalog=load(HOME/"catalog.json")
    groups={p:g for p,g,_ in layout.plan()}
    candidates=[]
    skipped=[]
    for row in info["projects"]:
        p=Path(row["path"])
        group=groups.get(p,Path("Projects")/"Без категории")
        if p.is_relative_to(MANAGED/"Projects"):group=p.parent.relative_to(MANAGED)
        candidates.append((p,group,"project",row.get("open")))
    for name,row in catalog.items():
        p=Path(name)
        group=groups.get(p,Path("Assets")/"Common"/"11 - Other")
        if p.is_relative_to(MANAGED/"Assets"):group=p.parent.relative_to(MANAGED)
        candidates.append((p,group,"package",row.get("broken") or row.get("bundle")))
    planned=[]
    occupied=set()
    needed=0
    for p,group,kind,blocked in candidates:
        if p.is_relative_to(dest):continue
        parent=p.parent if p in exact else next((base for base in bases if p.is_relative_to(base)),None)
        target=dest/group/p.name
        try:
            if not parent or p==parent or not p.exists() or p.resolve()!=p or blocked:
                raise ValueError("Защищён или недоступен")
            if target in occupied or target.exists() or target.resolve()!=target or not target.is_relative_to(dest) or ".." in target.parts:
                raise ValueError("Имя занято или есть ссылка")
            if kind=="project":
                if not allowed(p,parent):raise ValueError("Открыт, под Git или есть версии Shelf")
            else:
                if Path(str(p)+".meta").exists() or any((d/"ProjectSettings/ProjectVersion.txt").exists() for d in p.parents):
                    raise ValueError("Часть проекта")
                if (p.parent!=parent or p in exact) and not p.is_relative_to(MANAGED/"Assets") and any(x.suffix.lower() not in (".unitypackage",".zip",".rar",".7z",".lnk",".ini") for x in p.parent.iterdir()):
                    raise ValueError("Возможный комплект с исходниками")
                if p.is_relative_to(MANAGED/"Assets") and len(p.relative_to(MANAGED).parts)>4:
                    raise ValueError("Комплект с исходниками")
            data=inventory(p)
            size=sum(max(0,n) for n,_ in data.values())
            if drive(p)!=drive(root):needed+=size
            planned.append(dict(src=str(p),dst=str(target),size=size,kind=kind,stamp=stamp(data)))
            occupied.add(target)
        except (ValueError,OSError) as exc:skipped.append([str(p),str(exc)])
    result=dict(root=str(root),items=planned,skipped=skipped,free=shutil.disk_usage(root).free,needed=needed)
    save(HOME/"migration.json",result)
    return result


def transfer(src,dst,data,cross):
    if dst.exists() or dst.resolve()!=dst or src.resolve()!=src or inventory(src)!=data:
        raise ValueError("Изменился исходник или назначение")
    dst.parent.mkdir(parents=True,exist_ok=True)
    if not cross:
        src.rename(dst)
        return
    with tempfile.TemporaryDirectory(prefix=".shelf-stage-",dir=dst.parent) as tmp:
        stage=Path(tmp)/src.name
        if src.is_dir():shutil.copytree(src,stage,symlinks=True)
        else:shutil.copy2(src,stage)
        copied=inventory(stage)
        if {k:v[0] for k,v in copied.items()}!={k:v[0] for k,v in data.items()}:
            raise ValueError("Состав копии изменился")
        for key,(n,_) in data.items():
            if n>=0 and sha(src/key)!=sha(stage/key):
                raise ValueError("Ошибка проверки копии")
        if inventory(src)!=data or dst.exists() or dst.resolve()!=dst:
            raise ValueError("Файлы изменились во время копирования")
        stage.rename(dst)
    # Retire only the exact, verified files. Never recursively delete an unknown tree.
    if inventory(src)!=data:raise ValueError("Оригинал изменился, обе версии сохранены")
    if src.is_file():
        if sha(src)!=sha(dst):raise ValueError("Сохранены обе копии")
        src.unlink()
        return
    if (src/"Temp/UnityLockfile").exists():raise ValueError("Проект открыт, сохранены обе копии")
    retired=src.with_name(".shelf-stage-"+str(time.time_ns()))
    src.rename(retired)
    src=retired
    for key in sorted(data,key=lambda x:len(Path(x).parts),reverse=True):
        f=src/key
        n,t=data[key]
        if f.resolve()!=f:raise ValueError("Путь изменился")
        if n<0:
            f.rmdir()
        else:
            s=f.stat()
            if (s.st_size,s.st_mtime_ns)!=(n,t) or sha(f)!=sha(dst/key):
                raise ValueError("Изменённый файл сохранён")
            f.unlink()


def apply():
    from setup_library import prepare
    plan=load(HOME/"migration.json")
    root=Path(plan["root"])
    if not sources.supports(root):raise ValueError("Диск недоступен")
    if plan["needed"]+64*1024**2>shutil.disk_usage(root).free:raise ValueError("Недостаточно места")
    exact=set(sources.found())
    bases=[ROOT,*sources.active()]
    if root not in bases and any(root.is_relative_to(b) or b.is_relative_to(root) for b in bases):raise ValueError("Список папок изменился")
    if any((p/"ProjectSettings/ProjectVersion.txt").exists() for p in (root,*root.parents)):
        raise ValueError("Нельзя переносить внутрь проекта")
    if root!=ROOT:prepare(root)
    if root not in bases:sources.add(root)
    redirects=load(HOME/"redirects.json")
    moved=0
    if not plan.get("items"):return 0
    for item in plan["items"]:
        src,dst=Path(item["src"]),Path(item["dst"])
        base=src.parent if src in exact else next((b for b in bases if src.is_relative_to(b) and src!=b),None)
        if not base or src.resolve()!=src or dst.resolve()!=dst or any((d/"ProjectSettings/ProjectVersion.txt").exists() for d in (*src.parents,*dst.parents)) or ".." in src.parts+dst.parts or not dst.is_relative_to(root/"VRC Shelf") or dst.name!=src.name or src.is_relative_to(root/"VRC Shelf"):
            raise ValueError("Недопустимый путь")
        if item["kind"] not in ("package","project"):raise ValueError("Неверный тип файла")
        if item["kind"]=="project" and not allowed(src,base):raise ValueError("Проект занят")
        if item["kind"]=="package" and (src.is_dir() or src.suffix.lower() not in (".unitypackage",".zip",".rar",".7z")):raise ValueError("Проверь пакет")
        data=inventory(src)
        if stamp(data)!=item["stamp"]:raise ValueError("Обнови список, состав изменился")
        with (HOME/"moves.jsonl").open("a",encoding="utf8") as journal:
            print(json.dumps(item),file=journal,flush=True)
            os.fsync(journal.fileno())
        transfer(src,dst,data,drive(src)!=drive(dst))
        owned=load(HOME/"shortcuts.json")
        prev=owned.pop(str(src),None)
        if prev:
            link=Path(prev[0])
            if link.suffix==".lnk" and link.is_relative_to(MANAGED) and link.resolve()==link and link.is_file() and sha(link)==prev[1]:
                link.unlink()
            elif os.name=="posix" and link.is_relative_to(MANAGED) and ".." not in link.parts and link.parent.resolve()==link.parent and link.is_symlink() and link.readlink()==src:
                link.unlink()
            save(HOME/"shortcuts.json",owned)
        redirects[str(src)]=str(dst)
        save(HOME/"redirects.json",redirects)
        if src in exact:
            save(HOME/"discovery.json",[str(p) for p in sources.discoveries() if p!=src])
        moved+=1
    return moved


def run(mode):
    if mode=="disks":return stats()
    if mode=="consolidate":return apply()
    if mode=="destination":
        from tkinter import Tk,filedialog
        app=Tk()
        app.withdraw()
        selected=filedialog.askdirectory(parent=app,title="Выбери папку на нужном диске",mustexist=True)
        app.destroy()
        if not selected:return None
        return preview(selected)
    return preview(ROOT)
