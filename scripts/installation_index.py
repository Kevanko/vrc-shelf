"""Read-only GUID census for Shelf. All writes are in the local app cache."""
import json, os, re, sys, tarfile, time, hashlib, zlib
if os.name=="nt":import msvcrt
from pathlib import Path
from collections import defaultdict

HOME = Path(os.environ["SHELF_HOME"])
CACHE = HOME / "install-v1"
GUID = re.compile(rb"(?m)^guid:\s*([a-fA-F0-9]{32})\s*$")
ENTRY = re.compile(r"(?:\./)?([a-f0-9]{32})/(asset|asset\.meta|pathname)")


def load(path):
    try:
        return json.loads(path.read_bytes())
    except (ValueError, OSError):
        return {}


def save(path, data):
    tmp = path.with_suffix(".tmp")
    tmp.write_bytes(json.dumps(data,ensure_ascii=False,separators=(',',':')).encode())
    os.replace(tmp,path)


def project(root):
    base = root / "Assets"
    if not base.is_dir() or base.resolve()!=base.absolute():
        raise ValueError("unavailable")
    name = CACHE / (hashlib.sha256(str(root).encode()).hexdigest()+".project")
    old = load(name)
    current = {}
    pending = [str(base)]
    ambiguous = set()
    ids = set()
    while pending:
        with os.scandir(pending.pop()) as items:
            files = set()
            metas = []
            for item in items:
                if item.is_symlink() or getattr(item,"is_junction",lambda:False)():
                    continue
                if item.is_dir(follow_symlinks=False):
                    pending.append(item.path)
                elif item.name.endswith(".meta"):
                    metas.append(item)
                else:
                    files.add(item.name)
            for meta in metas:
                if meta.name[:-5] not in files:
                    continue
                key = meta.path[len(str(base))+1:]
                st = meta.stat(follow_symlinks=False)
                stamp = [st.st_mtime_ns, st.st_size, getattr(st,"st_birthtime_ns",st.st_ctime_ns)]
                hit = old.get(key)
                if hit and hit[:3] == stamp:
                    guid = hit[3]
                else:
                    with open(meta.path,"rb") as stream:
                        m = GUID.search(stream.read(4096))
                    if not m:
                        continue
                    guid = m[1].decode().lower()
                current[key] = stamp+[guid]
                if guid in ids:
                    ambiguous.add(guid)
                ids.add(guid)
    if current!=old:
        save(name,current)
    return ids-ambiguous,ambiguous


def manifest(path,sha,record):
    dest = CACHE/(sha+".package")
    st = path.stat()
    if st.st_size!=record["size"] or int(st.st_mtime)!=record["mtime"]:
        raise ValueError("stale")
    stamp=[st.st_size,st.st_mtime_ns]
    cached=load(dest)
    if cached.get("stamp")==stamp:
        if cached.get("invalid"):raise ValueError("invalid")
        return cached["files"]
    files={}
    with tarfile.open(path,'r:*',**({'stream':True} if sys.version_info>=(3,13) else {})) as archive:
        for i,item in enumerate(archive):
            if i>=180000 or item.offset>7*1024**3:
                raise ValueError("limit")
            match=ENTRY.fullmatch(item.name)
            if not match or not item.isfile():
                continue
            guid,kind=match.groups()
            row=files.setdefault(guid,{})
            if kind in row:
                raise ValueError("duplicate")
            if kind=="pathname":
                if item.size>4096:
                    raise ValueError("name")
                row[kind]=archive.extractfile(item).read().decode("utf-8-sig").strip("\0\r\n").removesuffix("\n00").removesuffix("\r")
            elif kind=="asset.meta":
                m=GUID.search(archive.extractfile(item).read(4096))
                row[kind]=bool(m and m[1].decode().lower()==guid)
            else:
                row[kind]=True
        while archive.fileobj.read(1024**2):
            if archive.fileobj.tell()>8*1024**3:
                raise ValueError("limit")
    result={}
    for guid,row in files.items():
        if "asset" in row:
            if not row.get("asset.meta") or not row.get("pathname"):
                raise ValueError("incomplete")
            result[guid]=row["pathname"]
    if not result or path.stat().st_mtime_ns!=stamp[1]:
        raise ValueError("empty or changed")
    save(dest,dict(stamp=stamp,files=result))
    return result


