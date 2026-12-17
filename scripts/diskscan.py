"""One-time discovery. Never register an entire volume as a live source."""
import os
import zipfile
from pathlib import Path

SKIP = set("windows programdata appdata node_modules site-packages __pycache__ $recycle.bin temp trash proc sys dev run lost+found".split())
SKIP.update(("program files","program files (x86)","system volume information","vrcshelf-backups","google drive","onedrive","windows.old"))


def scan(top, excluded, progress=lambda *_: True, emit=lambda item: None):
    top = Path(top)
    paths, errors = [], []
    def error(exc):
        errors.append(exc.filename)
    if top.resolve()!=top or any((p/"ProjectSettings/ProjectVersion.txt").exists() for p in top.parents):
        raise ValueError("Выбери диск или папку вне проекта и без ссылок.")
    if any((p/".library").is_file() for p in (top,*top.parents)):
        raise ValueError("Эта папка уже организована VRC Shelf.")
    stack=[top]
    while stack:
        p=stack.pop()
        if not progress(p,len(paths)):
            return None
        if any(p.is_relative_to(r) for r in excluded):continue
        dirs=[]
        files=[]
        try:
            with os.scandir(p) as entries:
                for e in entries:
                    n=e.name
                    if n==".library":
                        dirs.clear()
                        files.clear()
                        break
                    if n.startswith("."):continue
                    try:
                        if e.is_dir(follow_symlinks=False):
                            if n.casefold() in SKIP or e.is_symlink():continue
                            if os.name=="nt":
                                if e.is_junction():continue
                            elif os.path.ismount(e.path):continue
                            dirs.append(n)
                        elif n.endswith(".meta") or n.lower().endswith((".zip",".unitypackage","package.json")):
                            files.append(n)
                    except OSError as exc:error(exc)
        except OSError as exc:
            error(exc)
            continue
        if any(n.lower()=="projectsettings" for n in dirs) and (p/"ProjectSettings/ProjectVersion.txt").is_file():
            if (p/"Assets").is_dir() and p.parent!=p and not any(r.is_relative_to(p) for r in excluded):
                paths.append(p)
                emit(p)
            dirs.clear()
            continue
        if "package.json" in files and "Packages" in p.parts:
            dirs.clear()
            continue
        stack.extend(p/n for n in reversed(dirs))
        files=set(files)
        for n in files:
            if n.lower().endswith((".unitypackage",".zip")) and n+".meta" not in files:
                f=p/n
                if f.is_file() and not f.is_symlink() and not Path(str(f)+".meta").exists() and f not in excluded:
                    if f.suffix.lower()==".zip" and not package_archive(f):continue
                    paths.append(f)
                    emit(f)
    return paths,len(errors)



def package_archive(path):
    # Bound central directory allocation before opening arbitrary archives.
    try:
        with path.open("rb") as stream:
            stream.seek(max(0,path.stat().st_size-65557))
            tail=stream.read()
            offset=tail.rfind(b"PK\x05\x06")
            if offset<0 or int.from_bytes(tail[offset+12:offset+16],"little")>8*1024**2:
                return False
            if b"PK\x06\x07" in tail:return False
            with zipfile.ZipFile(stream) as archive:
                return any(n.lower().endswith(".unitypackage") for n in archive.namelist())
    except (OSError,ValueError,zipfile.BadZipFile,RuntimeError,NotImplementedError):
        return False


def volumes():
    if os.name=="nt":
        import ctypes
        return [Path(p) for p in os.listdrives() if ctypes.windll.kernel32.GetDriveTypeW(p) in (2,3)]
    result=[Path("/")]
    for parent in (Path("/mnt"),Path("/media"),Path("/run/media")):
        try:
            for p in parent.iterdir():
                if p.is_mount():result.append(p)
                elif p.is_dir() and not p.is_symlink():
                    result.extend(child for child in p.iterdir() if child.is_mount())
        except OSError:pass
    return list(dict.fromkeys(result))


def choose(app,excluded):
    from welcome import wizard
    return wizard(app,excluded)
