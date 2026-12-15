"""Independent changesets against a single full Shelf ZIP. Never chain deltas."""
import hashlib,json,os,shutil,sys,tempfile,zipfile
from pathlib import Path
from contextlib import ExitStack
sys.path.insert(0,str(Path(__file__).resolve().parent))
import snapshot
from version_diff import live,manifest,check,valid

def empty_dirs(z):
    if isinstance(z,Overlay):return z.empty
    return {f.filename[:-1] for f in z.infolist() if f.is_dir() and f.filename[:-1] not in snapshot.PARTS}

def stamp(entries):
    h=hashlib.sha256()
    for name in sorted(entries):
        h.update(name.encode()+b'\0'+str(entries[name]).encode()+b'\n')
    return h.hexdigest()

def base_of(path):
    prefix,tail=path.stem.rsplit('-',1)
    current,base=tail.split('~')
    check(current.isdecimal() and base.isdecimal() and int(current)>int(base),'Неверное имя версии')
    return path.with_name(prefix+'-'+base+'.zip')

class Overlay:
    def __init__(self,source,changes,path):
        self.filename=str(path)
        base=manifest(source)
        self.NameToInfo={n:source.getinfo(n) for n in base}
        self.base=source;self.changes=changes
        meta=json.loads(changes.read('shelf.json'))
        check(meta['format']==1 and stamp(base)==meta['base'],'Базовый ZIP не совпадает с версией')
        self.empty=set(meta.get('empty',[]))
        for n in meta['removed']:self.NameToInfo.pop(n)
        for f in changes.infolist():
            if f.filename!='shelf.json':self.NameToInfo[f.filename]=f
        check(stamp(manifest(self))==meta['result'],'Индекс версии повреждён')
    def infolist(self):return list(self.NameToInfo.values())
    def getinfo(self,name):return self.NameToInfo[name]
    def open(self,name):
        self.getinfo(name)
        return (self.changes if name in self.changes.NameToInfo else self.base).open(name)
    def read(self,name):
        with self.open(name) as f:return f.read()

def opened(stack,path):
    def archive(p):
        check(p.is_file() and p.absolute()==p.resolve(),'Нет архива или обнаружена ссылка · '+p.name)
        return stack.enter_context(zipfile.ZipFile(p))
    if path.suffix=='.zip':return archive(path)
    check(path.suffix=='.delta','Неизвестный формат версии')
    return Overlay(archive(base_of(path)),archive(path),path)

def save(root,out,seq,previous,progress=lambda msg:None,reason=None):
    if not previous:return snapshot.capture(root,out,seq,True,progress,reason)
    check(root.absolute()==root.resolve() and (root/'ProjectSettings/ProjectVersion.txt').is_file(),'Нет проекта Unity')
    progress('Проверяю изменения…')
    base=base_of(previous) if previous.suffix=='.delta' else previous
    prefix,ts=out.stem.rsplit('-',1)
    check(base.parent==out.parent and base.stem.rsplit('-',1)[0]==prefix,'Другой проект')
    empty=set();before=snapshot.inventory(root,empty)
    current=live(root)
    with ExitStack() as stack:
        last=opened(stack,previous)
        original=manifest(last.base if isinstance(last,Overlay) else last)
        latest=manifest(last) if isinstance(last,Overlay) else original
        same=current==latest and empty==empty_dirs(last)
        original_same=current==original and empty==empty_dirs(last.base if isinstance(last,Overlay) else last)
    if same or original_same:
        check(snapshot.stable(root,before,empty),'Проект изменился во время проверки')
        match=previous if same else base
        return dict(unchanged=True,existing=int(match.stem.rsplit('-',1)[1].split('~')[0]))
    changed=[n for n in current if current[n]!=original.get(n)]
    removed=sorted(original.keys()-current.keys())
    size=sum(current[n][0] for n in changed)
    total=sum(x[0] for x in current.values())
    if size>total*0.55 and size>64*1024**2:
        return snapshot.capture(root,out,seq,True,progress,reason)
    baseid=int(base.stem.rsplit('-',1)[1])
    path=out.with_name(out.stem+'~'+str(baseid)+'.delta')
    check(base_of(path)==base and not path.exists() and not path.with_suffix('.json').exists(),'Проверь номер версии')
    check(shutil.disk_usage(path.parent).free>size+16*1024**2,'Недостаточно места')
    progress('Записываю изменения · '+str(len(changed))+' файлов')
    with tempfile.TemporaryDirectory(dir=out.parent) as stage:
        tmp=Path(stage)/path.name
        with zipfile.ZipFile(tmp,'x',compression=zipfile.ZIP_DEFLATED,compresslevel=1,strict_timestamps=False) as z:
            z.writestr('shelf.json',json.dumps(dict(format=1,empty=sorted(empty),base=stamp(original),result=stamp(current),removed=removed)))
            for n in changed:z.write(root/n,n)
        with ExitStack() as stack:
            overlay=Overlay(stack.enter_context(zipfile.ZipFile(base)),stack.enter_context(zipfile.ZipFile(tmp)),tmp)
            check(overlay.changes.testzip() is None,'Ошибка проверки версии')
        check(snapshot.stable(root,before,empty),'Файлы изменились во время сохранения. Повтори попытку.')
        result=dict(reason=reason or 'delta',version=int(seq),time=int(ts),base=baseid,bytes=tmp.stat().st_size,sourceBytes=total,files=len(current),changed=len(changed),removed=len(removed))
        metadata=tmp.with_suffix('.json')
        metadata.write_text(json.dumps(result),'utf8')
        metadata.rename(path.with_suffix('.json'))
        tmp.rename(path)
    return result

def extract(path,dest):
    check(dest.is_dir() and dest.absolute()==dest.resolve() and not any(dest.iterdir()),'Нужна новая пустая папка')
    with ExitStack() as stack:
        z=opened(stack,path)
        files=manifest(z)
        for part in snapshot.PARTS:(dest/part).mkdir()
        for name in empty_dirs(z):
            valid(name+'/placeholder')
            (dest/name).mkdir(parents=True,exist_ok=True)
        for name in files:
            f=dest/name
            f.parent.mkdir(parents=True,exist_ok=True)
            check(f.absolute()==f.resolve(),'Небезопасный путь')
            with z.open(name) as src,f.open('xb') as dst:shutil.copyfileobj(src,dst,1048576)
    return dict(files=len(files))

if __name__=='__main__':
    try:
        if sys.argv[1]=='extract':result=extract(Path(sys.argv[2]),Path(sys.argv[3]))
        else:
            root,out,seq,mode,prev=sys.argv[1:]
            def notify(msg):print(json.dumps(dict(progress=msg)),flush=True)
            if mode in ('fast','scheduled'):result=save(Path(root),Path(out),seq,Path(prev) if prev else None,notify,'scheduled' if mode=='scheduled' else None)
            else:result=snapshot.capture(Path(root),Path(out),seq,False,notify)
        print(json.dumps(result))
    except Exception as e:print(json.dumps(dict(error=str(e)[:400])))
