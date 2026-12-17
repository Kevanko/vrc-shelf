"""Per-library additional roots. Selection never imports or moves data."""
import os
from pathlib import Path
import hashlib
from media import ROOT, HOME, load, save

PATH = HOME / "sources.json"


def roots():
    data = load(PATH)
    return [Path(p) for p in data if isinstance(p,str)] if isinstance(data,list) else []


def supports(path):
    return path.parent != path and path.is_dir() and path.resolve()==path and not path.is_symlink() and not getattr(path,"is_junction",lambda: False)()


def active():
    result=[]
    for p in roots():
        try:
            if supports(p) and not any(p.is_relative_to(r) or r.is_relative_to(p) for r in [ROOT,*result]):
                result.append(p)
        except OSError:
            pass
    return result


def discoveries():
    data=load(HOME/"discovery.json")
    return [Path(p) for p in data if isinstance(p,str)] if isinstance(data,list) else []


def found():
    bases=[ROOT,*active()]
    for p in discoveries():
        if not p.is_absolute() or p.parent==p or ".." in p.parts or any(p.is_relative_to(b) or b.is_relative_to(p) for b in bases):continue
        try:
            if p.resolve()!=p or any((d/"ProjectSettings/ProjectVersion.txt").exists() for d in p.parents):continue
            if (p.suffix.lower() in (".unitypackage",".zip") and p.is_file() and not Path(str(p)+".meta").exists()) or ((p/"Assets").is_dir() and (p/"ProjectSettings/ProjectVersion.txt").is_file()):
                yield p
        except OSError:continue


def add(p):
    p=Path(p).absolute()
    if not supports(p):
        raise ValueError("Выбери обычную папку, а не корень диска или ссылку.")
    if any(p.is_relative_to(r) or r.is_relative_to(p) for r in [ROOT,*roots()]):
        raise ValueError("Эта папка уже подключена или пересекается с библиотекой.")
    if any((d/"ProjectSettings/ProjectVersion.txt").exists() for d in p.parents):
        raise ValueError("Выбери весь проект, а не его внутреннюю папку.")
    save(PATH,[str(r) for r in roots()+[p]])


def detach(key):
    current=roots()
    removed=next((p for p in current if identifier(p)==key),None)
    batch=set(discoveries()) if key=="discovery" else set()
    if not removed and not batch:
        raise ValueError("Обнови список папок.")
    owned=load(HOME/"shortcuts.json")
    for src,(name,digest) in list(owned.items()):
        if not (Path(src).is_relative_to(removed) if removed else Path(src) in batch and not any(Path(src).is_relative_to(r) for r in current)):
            continue
        link=Path(name)
        if link.is_relative_to(ROOT/"VRC Shelf") and ".." not in link.parts and link.parent.resolve()==link.parent:
            if os.name=="nt" and link.suffix==".lnk" and link.is_file() and link.resolve()==link:
                with link.open("rb") as f:
                    unchanged=hashlib.file_digest(f,"sha256").hexdigest()==digest
                if unchanged:
                    link.unlink()
            elif os.name=="posix" and link.is_symlink() and str(link.readlink())==src:
                link.unlink()
        del owned[src]
    save(HOME/"shortcuts.json",owned)
    if batch:save(HOME/"discovery.json",[])
    else:save(PATH,[str(p) for p in current if p!=removed])


def identifier(p):
    return hashlib.sha256(str(p).encode()).hexdigest()[:20]


def manage(mode):
    if mode.startswith("detach-"):
        detach(mode[7:])
    elif mode=="discover":
        import tkinter,diskscan
        app=tkinter.Tk()
        app.withdraw()
        cloud=load(HOME/"mounted.json").get("root")
        prev=discoveries()
        try:items=diskscan.choose(app,[ROOT,*roots(),*([Path(cloud)] if cloud else [])])
        finally:app.destroy()
        if not items:return False
        save(HOME/"discovery.json",list(map(str,dict.fromkeys(prev+items))))
    elif mode in ("attach","choose"):
        from tkinter import Tk,filedialog
        app=Tk()
        app.withdraw()
        app.attributes("-topmost", True)
        choice=filedialog.askdirectory(parent=app,mustexist=True,title="Дополнительная папка" if mode=="attach" else "Основная папка библиотеки")
        app.destroy()
        if not choice:return False
        if mode=="attach":
            add(choice)
        else:
            from setup_library import CONFIG,prepare
            p=Path(choice)
            if p==ROOT:return False
            if any(p.is_relative_to(d) or d.is_relative_to(p) for d in [ROOT,*roots()]):
                raise ValueError("Выбери отдельную папку. Для перехода на подключённую папку сначала отключи её.")
            root,_=prepare(p)
            tmp=CONFIG/"root.next"
            tmp.write_text(str(root),encoding="utf8")
            tmp.replace(CONFIG/"root.txt")
            return str(root)
    available=active()
    rows=[dict(path=str(p),key=identifier(p),available=p in available) for p in roots()]
    if discoveries():
        rows.append(dict(path=f"Поиск на диске · доступно {sum(1 for _ in found())} из {len(discoveries())}",key="discovery",available=True))
    return rows
