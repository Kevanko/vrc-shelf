"""Resolve changes against disposable manifest copies. Never invoke the editor."""
from pathlib import Path
import hashlib,json,re,subprocess,sys,tempfile,os
HERE=Path(__file__).resolve().parent
CLI=HERE.parent/'outputs'/'vrc-get.exe'
RESOLVER='com.vrchat.core.vpm-resolver'
ID=re.compile(r'[a-zA-Z0-9][a-zA-Z0-9._-]{0,180}')
VERSION=re.compile(r'\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?(?:\+[a-zA-Z0-9.-]+)?')
def check(ok,msg):
    if not ok:raise ValueError(msg)
def read(p):
    return json.loads(p.read_text('utf-8-sig'))
def metadata(root):
    check(root.is_dir() and root.resolve()==root.absolute(),'Проверь путь проекта')
    files=[root/'ProjectSettings/ProjectVersion.txt',root/'Packages/vpm-manifest.json',root/'Packages/manifest.json']
    files.extend(sorted((root/'Packages').glob('*/package.json')))
    result={}
    for path in files:
        check(path.resolve()==path.absolute() and path.is_file() and path.stat().st_size<=8*1024**2,'Нет доступного манифеста · '+path.name)
        result[path.relative_to(root)]=path.read_bytes()
    return result
def stamp(data):
    digest=hashlib.sha256()
    for path,raw in data.items():digest.update(str(path).encode()+b'\0'+hashlib.sha256(raw).digest())
    return digest.hexdigest()
def versions(root):
    packages=root/'Packages'
    locked=read(packages/'vpm-manifest.json').get('locked',{})
    found={};requires={};local=set()
    for p in packages.glob('*/package.json'):
        r=read(p);k=r.get('name')
        if not k:continue
        check(k not in found,'Повтор пакета · '+k)
        found[k]=r.get('version','?')
        requires[k]=r.get('vpmDependencies') or locked.get(k,{}).get('dependencies') or {}
        if k not in locked:local.add(k)
    for k,v in locked.items():requires.setdefault(k,v.get('dependencies') or {})
    return locked,found,requires,local
def parse(text):
    tasks=[];seen=set()
    for item in text.split(','):
        op,k,v=item.split('~')
        check(op in ('install','upgrade','downgrade','remove','resolve') and k not in seen and len(tasks)<100,'Проверь список пакетов')
        check((op=='resolve' and text=='resolve~~') or (op!='resolve' and ID.fullmatch(k) and not k.startswith('com.unity.') and ((op=='remove' and not v and k!=RESOLVER) or (op!='remove' and VERSION.fullmatch(v)))),'Недопустимый пакет')
        seen.add(k);tasks.append((op,k,v))
    return tasks
def reverse(requirements,key):
    return sorted(f'{k} ({deps[key]})' for k,deps in requirements.items() if key in deps and k!=key)
def allows(spec,version):
    """Check common VPM ranges on the final graph, including local consumers.
    Leave unsupported syntax and prerelease precedence to vrc-get.
    """
    if not re.fullmatch(r'\d+\.\d+\.\d+(?:\+.*)?',version):return None
    target=tuple(map(int,version.split('+')[0].split('.')))
    def bound(token):
        match=re.fullmatch(r'(>=|<=|>|<|=|\^|~)?(\d+|[xX*])(?:\.(\d+|[xX*]))?(?:\.(\d+|[xX*]))?',token)
        if not match:return None
        op,*parts=match.groups()
        nums=[]
        for part in parts:
            if not part or not part.isdigit():break
            nums.append(int(part))
        if not nums:return True if not op else None
        base=tuple(nums+[0]*(3-len(nums)))
        def upper(i):return (*base[:i],base[i]+1,*([0]*(2-i)))
        if op=='^':return base<=target<upper(next((i for i,n in enumerate(nums) if n),len(nums)-1))
        if op=='~':return base<=target<upper(min(1,len(nums)-1))
        if op=='>=':return target>=base
        if op=='<':return target<base
        if op=='>':return target>base if len(nums)==3 else target>=upper(len(nums)-1)
        if op=='<=':return target<=base if len(nums)==3 else target<upper(len(nums)-1)
        return target[:len(nums)]==tuple(nums)
    unknown=False
    for branch in spec.split('||'):
        branch=re.sub(r'^(\S+)\s+-\s+(\S+)$',r'>=\1 <=\2',branch.strip())
        terms=re.sub(r'([<>=~^])\s+',r'\1',branch).split()
        checks=[bound(t) for t in terms]
        if None in checks:unknown=True
        elif all(checks):return True
    return None if unknown else False

