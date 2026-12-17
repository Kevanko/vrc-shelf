"""One-time discovery. Never register an entire volume as a live source."""
import os
import time
from pathlib import Path

SKIP = set("windows programdata appdata node_modules $recycle.bin temp trash proc sys dev run lost+found".split())
SKIP.update(("program files","program files (x86)","system volume information","vrcshelf-backups","google drive","onedrive","vrc shelf","windows.old"))


def scan(top, excluded, progress=lambda *_: True):
    top = Path(top)
    paths, errors = [], []
    def error(exc):
        errors.append(exc.filename)
    if top.resolve()!=top or any((p/"ProjectSettings/ProjectVersion.txt").exists() for p in top.parents):
        raise ValueError("Выбери диск или папку вне проекта и без ссылок.")
    if any((p/".library").is_file() for p in (top,*top.parents)):
        raise ValueError("Эта папка уже организована VRC Shelf.")
    for base, dirs, files in os.walk(top, onerror=error):
        p = Path(base)
        if not progress(p,len(paths)):
            return None
        if any(p.is_relative_to(r) for r in excluded) or ".library" in files:
            dirs.clear()
            continue
        if "ProjectSettings" in dirs and (p/"ProjectSettings/ProjectVersion.txt").is_file():
            if "Assets" in dirs and p.parent!=p and not any(r.is_relative_to(p) for r in excluded):
                paths.append(p)
            dirs.clear()
            continue
        if "package.json" in files and "Packages" in p.parts:
            dirs.clear()
            continue
        dirs[:] = [n for n in dirs if not n.startswith(".") and n.casefold() not in SKIP
                   and not (p/n).is_symlink() and not getattr(p/n,"is_junction",lambda:False)()
                   and (os.name=="nt" or not os.path.ismount(p/n))]
        for n in files:
            if n.lower().endswith(".unitypackage") and n+".meta" not in files:
                f=p/n
                if f.is_file() and not f.is_symlink() and not Path(str(f)+".meta").exists() and f not in excluded:
                    paths.append(f)
    return paths,len(errors)


def choose(app, excluded):
    import tkinter as tk
    from tkinter import filedialog,messagebox
    start=filedialog.askdirectory(parent=app,mustexist=True,title="Выбери корень диска для полного поиска или отдельную папку")
    if not start:return []
    window=tk.Toplevel(app,bg="#161922")
    window.title("Проекты Unity и .unitypackage")
    window.geometry("690x390")
    window.grab_set()
    label=tk.Label(window,bg="#161922",fg="white",font=("Segoe UI",11),anchor="w")
    label.pack(fill="x",padx=16,pady=12)
    box=tk.Listbox(window,selectmode="extended",exportselection=False,bg="#202431",fg="white",selectbackground="#584690",relief="flat")
    box.pack(fill="both",expand=True,padx=16)
    result=[]
    stop=False
    def cancel():
        nonlocal stop
        stop=True
    window.protocol("WM_DELETE_WINDOW",cancel)
    button=tk.Button(window,text="Отмена",command=cancel)
    button.pack(side="left",padx=16,pady=12)
    last=0
    def progress(p,count):
        nonlocal last
        if time.monotonic()-last>.12:
            last=time.monotonic()
            label.configure(text=f"Найдено {count}   ·   {str(p)[-62:]}")
            window.update()
        return not stop
    try:
        data=scan(start,excluded,progress)
        if stop or data is None:return []
        paths,errors=data
        label.configure(text=f"Найдено {len(paths)}  ·  Недоступных папок {errors}  ·  Выделение через Ctrl и Shift")
        for p in paths:box.insert("end",str(p))
        box.selection_set(0,"end")
        def accept():
            result.extend(paths[i] for i in box.curselection())
            window.destroy()
        button.configure(command=window.destroy,text="Закрыть")
        window.protocol("WM_DELETE_WINDOW",window.destroy)
        if paths:
            tk.Button(window,text="Выбрать все",command=lambda:box.selection_set(0,"end")).pack(side="left")
            tk.Button(window,text="Добавить выбранные",bg="#c0b3ff",command=accept).pack(side="right",padx=16)
        window.wait_window()
    except (OSError,ValueError) as e:
        messagebox.showwarning("VRC Shelf",str(e),parent=app)
    finally:
        if window.winfo_exists():window.destroy()
    return result
