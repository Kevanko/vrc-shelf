"""Stage the installed CPython distribution, app and verified dependencies for NSIS."""
import hashlib
import os
from pathlib import Path
import shutil
import sys
import subprocess

ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/"outputs"
STAGE=ROOT/".scratch"/"win-package"
PY=Path(sys.base_prefix)
files={}


def add(src,dest):
    if not src.is_file() or src.is_symlink():
        raise ValueError(src)
    files[Path(dest)]=src


def tree(src,dest,skip=()):
    for p in src.rglob("*"):
        rel=p.relative_to(src)
        if p.is_file() and not any(part in skip for part in rel.parts) and p.suffix.lower() not in (".pyc",".pdb",".log"):
            add(p,Path(dest)/rel)


def main():
    if sys.version_info[:2]!=(3,14):
        raise SystemExit("Use .venv/Scripts/python.exe (Python 3.14)")
    add(ROOT/"target/release/vrc-shelf.exe","outputs/VRC Shelf.exe")
    for p in (ROOT/"scripts").iterdir():
        if p.suffix in (".py",".txt") and not p.name.startswith("test_") and p.name!="install.py":
            add(p,Path("scripts")/p.name)
    for f in ["python.exe","python3.dll","python314.dll","LICENSE.txt","vcruntime140.dll","vcruntime140_1.dll"]:
        add(PY/f,Path("runtime")/f)
    for sub in ("DLLs","tcl","Lib"):
        tree(PY/sub,Path("runtime")/sub,{"__pycache__","site-packages","test","tests","idlelib","ensurepip","turtledemo"})
    site=Path(sys.prefix)/"Lib/site-packages"
    for p in site.iterdir():
        if p.name.split("-")[0].lower() in {"numpy","numpy.libs","pil","pillow","assimp_py","glcontext","moderngl","_moderngl.py"}:
            dest=Path("runtime/Lib/site-packages")/p.name
            if p.is_file():add(p,dest)
            else:tree(p,dest,{"__pycache__","tests","test","RECORD","INSTALLER","REQUESTED","direct_url.json"})
    vpm=OUT/"vrc-get.exe"
    if hashlib.file_digest(vpm.open("rb"),"sha256").hexdigest()!="99cb2e23ab9903ca0d31f9bb6951b50fa855555f33d80679c5a656d6b52ec7ee":
        raise ValueError("Check vrc-get")
    add(ROOT/"src/logo.png","scripts/logo.png")
    add(vpm,"outputs/vrc-get.exe")
    add(ROOT/"packaging/vrc-get-LICENSE.txt","outputs/vrc-get-LICENSE.txt")
    for f in ("7z.exe","7z.dll","License.txt"):
        add(Path(os.environ["ProgramFiles"])/"7-Zip"/f,"outputs/"+f)
    add(ROOT/"packaging/NOTICE.md","NOTICE.md")
    if STAGE.is_symlink() or STAGE.resolve()!=STAGE:
        raise ValueError(STAGE)
    STAGE.mkdir(parents=True,exist_ok=True)
    for rel,src in files.items():
        dest=STAGE/rel
        dest.parent.mkdir(parents=True,exist_ok=True)
        if dest.resolve()!=dest:raise ValueError(dest)
        if dest.exists() and dest.stat().st_mtime_ns==src.stat().st_mtime_ns and dest.stat().st_size==src.stat().st_size:continue
        shutil.copy2(src,dest)
    paths={p.relative_to(STAGE) for p in STAGE.rglob("*") if p.is_file()}
    if paths!=set(files):
        raise ValueError("Unexpected content in staging folder")
    for rel in paths:
        data=(STAGE/rel).read_bytes().lower()
        if any(str(path).lower().encode(enc) in data for enc in ["utf-8","utf-16le"] for path in (Path.home(),ROOT)):
            raise ValueError(f"Local path in {rel}")
    dirs={p for f in files for p in f.parents if p!=Path(".")}
    lines=['Delete "$INSTDIR\\'+str(p)+'"' for p in sorted(files)]
    lines+=['RMDir "$INSTDIR\\'+str(p)+'"' for p in sorted(dirs,reverse=True)]
    (STAGE.parent/"uninstall.nsh").write_text("\n".join(lines)+"\n","utf-8-sig")
    subprocess.run([STAGE/"runtime/python.exe","-I","-B","-c","import tkinter, PIL.Image, numpy, moderngl, assimp_py; tkinter.Tcl()"],check=True)
    print(len(paths),sum(p.stat().st_size for p in files.values()))
    subprocess.run([os.environ.get("MAKENSIS","makensis.exe"),"/V2","/INPUTCHARSET","UTF8",str(ROOT/"packaging/windows.nsi")],check=True)


if __name__=="__main__":
    main()
