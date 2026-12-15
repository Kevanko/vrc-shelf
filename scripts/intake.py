"""Verified library intake. No project imports, script execution or source deletions."""
from pathlib import Path
import tempfile,hashlib,os,sys,shutil,json,time,tarfile,zipfile,re
sys.path.insert(0,str(Path(__file__).resolve().parent))
import library as lib
from media import ROOT,HOME,load,save
from products import describe

TYPES={'.unitypackage','.zip','.7z','.rar','.prefab','.fbx','.blend','.spp','.psd','.vrm'}
def stamp(p):
    stat=p.stat()
    return stat.st_size,stat.st_mtime_ns
def check_source(p):
    if p.resolve()!=p.absolute() or not p.is_file() or p.suffix.lower() not in TYPES:raise ValueError('Недопустимый файл или ссылка')
    if any((x/'ProjectSettings/ProjectVersion.txt').is_file() for x in p.parents):raise ValueError('Файл внутри проекта Unity')
def known(sizes=None):
    catalog=load(HOME/'catalog.json')
    result={}
    for p in lib.candidates():
        s,t=stamp(p)
        if sizes is not None and s not in sizes:continue
        row=catalog.get(str(p),{})
        h=row.get('sha') if row.get('stamp')==t and row.get('size')==s else None
        result[h or lib.sha(p)]=str(p)
    return result
def distribution_name(p):
    if p.suffix.lower()=='.unitypackage':
        with p.open('rb') as f:
            if f.read(23)==b'Kaydara FBX Binary  \x00\x1a\x00':return p.with_suffix('.fbx').name
    return p.name
def inspect_distribution(p):
    ext=p.suffix.lower()
    names=[]
    if ext=='.unitypackage':
        with tarfile.open(p,'r:*',**({'stream':True} if sys.version_info>=(3,13) else {})) as ar:
            for j,item in enumerate(ar):
                if j>=1500 or item.offset>32*1024**2:break
                if item.isfile() and item.name.endswith('/pathname') and item.size<4096:
                    names.append(ar.extractfile(item).read().decode('utf8','replace').strip('\x00\r\n'))
        if not names:
            with tarfile.open(p,'r:*',**({'stream':True} if sys.version_info>=(3,13) else {})) as ar:
                first=ar.next()
                if not first or not re.match(r'^(?:\./)?[a-fA-F0-9]{32}(?:/|$)',first.name):raise ValueError('Не UnityPackage · проверь формат VPM')
    if ext=='.zip':
        with zipfile.ZipFile(p) as z:
            names=z.namelist()
            if any(x.replace('\\','/').lower().endswith('projectsettings/projectversion.txt') for x in names):raise ValueError('Архив проекта Unity')
    if ext in ('.rar','.7z'):
        import subprocess
        cmd=[os.environ.get('SHELF_7Z',r'C:\Program Files\7-Zip\7z.exe'),'l','-ba','-slt','-sccUTF-8','-p-','--',str(p)]
        result=subprocess.run(cmd,capture_output=True,timeout=30,creationflags=0x08000000 if os.name=="nt" else 0)
        if result.returncode:raise ValueError('Не удалось проверить архив')
        names=[line[7:].replace(chr(92),'/') for line in result.stdout.decode('utf8','replace').splitlines() if line.startswith('Path = ')]
        if not names or any(x.lower().endswith('projectsettings/projectversion.txt') for x in names):raise ValueError('Пустой архив или проект Unity')
    info=describe(p,lib.refine(p,lib.classify(p,names)),{})
    return info
def store(src,dest,seen,expected=None,sort=True):
    check_source(src)
    if dest.resolve()!=dest.absolute():raise ValueError('Ссылка вместо папки библиотеки')
    before=stamp(src)
    if not before[0]:raise ValueError('Пустой файл')
    if expected and expected in seen and Path(seen[expected]).is_file():return 'duplicate',seen[expected],expected
    dest.mkdir(parents=True,exist_ok=True)
    if shutil.disk_usage(dest).free<before[0]+512*1024**2:raise ValueError('Недостаточно места')
    with tempfile.TemporaryDirectory(prefix='.shelf-stage-',dir=dest) as d:
        stage=Path(d)/distribution_name(src)
        digest=hashlib.sha256()
        with src.open('rb') as a,stage.open('xb') as b:
            while chunk:=a.read(4194304):
                digest.update(chunk);b.write(chunk)
        h=digest.hexdigest()
        if stamp(src)!=before or expected and expected!=h:raise ValueError('Исходник изменился')
        if h in seen and Path(seen[h]).is_file():return 'duplicate',seen[h],h
        if lib.sha(stage)!=h:raise ValueError('Ошибка проверки копии')
        info=inspect_distribution(stage)
        if sort:
            base=info['bases'][0] if len(info['bases'])==1 else ('Multi-base' if info['bases'] else 'Common')
            dest=dest/base/info['category']
        if dest.resolve()!=dest.absolute() or any((x/'ProjectSettings/ProjectVersion.txt').exists() for x in (dest,*dest.parents)):raise ValueError('Проверь папку назначения')
        dest.mkdir(parents=True,exist_ok=True)
        target=dest/stage.name
        if target.exists():
            if lib.sha(target)==h:return 'duplicate',str(target),h
            target=dest/(stage.stem+' ['+h[:10]+']'+stage.suffix)
        if target.exists():raise ValueError('Конфликт имён')
        shutil.copystat(src,stage)
        for attempt in range(6):
            try:stage.rename(target);break
            except PermissionError:
                if attempt==5:raise
                time.sleep(.5)
        seen[h]=str(target)
        return 'added',str(target),h
