"""Capture stable on-disk Unity inputs, with no editor or project writes."""
import os,sys,time,json,subprocess,shutil
from pathlib import Path
PARTS=('Assets','Packages','ProjectSettings')
def inventory(root,empty=None):
    files={}
    for part in PARTS:
        pending=[root/part]
        while pending:
            d=pending.pop()
            if d.is_symlink() or getattr(d,"is_junction",lambda:False)():raise ValueError('Недопустимая ссылка '+str(d))
            count=0
            with os.scandir(d) as entries:
                for e in entries:
                    if e.is_symlink() or getattr(e,"is_junction",lambda:False)():raise ValueError('Ссылка '+e.path)
                    count+=1
                    if e.is_dir():pending.append(Path(e.path));continue
                    if e.name.lower().endswith(('.tmp','.temp')) or e.name.startswith('~$') or e.name.lower()=='thumbs.db':continue
                    s=e.stat();files[e.path]=(s.st_size,s.st_mtime_ns)
            if not count and empty is not None and d.parent!=root:empty.add(d.relative_to(root).as_posix())
    return files
def stable(root,before,empty):
    current=set()
    return inventory(root,current)==before and current==empty
def cache_path(root):
    import hashlib
    return Path(os.environ['SHELF_HOME'])/'diff-cache'/(hashlib.sha256(str(root).encode()).hexdigest()+'.json')
def cache_inventory(root,before,crc):
    try:
        path=cache_path(root)
        path.parent.mkdir(exist_ok=True,parents=True)
        tmp=path.with_suffix('.'+str(os.getpid())+'.tmp')
        tmp.write_bytes(json.dumps({f:(*s,crc[f]) for f,s in before.items()},ensure_ascii=False).encode())
        tmp.replace(path)
    except OSError:pass

def capture(root,out,version,fast,progress=lambda message:None,reason=None):
    if not (root/'ProjectSettings/ProjectVersion.txt').is_file() or root.resolve()!=root.absolute():raise ValueError('Нет проекта Unity')
    if out.exists() or out.with_suffix('.json').exists():raise ValueError('Версия уже существует')
    out.parent.mkdir(exist_ok=True,parents=True)
    tmp=out.with_suffix('.partial')
    if tmp.exists():raise ValueError('Уже есть незавершённый архив')
    empty=set();before=inventory(root,empty);total=sum(x[0] for x in before.values())
    if shutil.disk_usage(out.parent).free<total+64*1024**2:raise ValueError('Недостаточно места для версии')
    def run(*args):
        p=subprocess.run([os.environ.get('SHELF_7Z',r'C:\Program Files\7-Zip\7z.exe'),*args],cwd=root,capture_output=True,creationflags=0x08000000 if os.name=="nt" else 0)
        if p.returncode:raise ValueError('7-Zip '+str(p.returncode)+' '+p.stderr.decode('utf8','replace')[:180])
    import zipfile,tempfile
    if fast:
        progress('Быстрое сжатие · '+str(len(before))+' файлов')
        with tempfile.TemporaryDirectory(dir=out.parent) as work:
            listing=Path(work)/'inputs.txt'
            listing.write_text(''.join(f[len(str(root))+1:]+'\n' for f in before),'utf8')
            run('a','-tzip','-mx=1','-mmt=4','-mcu=on','-scsUTF-8','-sse','-spd','-bso0',str(tmp),'@'+str(listing))
        with zipfile.ZipFile(tmp,'a') as archive:
            for part in PARTS:
                if not any(n.startswith(part+'/') for n in archive.namelist()):archive.mkdir(part+'/')
    else:
        write_dense(root,before,total,tmp,progress)
    if empty:
        with zipfile.ZipFile(tmp,'a') as archive:
            for name in sorted(empty):archive.mkdir(name+'/')
    progress('Проверка состава и целостности · '+str(len(before))+' файлов')
    if not stable(root,before,empty):raise ValueError('Файлы изменились во время бекапа. Сохрани изменения и повтори. Незавершённый файл '+str(tmp))
    run('t','-bso0','-p-',str(tmp))
    with zipfile.ZipFile(tmp) as z:
        inside={str(root/x.filename):x.file_size for x in z.infolist() if not x.is_dir()}
        if inside!={k:v[0] for k,v in before.items()}:raise ValueError('Состав бекапа не совпадает с проектом')
        cache_inventory(root,before,{str(root/x.filename):x.CRC for x in z.infolist() if not x.is_dir()})
    result=dict(version=int(version),reason=reason or ('quick' if fast else 'compressed'),time=int(out.stem.rsplit('-',1)[1]),bytes=tmp.stat().st_size,files=len(before),sourceBytes=total)
    with out.with_suffix('.json').open('x',encoding='utf8') as f:json.dump(result,f)
    tmp.rename(out)
    return result
def write_dense(root,before,total,tmp,progress):
    import zipfile
    with zipfile.ZipFile(tmp,'x',compression=zipfile.ZIP_DEFLATED,compresslevel=5,strict_timestamps=False) as archive:
        for folder in PARTS:archive.mkdir(folder+'/')
        done=0;last=0
        for path in before:
            archive.write(path,Path(path).relative_to(root).as_posix())
            done+=before[path][0]
            if time.monotonic()-last>0.45:
                progress(f'Запись · {done*100//max(1,total)}% · {done/1048576:.0f} из {total/1048576:.0f} МиБ')
                last=time.monotonic()
if __name__=='__main__':
    try:print(json.dumps(capture(Path(sys.argv[1]),Path(sys.argv[2]),sys.argv[3],sys.argv[4]=='fast',lambda message:print(json.dumps(dict(progress=message)),flush=True))))
    except Exception as e:print(json.dumps(dict(error=str(e))))
