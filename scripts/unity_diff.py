"""Read local Unity YAML objects and follow serialized package references in a ZIP."""
import re,hashlib,json,os
from pathlib import Path
from transfer import GUID,REF,check
import snapshot

def guid_index(z):
    p=Path(z.filename);stat=p.stat()
    key=hashlib.sha256(f'{p}|{stat.st_mtime_ns}|{stat.st_size}'.encode()).hexdigest()
    path=snapshot.cache_path(p).parent/('guid-'+key+'.json')
    try:return json.loads(path.read_bytes())
    except (ValueError,OSError):pass
    index={}
    for f in z.infolist():
        if not f.filename.endswith('.meta'):continue
        with z.open(f) as stream:match=GUID.search(stream.read(4096))
        if match:index.setdefault(match[1].decode(),[]).append(f.filename[:-5])
    try:
        path.parent.mkdir(parents=True,exist_ok=True)
        tmp=path.with_suffix('.tmp');tmp.write_text(json.dumps(index),'utf8');tmp.replace(path)
    except OSError:pass
    return index

def dependencies(z,names):
    check(0<len(names)<=5000,'Выбери до 5000 файлов')
    index=guid_index(z);seen=set(names);pending=list(names)
    missing={};found={};ignored=set()
    while pending:
        source=pending.pop()
        for name in (source,source+'.meta'):
            if name not in z.NameToInfo:continue
            if name.lower().endswith(('.png','.jpg','.tga','.psd','.gif','.wav','.mp3','.ogg','.fbx','.dll','.zip','.unitypackage','.mp4')):continue
            with z.open(name) as stream:
                tail=b'';refs=set()
                while chunk:=stream.read(1048576):
                    data=tail+chunk;tail=data[-64:]
                    if b'guid:' in data:refs.update(REF.findall(data))
            for key in sorted(refs):
                guid=key.decode()
                if guid.startswith('0000000000000000'):continue
                choices=index.get(guid,[])
                if len(choices)!=1:
                    missing.setdefault(guid,source);continue
                target=choices[0]
                if target in seen:continue
                if target not in z.NameToInfo:
                    ignored.add(target);continue
                seen.add(target);found[target]=source
                if not target.startswith('Packages/'):pending.append(target)
                check(len(seen)<=5000,'Цепочка превышает 5000 файлов. Выбери меньшую группу.')
    return dict(files=found,unknown=sorted(missing),sources=missing,folders=sorted(ignored))

BLOCK=re.compile(r'^--- !u!\d+ &(-?\d+)[^\n]*\n',re.M)
def blocks(raw):
    starts=list(BLOCK.finditer(raw))
    return {m[1]:raw[m.end():starts[i+1].start() if i+1<len(starts) else len(raw)] for i,m in enumerate(starts)}
def field(block,k):
    m=re.search(r'(?m)^  '+k+r': (.*)$',block)
    return m[1].strip() if m else ''
def owner(block,items):
    go=field(block,'m_GameObject')
    match=re.search(r'fileID: (-?\d+)',go)
    return field(items.get(match[1],''),'m_Name') if match else field(block,'m_Name')
def fields(block):
    result={};path=[];counts={}
    for l in block.splitlines():
        if not l.strip():continue
        level=len(l)-len(l.lstrip())
        label,sep,value=l.strip().partition(':')
        while path and path[-1][0]>=level:path.pop()
        if not sep or len(label)>120:label='данные';value=l.strip()
        key='.'.join([p[1] for p in path]+[label])
        if not value.strip():path.append((level,label));continue
        counts[key]=counts.get(key,0)+1
        if counts[key]>1:key+=f' [{counts[key]}]'
        result[key]=value.strip()
    return result
def semantic(left,right):
    a,b=blocks(left),blocks(right)
    if not (a or b):return ['Файл не содержит читаемых объектов Unity YAML.']
    rows=[];total=0
    for id in sorted(a.keys()|b.keys(),key=int):
        x=a.get(id,'');y=b.get(id,'')
        if x==y:continue
        total+=1
        if len(rows)>600:continue
        item=y or x;kind=item.split(':',1)[0].strip()
        label=owner(y,b) or owner(x,a) or 'Объект'
        if kind=='MonoBehaviour':
            script=field(item,'m_Script')
            if script:kind+=' · '+script[:90]
        rows.append(('+' if not x else '-' if not y else '•')+f' {label} · {kind}  #{id}')
        if not x or not y:continue
        f,g=fields(x),fields(y)
        delta=[k for k in sorted(f.keys()|g.keys()) if f.get(k)!=g.get(k)]
        for k in delta[:40]:
            rows.append(f"  {k}   {f.get(k,'∅')[:160]} → {g.get(k,'∅')[:160]}")
        if not delta:rows.append('  Изменился порядок или формат записи')
        if len(delta)>40:rows.append(f'  Ещё полей · {len(delta)-40}')
    return [f'Изменено блоков · {total}']+rows+(['… Список сокращён'] if len(rows)>600 else [])
