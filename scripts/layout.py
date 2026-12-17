"""Preview physical organization; folder shortcuts never alter Unity project paths."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from media import ROOT, HOME, load, save
from library import BASES, sha

MANAGED = ROOT / "VRC Shelf"


def safe_name(name):
    name = re.sub(r'[\\/:*?"<>|\x00-\x1f]', "_", name).strip(" .")
    return name if name and not getattr(os.path,"isreserved",lambda s:False)(name) else "Common"


def movable_project(p, recorded):
    if recorded.get("open") or any(d.name.casefold() in ("packages","assets","library") for d in p.relative_to(ROOT).parents) or not (p/"Assets").is_dir():
        return False
    if any((p/name).exists() for name in ("Temp/UnityLockfile",".git",".svn",".hg")):
        return False
    if any((parent/".git").exists() for parent in p.parents if parent.is_relative_to(ROOT)):
        return False
    if any(f.name.casefold().startswith(p.name.casefold()+"-") for f in Path(os.environ.get("SHELF_BACKUPS",MANAGED/"Backups")).iterdir()):
        return False
    version = p/"ProjectSettings/ProjectVersion.txt"
    if not version.is_file() or version.resolve()!=version:
        return False
    return "project:"+sha(version)


def plan(external_only=False):
    from sources import active
    from sources import found
    exact=set(found())
    extra=active()
    def include(p):
        return p in exact or (not external_only and p.is_relative_to(ROOT)) or any(p.is_relative_to(d) for d in extra)

    with (HOME / "index.json").open("rb") as stream:
        info = json.loads(stream.readline().split(b',"items":[', 1)[0] + b'}')["info"]
    rows = []
    for project in info["projects"]:
        p = Path(project["path"])
        if not include(p) or p.is_relative_to(MANAGED) or p.resolve()!=p:
            continue
        if not (p / "ProjectSettings/ProjectVersion.txt").is_file():
            continue
        hints = str(p.name) + " " + str(project.get("dragon","")) + " " + str(project.get("baseDirs",""))
        bases = [b for b, pattern in BASES.items() if re.search(pattern,hints.lower())]
        model = bases[0] if len(bases)==1 else "Без категории"
        group = Path("Projects") / ("02 - Миры" if project.get("world") else "01 - Аватары")
        if not project.get("world"):
            group /= safe_name(model)
        rows.append((p, group, (movable_project(p, project) or None) if p.is_relative_to(ROOT) else None))
    for name, row in load(HOME / "catalog.json").items():
        p = Path(name)
        if p.suffix.lower() not in (".unitypackage",".zip",".rar",".7z"):
            continue
        if not include(p) or p.is_relative_to(MANAGED) or not p.is_file() or p.resolve()!=p:
            continue
        if any((d / "ProjectSettings/ProjectVersion.txt").exists() for d in p.parents):
            continue
        bases = row.get("bases",[])
        model = bases[0] if len(bases)==1 else "Multi-base" if bases else "Common"
        group = Path("Assets") / safe_name(model) / safe_name(row["category"])
        # Never split kits, archives, project files or subfolders.
        movable = p.is_relative_to(ROOT) and p.suffix.lower()==".unitypackage" and not row.get("broken") and not row.get("bundle") and (p.parent==ROOT or all(x.suffix.lower() in (".unitypackage",".ini",".lnk") and x.is_file() for x in p.parent.iterdir())) and not Path(name+".meta").exists()
        rows.append((p,group,row["sha"] if movable else None))
    # Standalone source files and prefabs are represented by shortcuts only.
    indexed={p for p,_,_ in rows}
    with (HOME/"index.json").open("rb") as stream:
        import itertools
        for line in itertools.islice(stream,1,None):
            if not line.startswith(b"["):
                continue
            item=json.loads(line.rstrip(b",\r\n"))
            p=Path(item[0])
            if item[3] is not None or p in indexed or not include(p) or p.is_relative_to(MANAGED):
                continue
            if p.suffix.lower() not in (".fbx",".blend",".spp",".psd",".vrm",".prefab") or not p.is_file() or p.resolve()!=p:
                continue
            rows.append((p,Path("Assets")/"Sources"/p.suffix[1:].upper(),None))
    seen=set()
    result=[]
    for p,group,digest in sorted(rows,key=lambda x:str(x[0]).casefold()):
        dest=MANAGED/group/p.name
        if dest.exists() or dest in seen or dest.resolve()!=dest:
            digest=None
        seen.add(dest)
        result.append((p,group,digest))
    return result


def links(pairs):
    if not pairs:
        return
    if os.name=="posix":
        for source,name in pairs:
            Path(name).symlink_to(source)
        return
    # Paths are always data, never interpolated into the command.
    command = """
