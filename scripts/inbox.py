"""Copy selected distributions into the inbox without merging or overwriting sources."""
from pathlib import Path
import sys,os,shutil,json,tempfile
sys.path.insert(0,str(Path(__file__).resolve().parent))
import intake
INBOX=intake.ROOT/'VRC Shelf/Assets'
IMPORT=intake.ROOT/'VRC Shelf/Import'
def add(src,dest=INBOX,seen=None,name=None):
    if src.resolve()!=src.absolute() or not src.name or dest.resolve()!=dest.absolute():raise ValueError('Проверь путь и ссылки')
    if dest.is_relative_to(src) or src.is_relative_to(dest):raise ValueError('Папка уже во входящих или содержит их')
    if src.is_file():
        intake.check_source(src)
        op,path,_=intake.store(src,dest,seen if seen is not None else intake.known({src.stat().st_size}))
        if op=='duplicate':raise ValueError('Уже в библиотеке · '+path)
        return str(Path(path).relative_to(dest))
    if src.is_dir():
        def fail(e):raise e
        for parent,dirs,names in os.walk(src,onerror=fail):
            root=Path(parent)
            if (root/'ProjectSettings/ProjectVersion.txt').exists():raise ValueError('Выбран проект Unity. Добавь отдельную папку ассета.')
            if any((root/x).is_symlink() or getattr(root/x,"is_junction",lambda:False)() for x in dirs+names):raise ValueError('Внутри папки обнаружена ссылка')
    dest.mkdir(exist_ok=True,parents=True)
    target=dest/(name or src.name)
    if target.exists():raise ValueError('Уже есть во входящих · '+src.name)
    with tempfile.TemporaryDirectory(dir=dest,prefix='.shelf-stage-') as tmp:
        stage=Path(tmp)/src.name
        def tree(d):
            return {p.relative_to(d):intake.stamp(p) for p in d.rglob('*') if p.is_file()}
        before=tree(src)
        shutil.copytree(src,stage,symlinks=True)
        if any(f.is_symlink() or getattr(f,"is_junction",lambda:False)() for f in stage.rglob('*')) or tree(stage)!=before or tree(src)!=before:raise ValueError('Папка изменилась во время копирования')
        stage.rename(target)
    return target.name
def layout(info,dest):
    bases=info.get('bases',[])
    base=bases[0] if len(bases)==1 else ('Multi-base' if bases else 'Common')
    target=dest/base/info['category']
    if not target.is_relative_to(dest) or target.resolve()!=target.absolute():raise ValueError('Недоступная папка назначения')
    return target

def folder_info(src):
    if any((p/'ProjectSettings/ProjectVersion.txt').exists() for p in (src,*src.parents)):raise ValueError('Проекты хранятся отдельно в Projects')
    def fail(e):raise e
    files={}
    for parent,dirs,names in os.walk(src,onerror=fail):
        root=Path(parent)
        if (root/'ProjectSettings/ProjectVersion.txt').exists():raise ValueError('Внутри проект Unity')
        if any((root/x).is_symlink() or getattr(root/x,"is_junction",lambda:False)() for x in dirs+names):raise ValueError('В папке есть ссылка')
        for name in names:
            p=root/name
            if p.suffix.lower() in ('.part','.crdownload','.tmp'):raise ValueError('Файл ещё загружается')
            files[p.relative_to(src)]=intake.stamp(p)
    candidates=sorted((src/p for p in files if p.suffix.lower() in intake.TYPES),key=lambda p:(p.suffix.lower()!='.unitypackage',-p.stat().st_size))
    if not candidates:raise ValueError('Не найден пакет, архив или модель')
    for candidate in candidates:
        if candidate.suffix.lower()=='.unitypackage':
            import installation_index as scan
            scan.CACHE.mkdir(parents=True,exist_ok=True)
            st=candidate.stat()
            scan.manifest(candidate,intake.lib.sha(candidate),dict(size=st.st_size,mtime=int(st.st_mtime)))
    rows=[intake.inspect_distribution(p) for p in candidates if p.suffix.lower() in ('.unitypackage','.zip','.7z','.rar')]
    info=next((r for r in rows if r.get('category','').startswith('01 -')),rows[0] if rows else intake.inspect_distribution(candidates[0]))
    info['bases']=sorted(set(b for r in rows or [info] for b in r.get('bases',[])))
    return files,info