def compare(files,owners,ambiguous):
    hits=defaultdict(list)
    conflicts=defaultdict(list)
    for k,g in enumerate(files):
        for j in owners.get(g,()):
            hits[j].append(k)
        for j in ambiguous.get(g,()):
            conflicts[j].append(k)
    pairs={}
    for j in hits.keys()|conflicts.keys():
        found=set(hits[j])
        duplicate=set(conflicts[j])
        missing=[k for k in range(len(files)) if k not in found and k not in duplicate]
        pairs[j]=[len(found),len(missing),len(duplicate)]
    return pairs


def run():
    with (HOME/"index.json").open("rb") as f:
        info=json.loads(f.readline().rsplit(b',"items":[',1)[0]+b'}')["info"]
    projects=info["projects"]
    catalog={r["sha"]:(Path(p),r) for p,r in load(HOME/"catalog.json").items()
             if p.lower().endswith(".unitypackage") and re.fullmatch("[a-f0-9]{64}",r.get("sha",""))}
    status=dict(when=info["when"],projects=[p["path"] for p in projects],checked=0,
                failed=[],packages={},errors=[],total=len(catalog),done=False)
    last=0
    def publish(force=False):
        nonlocal last
        if force or time.monotonic()-last>1:
            save(CACHE/"status.json",status)
            last=time.monotonic()
    publish(True)
    owners=defaultdict(list)
    ambiguous=defaultdict(list)
    for j,p in enumerate(projects):
        try:
            ids,dup=project(Path(p["path"]))
            for g in ids:owners[g].append(j)
            for g in dup:ambiguous[g].append(j)
        except (OSError,ValueError):
            status["failed"].append(j)
        status["checked"]+=1
        publish()
    order=sorted(catalog,key=lambda k:(not (CACHE/(k+".package")).exists(),catalog[k][1]["size"]))
    while catalog:
        priority=load(CACHE/"priority.json").get("sha") if time.monotonic()-last>0.15 else None
        if priority in catalog:
            sha=priority
        else:
            while order[0] not in catalog:order.pop(0)
            sha=order.pop(0)
        path,record=catalog.pop(sha)
        try:
            if record.get("broken"):raise ValueError("broken")
            try:
                files=manifest(path,sha,record)
            except (ValueError,zlib.error,EOFError,tarfile.TarError) as problem:
                if str(problem) not in ("stale","invalid"):
                    st=path.stat()
                    save(CACHE/(sha+".package"),dict(stamp=[st.st_size,st.st_mtime_ns],invalid=True))
                raise
            pairs=compare(files,owners,ambiguous)
            status["packages"][sha]=[len(files),pairs]
            if pairs:
                data={}
                keys=list(files)
                for j,(count,missing,duplicates) in pairs.items():
                    if missing or duplicates:
                        data[j]=[[k for k,g in enumerate(keys) if j not in owners.get(g,()) and j not in ambiguous.get(g,())],
                                 [k for k,g in enumerate(keys) if j in ambiguous.get(g,())]]
                if data:
                    target=CACHE/(sha+".missing")
                    payload=dict(when=info["when"],rows=data)
                    if target.exists() and load(target).get("when")==info["when"]:
                        if load(target).get("rows")=={str(j):v for j,v in data.items()}:continue
                    save(target,payload)
        except (OSError,ValueError,EOFError,tarfile.TarError,KeyError,OverflowError,zlib.error):
            status["errors"].append(sha)
        publish(sha==priority)
    status["done"]=True
    publish(True)
    print(status["checked"],len(status["packages"]),len(status["errors"]),status["failed"])


if __name__=="__main__":
    CACHE.mkdir(exist_ok=True,parents=True)
    with (CACHE/"worker.lock").open("a+b") as lock:
        try:
            if os.name=="nt":
                msvcrt.locking(lock.fileno(),msvcrt.LK_NBLCK,1)
            else:
                import fcntl
                fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
        except OSError:
            sys.exit(17)
        run()
