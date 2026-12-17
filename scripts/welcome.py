"""Two-step first run, before any background jobs can see the library."""
import json
from pathlib import Path


def select(app):
    import tkinter as tk
    from tkinter import filedialog, messagebox
    from setup_library import prepare
    bg="#11131b"
    panel="#202431"
    fg="#f2f3ff"
    muted="#b2b9d1"
    accent="#c0b3ff"
    app.title("VRC Shelf")
    app.configure(bg=bg)
    app.resizable(False,False)
    app.attributes("-topmost",False)
    logo=tk.PhotoImage(file=str(Path(__file__).parent.parent/"src/logo.png") if (Path(__file__).parent.parent/"src/logo.png").exists() else str(Path(__file__).parent/"logo.png"))
    app.iconphoto(True,logo)
    title=tk.Frame(app,bg=bg)
    title.pack(fill="x",padx=32,pady=(28,4))
    mark=logo.subsample(max(1,logo.width()//36))
    tk.Label(title,image=mark,bg=bg).pack(side="left")
    def label(parent,text,size=11,color=fg,bold=False):
        return tk.Label(parent,text=text,anchor="w",justify="left",wraplength=550,fg=color,bg=parent["bg"],font=("Segoe UI",size,"bold" if bold else "normal"))
    label(title,"  VRC Shelf",15,fg,True).pack(side="left")
    page=label(title,"1 / 2",11,muted)
    page.pack(side="right")
    content=tk.Frame(app,bg=bg,width=560,height=310)
    content.pack(fill="both",expand=True,padx=32,pady=(20,4))
    footer=tk.Frame(app,bg=bg)
    footer.pack(fill="x",padx=32,pady=24)
    def button(parent,text,command,primary=False):
        return tk.Button(parent,text=text,command=command,bg=accent if primary else panel,fg=bg if primary else fg,activebackground="#9986ef",relief="flat",cursor="hand2",font=("Segoe UI",11,"bold" if primary else "normal"),padx=14,pady=7,borderwidth=0)
    root=Path.home()/"VRC Library"
    other=[]
    found=[]
    cloud=[]
    move=tk.BooleanVar(value=False)
    result=[]
    def clear():
        for section in (content,footer):
            for widget in section.winfo_children():widget.destroy()
    def choose():
        nonlocal root
        folder=filedialog.askdirectory(parent=app,title="Основная папка")
        if folder:
            root=Path(folder)
            found.clear()
            cloud.clear()
            other[:]=[p for p in other if not root.is_relative_to(p) and not p.is_relative_to(root)]
            first()
    def first():
        clear()
        page.configure(text="1 / 2")
        label(content,"Где хранить библиотеку?",19,fg,True).pack(fill="x")
        label(content,"Выбери папку с проектами или создай новую. Здесь будут ассеты, проекты, импорт и бекапы.",11,muted).pack(fill="x",pady=(8,24))
        label(content,str(root),11,accent,True).pack(fill="x",pady=6)
        button(content,"Выбрать папку…",choose).pack(anchor="w",pady=8)
        button(footer,"Далее" if root.exists() else "Создать и продолжить",second,True).pack(side="right")
    def attach():
        selected=filedialog.askdirectory(parent=app,mustexist=True,title="Дополнительные проекты и ассеты")
        if not selected:return
        p=Path(selected)
        if p.parent==p or p.resolve()!=p or any(p.is_relative_to(r) or r.is_relative_to(p) for r in [root,*other,*cloud]) or any((r/"ProjectSettings/ProjectVersion.txt").exists() for r in p.parents):
            messagebox.showwarning("VRC Shelf","Выбери отдельную папку вне уже подключённых путей.",parent=app)
            return
        other.append(p)
        second()
    def discover():
        import diskscan
        items=diskscan.choose(app,[root,*other,*cloud])
        found[:]=list(dict.fromkeys(found+items))
        second()
    def drive():
        if cloud:cloud.clear()
        else:
            folder=filedialog.askdirectory(parent=app,mustexist=True,title="Отдельная папка в подключённом Google Drive")
            if not folder:return
            p=Path(folder)
            if p.parent==p or p.resolve()!=p or any(p.is_relative_to(r) or r.is_relative_to(p) for r in [root,*other,*found]) or any((r/"ProjectSettings/ProjectVersion.txt").exists() for r in (p,*p.parents)):
                return messagebox.showwarning("VRC Shelf","Выбери отдельную папку вне проектов и библиотеки.",parent=app)
            cloud.append(p)
        second()
    def finish():
        try:
            root.mkdir(exist_ok=True)
            selected,home=prepare(root)
            if other:
                file=home/"sources.json"
                existing=json.loads(file.read_text("utf8")) if file.exists() else []
                paths=list(dict.fromkeys(existing+list(map(str,other))))
                tmp=file.with_suffix(".next")
                tmp.write_text(json.dumps(paths),"utf8")
                tmp.replace(file)
            if found:
                file=home/"discovery.json"
                previous=json.loads(file.read_text("utf8")) if file.exists() else []
                paths=list(dict.fromkeys(previous+[str(p) for p in found if not any(p.is_relative_to(r) for r in other)]))
                tmp=file.with_suffix(".next")
                tmp.write_text(json.dumps(paths),"utf8")
                tmp.replace(file)
            if cloud:
                (home/"mounted.json").write_text(json.dumps(dict(root=str(cloud[0]),auto=False)),"utf8")
            (home/"welcome").write_text("preview" if move.get() else "links",encoding="ascii")
            result.append(str(selected))
            app.quit()
        except (OSError,ValueError) as error:
            messagebox.showerror("VRC Shelf",str(error),parent=app)
    def second():
        clear()
        page.configure(text="2 / 2")
        label(content,"Другие папки",19,fg,True).pack(fill="x")
        label(content,"Добавь папки с других дисков. По умолчанию Shelf создаст ярлыки и оставит оригиналы на месте.",11,muted).pack(fill="x",pady=(8,12))
        if other:
            box=tk.Listbox(content,bg=panel,fg=fg,relief="flat",height=3,font=("Segoe UI",10),selectbackground="#584690")
            for p in other:box.insert("end",str(p))
            box.pack(fill="x")
        row=tk.Frame(content,bg=bg)
        row.pack(fill="x",pady=6)
        button(row,"Найти на диске…",discover,True).pack(side="left")
        button(row,"+ Папка",attach).pack(side="left",padx=6)
        button(row,"Отключить Drive" if cloud else "+ Google Drive",drive).pack(side="left")
        if cloud:label(content,str(cloud[0]),10,accent).pack(fill="x")
        if found:
            def reset():
                found.clear()
                second()
            button(content,f"Выбрано на диске · {len(found)}    × Сбросить",reset).pack(anchor="w")
        if other:
            def remove():
                if box.curselection():other.pop(box.curselection()[0]);second()
            button(content,"Убрать выбранную",remove).pack(anchor="w")
        tk.Checkbutton(content,text="Перенести файлы на основной диск",variable=move,bg=bg,fg=fg,selectcolor=panel,activebackground=bg,activeforeground=fg,font=("Segoe UI",11)).pack(anchor="w",pady=(12,0))
        label(content,"Перед переносом покажем список и запросим подтверждение.",10,muted).pack(fill="x")
        button(footer,"Назад",first).pack(side="left")
        button(footer,"Открыть библиотеку",finish,True).pack(side="right")
    first()
    app.protocol("WM_DELETE_WINDOW",app.quit)
    app.minsize(640,550)
    app.deiconify()
    app.mainloop()
    app.withdraw()
    return result[0] if result else ""