def announce(path,info,catalog):
    title=info.get('title','').casefold()
    versions={r['version'] for name,r in catalog.items() if title and r.get('title','').casefold()==title and r.get('version') and r.get('category')==info.get('category') and (r.get('author') or r.get('store'))==(info.get('author') or info.get('store')) and Path(name).is_file() and Path(name)!=path}
    ver=info.get('version')
    if not ver:return ''
    if ver in versions:return 'Другой файл той же версии · '+ver
    if versions:return 'Добавлена версия · '+', '.join(sorted(versions))+' → '+ver
    return 'Версия · '+ver

def receive(src,dest=INBOX,move=False):
    if not src.name or not src.exists() or src.resolve()!=src.absolute() or dest.resolve()!=dest.absolute() or dest.is_relative_to(src) or src.is_relative_to(dest):raise ValueError('Проверь источник и папку назначения')
    if move and src.parent!=IMPORT:raise ValueError('Перемещение только из Import')
    if src.is_dir():
        before,info=folder_info(src)
        parent=layout(info,dest)
        target=parent/src.name
        if target.exists():
            if target.resolve()!=target.absolute():raise ValueError('Ссылка вместо папки')
            other,_=folder_info(target)
            if set(before)==set(other) and all(before[p][0]==other[p][0] and intake.lib.sha(src/p)==intake.lib.sha(target/p) for p in before):return 'Дубль папки · '+str(target)
            version=info.get('version','')
            if not intake.re.fullmatch(r'[0-9]+(?:[._-][0-9]+)*',version):raise ValueError('Папка с таким именем уже есть. Уточни название или версию')
            target=parent/(src.name+' v'+version)
            if target.exists():raise ValueError('Такая версия папки уже есть')
        if move:
            if folder_info(src)[0]!=before:raise ValueError('Папка ещё меняется')
            parent.mkdir(parents=True,exist_ok=True)
            src.rename(target)
        else:
            add(src,parent,name=target.name)
        return 'Добавлена папка · '+str(target.relative_to(dest))
    intake.check_source(src)
    if Path(str(src)+'.meta').exists():raise ValueError('Перетащи папку вместе с .meta')
    before=intake.stamp(src)
    if not before[0]:raise ValueError('Пустой файл')
    seen=intake.known({before[0]})
    for other in dest.rglob('*') if dest.exists() else []:
        if other.is_file() and other.resolve()==other.absolute() and other.stat().st_size==before[0] and other.suffix.lower()==src.suffix.lower():
            seen[intake.lib.sha(other)]=str(other)
    digest=intake.lib.sha(src)
    if digest in seen:return 'Дубль · '+seen[digest]
    name=intake.distribution_name(src)
    info=intake.inspect_distribution(src if src.name==name else src.with_name(name))
    info=intake.describe(src,dict(info,sha=digest),{})
    if info.get('broken'):raise ValueError('Повреждённый пакет')
    if src.suffix.lower()=='.zip':
        with intake.zipfile.ZipFile(src) as z:
            if not z.namelist() or z.testzip():raise ValueError('Архив повреждён или пуст')
    if src.suffix.lower()=='.unitypackage' and src.name==name:
        import installation_index as scan
        scan.CACHE.mkdir(parents=True,exist_ok=True)
        try:scan.manifest(src,digest,dict(size=before[0],mtime=int(src.stat().st_mtime)))
        except Exception as e:raise ValueError('Пакет не прошёл проверку целостности') from e
    if before!=intake.stamp(src):raise ValueError('Файл ещё меняется')
    if move:
        target=layout(info,dest)/name
        if target.exists():target=target.with_name(target.stem+' ['+digest[:10]+']'+target.suffix)
        if target.exists():raise ValueError('Имя уже занято')
        target.parent.mkdir(parents=True,exist_ok=True)
        src.rename(target)
    else:
        status,path,_=intake.store(src,dest,seen,expected=digest)
        if status=='duplicate':return 'Дубль · '+path
        target=Path(path)
    notice=announce(target,info,intake.load(intake.HOME/'catalog.json'))
    return 'Добавлено · '+str(target.relative_to(dest))+(' · '+notice if notice else '')

