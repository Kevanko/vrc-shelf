"""First-run selection and private, per-library settings on Windows."""
import ctypes
import hashlib
import json
import os
from pathlib import Path
import sys

CONFIG = Path(os.environ.get("LOCALAPPDATA",Path.home()/".config")) / "VRCShelfPortable"
ICONS = {"Projects": 3, "Assets": 4, "Backups": 46, "Import": 43, "Trash": 31}


def prepare(root):
    root = Path(root).absolute()
    if not root.is_dir() or root.resolve() != root or root.parent == root:
        raise ValueError("Выбери обычную локальную папку библиотеки.")
    if root.is_relative_to(Path(__file__).resolve().parents[1]) and not root.is_relative_to(Path(__file__).resolve().parents[1]/".scratch"):
        raise ValueError("Выбери папку библиотеки вне папки программы.")
    if any((p / "ProjectSettings/ProjectVersion.txt").is_file() for p in (root, *root.parents)):
        raise ValueError("Выбери общую папку над проектами Unity.")
    managed = root / "VRC Shelf"
    marker = managed / ".library"
    if root.name.casefold() == "vrc shelf" and (root / ".library").exists():
        raise ValueError("Выбери родительскую папку библиотеки.")
    if any((p / ".library").exists() and p.name.casefold()=="vrc shelf" for p in root.parents):
        raise ValueError("Выбери папку над VRC Shelf.")
    if managed.exists() and not marker.exists() and any(managed.iterdir()):
        raise ValueError("В этой папке имя VRC Shelf уже занято. Переименуй её или выбери другую.")
    for p in [managed, marker, *(managed / name for name in ICONS)]:
        if p.resolve() != p or p.is_symlink() or getattr(p,"is_junction",lambda: False)() or (p / "ProjectSettings/ProjectVersion.txt").is_file():
            raise ValueError("Проверь ссылки и проекты в служебных папках.")
    managed.mkdir(exist_ok=True)
    if not marker.exists():
        marker.write_text("VRC Shelf 1", encoding="ascii")
    elif marker.read_text(encoding="ascii") != "VRC Shelf 1":
        raise ValueError("Чужая папка VRC Shelf.")
    for name, icon in ICONS.items():
        folder = managed / name
        if folder.exists():
            if not folder.is_dir():
                raise ValueError(str(folder))
            continue
        folder.mkdir()
        if os.name!="nt":continue
        ini = folder / "desktop.ini"
        ini.write_text(f"[.ShellClassInfo]\r\nIconResource=%SystemRoot%\\System32\\shell32.dll,{icon}\r\n", encoding="utf-16",newline="")
        ctypes.windll.kernel32.SetFileAttributesW(str(ini), 6)
        ctypes.windll.kernel32.SetFileAttributesW(str(folder), 1)
    key = hashlib.sha256(str(root).casefold().encode()).hexdigest()[:24]
    cache = CONFIG / "libraries" / key
    cache.mkdir(parents=True, exist_ok=True)
    return root, cache


def main():
    from tkinter import Tk, filedialog, messagebox
    app = Tk()
    app.withdraw()
    app.attributes("-topmost", True)
    config = CONFIG / "root.txt"
    if os.name!="nt" and not config.exists() and (CONFIG/"linux-root.txt").is_file():
        previous=Path((CONFIG/"linux-root.txt").read_text("utf8"))
        if previous.is_dir():config.write_text(str(previous),"utf8")
    path = config.read_text("utf8") if config.is_file() and "--choose" not in sys.argv and not (CONFIG/"choose").exists() else ""
    if not path and not config.exists():
        sys.path.insert(0,str(Path(__file__).resolve().parent))
        from welcome import select
        path=select(app)
        if not path:sys.exit(2)
    while True:
        if not path:
            path = filedialog.askdirectory(parent=app, mustexist=True, title="VRC Shelf · Общая папка для проектов и ассетов")
            if not path:
                (CONFIG/"choose").unlink(missing_ok=True)
                sys.exit(2)
        try:
            root, cache = prepare(path)
            if not config.exists() or config.read_text("utf8") != str(root):
                tmp = config.with_suffix(".tmp")
                tmp.write_text(str(root), encoding="utf8")
                tmp.replace(config)
            (CONFIG/"choose").unlink(missing_ok=True)
            backups=root/"VRC Shelf/Backups"
            legacy=CONFIG/"legacy.json"
            if legacy.is_file():
                cfg=json.loads(legacy.read_text("utf-8-sig"))
                if Path(cfg["root"])==root:
                    cache=Path(os.environ["LOCALAPPDATA"])/"VRCShelf"
                    backups=Path(cfg["backups"])
            if os.environ.get("SHELF_CHECK_RELEASE"):
                sys.path.insert(0,str(Path(__file__).resolve().parent))
                from updater import schedule
                schedule(CONFIG,os.environ.get("SHELF_CHECK_RELEASE"))
            print(json.dumps([str(root), str(cache),str(backups)]))
            return
        except (OSError, ValueError) as error:
            messagebox.showerror("VRC Shelf",str(error),parent=app)
            path = ""


if __name__ == "__main__":
    main()
