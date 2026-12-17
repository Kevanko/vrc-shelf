"""Single-screen discovery for first launch and settings."""
from pathlib import Path
import json
import queue
import threading
import time
import diskscan


def destination(p):
    return p/"VRC Library" if p.parent==p else p


def select(app):
    return wizard(app,None)


def wizard(app,excluded):
    import tkinter as tk
    from tkinter import filedialog,messagebox
    from setup_library import prepare
    first=excluded is None
    bg,panel,fg,muted,accent="#10121a","#1e2231","#f7f7ff","#b5bfd5","#bcafff"
    app.title("VRC Shelf")
    app.configure(bg=bg)
    app.attributes("-topmost",False)
    app.minsize(630,475)
    app.geometry(f"740x{min(620,app.winfo_screenheight()-90)}")
    logo=Path(__file__).with_name("logo.png")
    if not logo.exists():logo=Path(__file__).parent.parent/"src/logo.png"
    app.iconphoto(True,tk.PhotoImage(file=str(logo)))
    def row(parent=app):
        r=tk.Frame(parent,bg=bg)
        r.pack(fill="x",padx=24,pady=5)
        return r
    def label(parent,text,size=10,color=fg):
        return tk.Label(parent,text=text,bg=bg,fg=color,font=("Segoe UI",size,"bold" if size>11 else "normal"),anchor="w")
    def button(parent,text,command,main=False):
        return tk.Button(parent,text=text,bg=accent if main else panel,fg=bg if main else fg,command=command,
                         font=("Segoe UI",10,"bold"),padx=12,pady=5,relief="flat",cursor="hand2")
    result=[]
    root=Path.home()/"VRC Library"
    cloud=None
    stop=threading.Event()
    events=queue.Queue()
    pending=False
    def close():
        stop.set()
        app.quit()
    app.protocol("WM_DELETE_WINDOW",close)
    label(row(),"Добро пожаловать в VRC Shelf" if first else "Поиск на дисках",18).pack(anchor="w",pady=(9,0))
    label(row(),"Ищем проекты Unity, .unitypackage и ZIP с пакетами. Оригиналы останутся на месте.",10,muted).pack(anchor="w")
    def add_folder():
        name=filedialog.askdirectory(parent=app,mustexist=True,title="Дополнительная папка или диск")
        if name:
            volumes.setdefault(Path(name),tk.BooleanVar(value=True)).set(True)
            draw()
            begin()
    controls=row()
    button(controls,"+ Папка",add_folder).pack(side="right")
    volumes={p:tk.BooleanVar(value=True) for p in diskscan.volumes()}
    chips=tk.Frame(controls,bg=bg)
    chips.pack(side="left",fill="x",expand=True)
    def check(parent,text,var,cmd=None):
        return tk.Checkbutton(parent,text=text,variable=var,command=cmd,bg=bg,fg=fg,activebackground=panel,
                              activeforeground=fg,selectcolor=panel,font=("Segoe UI",10),cursor="hand2")
    def draw():
        for widget in chips.winfo_children():widget.destroy()
        for i,(p,var) in enumerate(volumes.items()):
            check(chips,str(p) if len(str(p))<12 else "…"+str(p)[-10:],var,begin).grid(row=i//5,column=i%5,sticky="w")
    status=row()
    heading=label(status,"Поиск…",12)
    heading.pack(side="left")
    action=button(status,"Остановить",lambda:stop.set() if pending else begin())
    action.pack(side="right")
    location=label(row(),"",9,muted)
    location.pack(fill="x")
    bottom=tk.Frame(app,bg=bg)
    bottom.pack(side="bottom",fill="x",pady=(2,12))
    move=tk.BooleanVar(value=False)
    if first:
        def storage():
            nonlocal root
            folder=filedialog.askdirectory(parent=app,title="Где создать структуру VRC Shelf")
            if folder:
                root=destination(Path(folder))
                path.configure(text=str(root))
                if Path(folder) in volumes:
                    volumes[Path(folder)].set(True)
                    begin()
        def mount():
            nonlocal cloud
            if cloud:cloud=None
            else:
                folder=filedialog.askdirectory(parent=app,title="Папка в подключённом Google Drive")
                if not folder:return
                cloud=Path(folder)
            drive.configure(text="Отключить Drive" if cloud else "+ Google Drive")
            begin()
        line=row(bottom)
        label(line,"Хранить в",10,muted).pack(side="left")
        button(line,"Изменить",storage).pack(side="right")
        path=label(line,str(root),10,accent)
        path.pack(side="left",padx=8,fill="x",expand=True)
        line=row(bottom)
        drive=button(line,"+ Google Drive",mount)
        drive.pack(side="right")
        check(line,"Перенести вместо ярлыков · с подтверждением",move).pack(side="left")
    foot=row(bottom)
    def finish():
        chosen=[paths[i] for i in box.curselection()]
        if pending and not messagebox.askyesno("Поиск продолжается","Закончить поиск сейчас и использовать текущий выбор?",parent=app):return
        if not first:
            result.extend(chosen)
            close()
            return
        try:
            if cloud and (cloud.parent==cloud or cloud.resolve()!=cloud or any(cloud.is_relative_to(r) or r.is_relative_to(cloud) for r in [root,*chosen]) or any((p/"ProjectSettings/ProjectVersion.txt").exists() for p in (cloud,*cloud.parents))):
                raise ValueError("Для Google Drive выбери отдельную папку вне библиотеки и проектов.")
            root.mkdir(exist_ok=True)
            selected,home=prepare(root)
            items=[str(p) for p in chosen if not p.is_relative_to(root)]
            def write(name,data):
                file=home/name
                tmp=file.with_suffix(".next")
                tmp.write_text(json.dumps(data),"utf8")
                tmp.replace(file)
            if items:
                file=home/"discovery.json"
                previous=json.loads(file.read_text("utf8")) if file.exists() else []
                write("discovery.json",list(dict.fromkeys(previous+items)))
            if cloud:write("mounted.json",dict(root=str(cloud),auto=False))
            (home/"welcome").write_text("preview" if move.get() else "links",encoding="ascii")
            result.append(str(selected))
            close()
        except (OSError,ValueError) as error:messagebox.showerror("VRC Shelf",str(error),parent=app)
    submit=button(foot,"Открыть библиотеку" if first else "Добавить выбранные",finish,True)
    submit.pack(side="right")
    button(foot,"Выбрать всё",lambda:select_all(True)).pack(side="left")
    button(foot,"Снять выбор",lambda:select_all(False)).pack(side="left",padx=6)
    count=label(foot,"",10,accent)
    count.pack(side="left")
    frame=tk.Frame(app,bg=panel)
    frame.pack(fill="both",expand=True,padx=24,pady=4)
    bar=tk.Scrollbar(frame)
    bar.pack(side="right",fill="y")
    box=tk.Listbox(frame,bg=panel,fg=fg,selectmode="multiple",exportselection=False,font=("Segoe UI",10),relief="flat",
                   highlightthickness=0,selectbackground="#40365f",activestyle="none",yscrollcommand=bar.set)
    box.pack(fill="both",expand=True)
    bar.configure(command=box.yview)
    paths=[]
    auto=True
    def changed(*_):
        count.configure(text=f"Выбрано {len(box.curselection())}")
    box.bind("<<ListboxSelect>>",changed)
    def select_all(value):
        nonlocal auto
        auto=value
        (box.selection_set if value else box.selection_clear)(0,"end")
        changed()
    def begin():
        nonlocal pending,stop,auto
        stop.set()
        stop=threading.Event()
        auto=pending=True
        paths.clear()
        box.delete(0,"end")
        changed()
        heading.configure(text="Ищем проекты и пакеты…")
        location.configure(text="")
        action.configure(text="Остановить")
        selected=[p for p,v in volumes.items() if v.get()]
        skip=[*(excluded or []),*([cloud] if cloud else [])]
        def work(token):
            from concurrent.futures import ThreadPoolExecutor
            def walk(p):
                last=0
                def progress(path,total):
                    nonlocal last
                    if time.monotonic()-last>.25:
                        events.put((token,"progress",(path,total)))
                        last=time.monotonic()
                    return not token.is_set()
                if token.is_set():return 0
                try:
                    data=diskscan.scan(p,skip,progress,lambda item:events.put((token,"item",item)))
                    return data[1] if data else 0
                except (ValueError,OSError):return 1
            try:
                with ThreadPoolExecutor(max_workers=4) as pool:
                    failures=sum(pool.map(walk,selected))
                events.put((token,"done",failures))
            except Exception as exc:
                events.put((token,"error",str(exc)))
        threading.Thread(target=work,args=(stop,),daemon=True).start()
    seen=set()
    def poll():
        nonlocal pending
        for _ in range(500):
            try:token,event,data=events.get_nowait()
            except queue.Empty:break
            if token is not stop:continue
            if event=="item":
                if not paths:seen.clear()
                if data in seen:continue
                seen.add(data)
                paths.append(data)
                kind="Пакет" if data.suffix.lower() in (".unitypackage",".zip") else "Проект"
                box.insert("end",f"  {kind}    {data.name}     ·     {data.parent}")
                if auto:box.selection_set("end")
            elif event=="progress":
                location.configure(text=f"Поиск на {data[0].anchor}   ·   {str(data[0])[-66:]}")
                heading.configure(text=f"Идёт поиск  ·  {len(paths)}")
            else:
                changed()
                pending=False
                action.configure(text="Искать снова")
                heading.configure(text=("Поиск остановлен" if stop.is_set() else "Найдено")+f"  ·  {len(paths)}")
                location.configure(text=data if event=="error" else (f"Недоступных папок · {data}" if data else "Нажми на строку, чтобы изменить выбор." if paths else "Проверь выбранные диски или добавь папку с проектами."))
        if pending:changed()
        app.after(120 if pending else 400,poll)
    draw()
    app.deiconify()
    begin()
    app.after(150,poll)
    app.mainloop()
    app.withdraw()
    return (result[0] if result else "") if first else result