def receive_many(items,move=False):
    rows=[]
    for src in items:
        try:rows.append(receive(src,move=move))
        except Exception as e:rows.append(src.name+' · '+str(e)[:140])
    return rows

def pick(folder):
    import tkinter as tk
    from tkinter import filedialog
    root=tk.Tk();root.withdraw();root.attributes('-topmost',True)
    items=[filedialog.askdirectory(parent=root,title='Папка ассета')] if folder else filedialog.askopenfilenames(parent=root,title='Пакеты или архивы',filetypes=[('Unity, ZIP, RAR, 7z','*.unitypackage *.zip *.rar *.7z *.fbx *.prefab *.blend *.spp *.psd *.vrm')])
    root.destroy()
    return receive_many([Path(f) for f in items if f])
def organize(dest=INBOX):
    if not dest.is_dir() or dest.resolve()!=dest.absolute():raise ValueError('Проверь папку входящих')
    moved=[];warnings={}
    for src in dest.iterdir():
        if not src.is_file() or src.suffix.lower() not in intake.TYPES or Path(str(src)+'.meta').exists():continue
        try:
            intake.check_source(src)
            before=intake.stamp(src)
            name=intake.distribution_name(src)
            info=intake.inspect_distribution(src if src.name==name else src.with_name(name))
            base=info['bases'][0] if len(info['bases'])==1 else ('Multi-base' if info['bases'] else 'Common')
            target=dest/base/info['category']/name
            if target.resolve()!=target.absolute() or any((d/'ProjectSettings/ProjectVersion.txt').exists() for d in target.parents):raise ValueError('Недоступная папка назначения')
            if target.exists():
                digest=intake.lib.sha(src)
                if intake.lib.sha(target)==digest:
                    warnings[src.name]='Дубль · оставлен во входящих'
                    continue
                target=target.with_name(target.stem+' ['+digest[:10]+']'+target.suffix)
                if target.exists():raise ValueError('Файл с таким именем уже есть')
            target.parent.mkdir(exist_ok=True,parents=True)
            if before!=intake.stamp(src):raise ValueError('Файл ещё изменяется')
            src.rename(target)
            moved.append(str(target.relative_to(dest)))
        except Exception as e:
            warnings[src.name]=str(e)[:90] if isinstance(e,ValueError) else 'Не удалось прочитать или переместить файл'
    return dict(moved=moved,warnings=warnings)
if __name__=='__main__':
    try:
        mode=sys.argv[1]
        if mode.startswith("vault-"):
            import vault
            result=vault.run(mode)
        elif mode in ("disks","consolidate","destination","mergeplan"):
            import drives
            result=drives.run(mode)
        elif mode=="welcome":
            flag=intake.HOME/"welcome"
            if flag.exists():
                import layout as organizer
                result=flag.read_text("ascii")
                if result in ("links","preview"):
                    organizer.run("layout")
                    organizer.run("links")
                flag.unlink()
            else:result=False
        elif mode in ('choose','sources','attach','discover') or mode.startswith('detach-'):
            import sources
            result=sources.manage(mode)
        elif mode in ('external','location','layout','links','relocate'):
            import layout as organizer
            result=organizer.run(mode)
        elif mode=='drop':result=receive_many([Path(x) for x in sys.argv[2:]])
        elif mode=='import':result=receive_many([p for p in IMPORT.iterdir() if p.name.lower()!='desktop.ini'],True)
        else:result=pick(mode=='folder')
        print(json.dumps(result))
    except Exception as e:print(json.dumps(dict(error=str(e))))