def conflicts(tree,actual,after):
    for consumer,deps in tree.items():
        if consumer not in after:continue
        for dep,spec in deps.items():
            if actual.get(consumer)==after[consumer] and actual.get(dep)==after.get(dep):continue
            if dep not in after or allows(spec,after[dep]) is False:
                yield f'{consumer} требует {dep} {spec} · в плане {after.get(dep,"нет пакета")}'
def preview(root,text):
    tasks=parse(text)
    files=metadata(root)
    locked,actual,req,local=versions(root)
    result={'state':stamp(files),'changes':[],'conflicts':[]}
    problems=result['conflicts']
    for op,k,v in tasks:
        if k in local:problems.append(k+' · локальный пакет, VPM им не управляет')
        if op=='remove':
            users=reverse(req,k)
            if users:problems.append(k+' нужен пакетам · '+', '.join(users))
        if k in locked and actual.get(k)!=locked[k]['version']:
            problems.append(k+' · сначала восстанови версию '+locked[k]['version'])
    if problems:return result
    with tempfile.TemporaryDirectory(prefix='Shelf-VPM-') as tmp:
        stage=Path(tmp)
        (stage/'Assets').mkdir()
        for path,raw in files.items():
            dest=stage/path
            dest.parent.mkdir(parents=True,exist_ok=True)
            dest.write_bytes(raw)
        for op,k,v in tasks:
            if v and versions(stage)[1].get(k)==v:continue
            cmd=[str(CLI),op]
            if op!='resolve':
                cmd.append(k)
                if v:cmd.append(v)
                if '-' in v:cmd.append('--prerelease')
                cmd.append('--yes')
            cmd.extend(['--no-update','--project',str(stage)])
            proc=subprocess.run(cmd,capture_output=True,timeout=120,creationflags=0x08000000 if os.name=="nt" else 0)
            output=(proc.stdout+proc.stderr).decode('utf8','replace')
            if proc.returncode:
                problems.append((k or 'VPM')+' · не удалось собрать план. Проверь доступность источника и совместимость версий.')
                break
            if re.search(r'(?im)^\s*(?:error:|conflicts?:|version conflicts?:)',output):
                problems.append((k or 'VPM')+' · vrc-get обнаружил конфликт версий')
        final,after,tree,_=versions(stage)
        problems.extend(conflicts(tree,actual,after))
        for op,k,v in tasks:
            if v and after.get(k)!=v:problems.append(k+' · требуется '+v+', после расчёта '+after.get(k,'отсутствует'))
            if op=='remove' and k in after:problems.append(k+' останется в проекте')
        for k,r in final.items():
            if after.get(k)!=r['version'] and (k not in locked or actual.get(k)==locked[k]['version'] or text=='resolve~~'):
                problems.append(k+' · версия на диске не совпадает с планом')
        for k in sorted(actual.keys()|after.keys()):
            old=actual.get(k);new=after.get(k)
            if old==new:continue
            if k in local or (k==RESOLVER and not new):problems.append(k+' · защищён от изменения')
            result['changes'].append(dict(id=k,old=old,new=new,users=reverse(tree if new else req,k)))
    check(files==metadata(root),'Проект изменился во время проверки. Повтори расчёт.')
    return result
if __name__=='__main__':
    try:
        root=Path(sys.argv[1])
        print(json.dumps({'state':stamp(metadata(root))} if sys.argv[2]=='stamp' else preview(root,sys.argv[2])))
    except Exception as e:
        print(json.dumps(dict(error=str(e)[:320] if type(e)==ValueError else 'Не удалось прочитать VPM · '+type(e).__name__)))