$ErrorActionPreference='Stop'
$ws=New-Object -ComObject WScript.Shell
foreach($pair in (Get-Content -LiteralPath $env:SHELF_LINKS -Raw -Encoding UTF8 | ConvertFrom-Json).links){
 if(Test-Path -LiteralPath $pair[1]){continue}
 $shortcut=$ws.CreateShortcut($pair[1])
 $shortcut.TargetPath=$pair[0]
 $shortcut.Save()
}
"""
    with tempfile.TemporaryDirectory(dir=HOME) as tmp:
        path = Path(tmp) / "links.json"
        path.write_text(json.dumps({"links":pairs}),encoding="utf8")
        subprocess.run([str(Path(os.environ["SystemRoot"])/"System32/WindowsPowerShell/v1.0/powershell.exe"),
                        "-NoProfile","-NonInteractive","-Command",command],
                       env=dict(os.environ,SHELF_LINKS=str(path)),check=True,creationflags=0x08000000 if os.name=="nt" else 0)


def run(mode):
    if mode=="external":
        from sources import active
        from sources import discoveries
        if not active() and not discoveries():return dict(moved=0,links=0)
    if mode=="location":
        os.startfile(MANAGED) if os.name=="nt" else subprocess.Popen(["xdg-open",str(MANAGED)])
        return True
    rows = plan(mode=="external")
    signature = hashlib.sha256(repr(rows).encode()).hexdigest()
    if mode=="layout":
        save(HOME/"preview.json",signature)
        return dict(projects=sum(group.parts[0]=="Projects" for _,group,_ in rows),
                    count=len(rows), moves=[[str(p.relative_to(ROOT)),str(group)] for p,group,h in rows if h])
    if mode!="external" and (mode not in ("links","relocate") or load(HOME/"preview.json")!=signature):
        raise ValueError("Список изменился. Открой предварительный просмотр ещё раз.")
    pairs = []
    owned = load(HOME/"shortcuts.json")
    moved = 0
    redirects = load(HOME/"redirects.json")
    for p,group,digest in rows:
        folder = MANAGED/group
        if folder.resolve()!=folder or any((d/"ProjectSettings/ProjectVersion.txt").exists() for d in (folder,*folder.parents)):
            raise ValueError("Проверь служебные папки библиотеки.")
        dest = folder/p.name
        is_project=group.parts[0]=="Projects"
        if mode=="relocate" and os.name=="nt" and p.is_relative_to(ROOT) and digest and not dest.exists() and dest.resolve()==dest:
            if p.resolve()!=p or (movable_project(p,{}) if is_project else sha(p))!=digest:
                raise ValueError("Исходник изменился. Обнови список.")
            folder.mkdir(parents=True,exist_ok=True)
            with (HOME/"moves.jsonl").open("a",encoding="utf8") as journal:
                print(json.dumps([str(p),str(dest),digest]),file=journal,flush=True)
                os.fsync(journal.fileno())
            p.rename(dest)
            redirects[str(p)]=str(dest)
            save(HOME/"redirects.json",redirects)
            previous=owned.pop(str(p),None)
            if previous:
                link=Path(previous[0])
                if link.is_relative_to(MANAGED) and link.suffix==".lnk" and link.resolve()==link and link.is_file() and sha(link)==previous[1]:
                    link.unlink()
            moved+=1
            continue
        linkdir = MANAGED/group
        if linkdir.resolve()!=linkdir:
            raise ValueError("Проверь папку ярлыков.")
        linkdir.mkdir(parents=True,exist_ok=True)
        suffix = hashlib.sha256(str(p).encode()).hexdigest()[:8]
        link = linkdir / (p.name[:100]+" · "+suffix+(".lnk" if os.name=="nt" else ""))
        if not link.exists() and not link.is_symlink():
            pairs.append([str(p),str(link)])
    links(pairs)
    for original,target in pairs:
        if os.name=="posix" and Path(target).is_symlink():
            owned[original]=[target,"link"]
        elif Path(target).is_file():
            owned[original]=[target,sha(Path(target))]
    save(HOME/"shortcuts.json",owned)
    return dict(moved=moved,links=sum(Path(b).exists() for a,b in pairs))
