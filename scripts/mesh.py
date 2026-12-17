"""Read FBX geometry only. Do not execute package scripts or load referenced textures."""
from pathlib import Path
import os,tempfile,sys,tarfile,json,base64,re,io
from PIL import Image
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'outputs/mesh-runtime'))
sys.path.insert(0,str(Path(__file__).resolve().parent))
from media import HOME,load
import numpy as np
import assimp_py as ai
def candidates(path,materials):
    names={};data={};used=0;maps={}
    with tarfile.open(path,'r:*',**({'stream':True} if sys.version_info>=(3,13) else {})) as ar:
        for i,m in enumerate(ar):
            if i>150000 or m.offset>4*1024**3:break
            if not m.isfile():continue
            guid,_,kind=m.name.rpartition('/')
            if kind=='pathname' and m.size<4096:names[guid]=ar.extractfile(m).read().decode('utf8','replace').strip().removesuffix('\n00').removesuffix('\r')
            elif kind=='asset' and 128<m.size<=96*1024**2:
                f=ar.extractfile(m);head=f.read(32)
                if head.startswith((b'Kaydara FBX Binary',b'; FBX')) and used+m.size<=180*1024**2:
                    data[guid]=head+f.read();used+=m.size
                elif head.startswith(b'%YAML') and m.size<500000:
                    body=head+f.read()
                    tint=re.search(rb'- _(?:BaseColor|Color): \{r: ([\d.e+-]+), g: ([\d.e+-]+), b: ([\d.e+-]+)',body)
                    if tint:maps[guid+'#color']=[max(0,min(1,float(x))) for x in tint.groups()]
                    match=re.search(rb'- _(?:MainTex|BaseMap):\s+m_Texture: \{fileID: \d+, guid: ([a-f0-9]{32})',body)
                    if match:maps[guid]=match[1].decode()
    for k,target in maps.items():
        name=Path(names.get(k.split('#')[0],''))
        if name.suffix.lower()!='.mat':continue
        if k.endswith('#color'):
            materials['#'+clean(name.stem)]=target
            continue
        materials.setdefault(clean(name.stem),target)
        parts=Path(names.get(target,'')).stem.split('_')
        if len(parts)>1 and parts[-1].lower() in ('albedo','diffuse','basecolor'):
            materials.setdefault(clean(parts[-2]),target)
    return sorted(((Path(names[k]).name,v) for k,v in data.items() if names.get(k,'').lower().endswith('.fbx')),key=lambda x:-len(x[1]))
def clean(name):
    return re.sub('[^a-z0-9]','',re.sub(r'(?:mat|\.00\d)$','',name.lower()))
def textures(path,wanted):
    out={}
    if not wanted:return out
    with tarfile.open(path,'r:*',**({'stream':True} if sys.version_info>=(3,13) else {})) as ar:
        for i,m in enumerate(ar):
            if i>150000 or m.offset>4*1024**3 or len(out)>=12:break
            k,_,kind=m.name.rpartition('/')
            if not m.isfile() or kind!='asset' or k not in wanted or m.size>48*1024**2:continue
            try:
                with Image.open(io.BytesIO(ar.extractfile(m).read()),formats=['PNG','JPEG','TGA']) as im:
                    if im.width*im.height>20000000:continue
                    im.thumbnail((1024,1024))
                    buf=io.BytesIO()
                    im.convert('RGB').save(buf,'JPEG',quality=90)
                    out[k]=base64.b64encode(buf.getvalue()).decode()
            except (OSError,ValueError,Image.DecompressionBombError):continue
            if len(out)==len(wanted):break
    return out
def mesh(data):
    with tempfile.TemporaryDirectory(dir=HOME) as tmp:
        f=Path(tmp)/'model.fbx';f.write_bytes(data)
        cwd=os.getcwd()
        os.chdir(tmp)
        try:scene=ai.import_file('model.fbx',ai.Process_Triangulate|ai.Process_PreTransformVertices|ai.Process_GenSmoothNormals|ai.Process_JoinIdenticalVertices|ai.Process_SortByPType)
        finally:os.chdir(cwd)
    arrays=[];parts=[];count=0
    for m in scene.meshes:
        if not m.num_faces or m.num_indices!=m.num_faces*3:continue
        count+=m.num_indices
        if count>3000000:raise ValueError('Too many faces')
        vertices=np.asarray(m.vertices).reshape(-1,3)
        normals=np.asarray(m.normals).reshape(-1,3)
        indices=np.asarray(m.indices).reshape(-1)
        uv=np.asarray(m.texcoords[0]).reshape(len(vertices),-1)[:,:2] if m.texcoords else np.zeros((len(vertices),2))
        arrays.append(np.hstack((vertices,normals,uv))[indices])
        parts.append([scene.materials[m.material_index].get('NAME','')[:80] if m.texcoords else '',int(m.num_indices)])
    if not arrays:raise ValueError('В модели нет треугольников')
    a=np.vstack(arrays)
    if not np.isfinite(a).all():raise ValueError('Invalid data')
    v=a[:,:3];v-=(v.max(axis=0)+v.min(axis=0))/2;v/=max(float(np.max(np.abs(v))),1e-8)
    return dict(parts=parts,vertices=base64.b64encode(a.astype('<f4').tobytes()).decode())
def main(path,index):
    cache=HOME/'mesh-cache';cache.mkdir(exist_ok=True)
    st=path.stat()
    from hashlib import sha256
    k=sha256(str(('uv4',str(path),st.st_size,st.st_mtime_ns,index)).encode()).hexdigest()
    dest=cache/(k+'.json')
    if dest.exists():
        dest.touch();sys.stdout.buffer.write(dest.read_bytes());return
    materials={}
    if path.suffix.lower()=='.unitypackage':models=candidates(path,materials)
    elif path.suffix.lower()=='.fbx' and st.st_size<=96*1024**2:models=[(path.name,path.read_bytes())]
    else:models=[]
    if not models:
        print(json.dumps({'error':'Подходящая FBX-модель не найдена в этом файле.'}));return
    result=mesh(models[index][1]);result['names']=[n for n,_ in models]
    unique_maps={v for k,v in materials.items() if not k.startswith('#')}
    for part in result['parts']:
        name=clean(part[0])
        texture=materials.get(name) if name else None
        if not texture and name in ('defaultmaterial','default') and len(unique_maps)==1 and len(models)==1:
            texture=next(iter(unique_maps))
        part.extend([texture,materials.get('#'+name)])
    result['textures']=textures(path,{part[2] for part in result['parts'] if part[2]})
    raw=json.dumps(result).encode()
    tmp=dest.with_suffix('.partial');tmp.write_bytes(raw);tmp.replace(dest)
    size=0
    for f in sorted(cache.glob('*.json'),key=lambda f:-f.stat().st_mtime_ns):
        if not re.fullmatch('[a-f0-9]{64}.json',f.name):continue
        size+=f.stat().st_size
        if size>256*1024**2:f.unlink()
    sys.stdout.buffer.write(raw)
if __name__=='__main__':
    try:main(Path(sys.argv[1]),int(sys.argv[2]))
    except Exception:print(json.dumps({'error':'Не удалось построить 3D. В составе можно проверить модели и изображения.'}))
