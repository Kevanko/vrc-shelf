"""List distribution sidecars and bounded embedded artwork without executing source files."""
import os,sys,struct,io,json,base64,hashlib,subprocess,shutil
from pathlib import Path
from PIL import Image

FORMATS={'.spp':'Substance Painter','.blend':'Blender','.pdf':'PDF','.mp4':'Видео','.mov':'Видео','.webm':'Видео','.jpg':'Фото','.png':'Фото','.jpeg':'Фото','.txt':'Текст','.webp':'Фото','.psd':'Photoshop'}
def document_frame(p):
    pdf=p.suffix.lower()=='.pdf'
    program=shutil.which("pdftoppm" if pdf else "ffmpeg",path=os.environ.get("PATH",""))
    if not program or not Path(program).is_absolute() or Path(program).parent==p.parent:return
    cache=Path(os.environ["SHELF_HOME"])/'document-previews'
    cache.mkdir(exist_ok=True)
    st=p.stat()
    dest=cache/(hashlib.sha256(str((p,st.st_size,st.st_mtime_ns)).encode()).hexdigest()+".jpg")
    if dest.is_file():return dest.read_bytes()
    options=['-f','1','-l','1','-singlefile','-scale-to','400','-jpeg',str(p)] if pdf else [
        '-nostdin','-v','error','-protocol_whitelist','file','-f','matroska' if p.suffix.lower()=='.webm' else 'mov',
        '-i',str(p),'-frames:v','1','-vf','scale=400:300:force_original_aspect_ratio=decrease','-f','image2pipe','-c:v','mjpeg','pipe:1']
    data=subprocess.run([program,*options],capture_output=True,timeout=4,creationflags=0x08000000 if os.name=='nt' else 0).stdout
    if data.startswith(b'\xff\xd8') and len(data)<500000:
        dest.write_bytes(data)
        return data

def preview(p):
    try:
        if p.suffix.lower() in ('.blend','.spp'):
            with p.open('rb') as f:data=f.read(4<<20)
            pos=data.find(b'TEST')
            if data.startswith(b'BLENDER') and pos>=0:
                offset=pos+(32 if data[7:9].isdigit() else 24 if data[7:8]==b'-' else 20)
                w,h=struct.unpack_from('<II',data,offset)
                if not 0<w*h<=800000:return
                im=Image.frombytes("RGBA",(w,h),data[offset+8:offset+8+4*w*h]).transpose(Image.Transpose.FLIP_TOP_BOTTOM)
            else:
                start=data.find(b'\x89PNG\r\n\x1a\n')
                if start<0:return
                im=Image.open(io.BytesIO(data[start:]),formats=['PNG'])
        elif p.suffix.lower() in ('.jpg','.jpeg','.png','.webp'):
            im=Image.open(p,formats=['JPEG','PNG','WEBP'])
        elif p.suffix.lower() in ('.mp4','.mov','.webm','.pdf'):
            data=document_frame(p)
            if not data:return
            im=Image.open(io.BytesIO(data),formats=['JPEG'])
        else:return
        with im:
            if im.width*im.height>30000000:return
            im.thumbnail((400,300))
            buf=io.BytesIO()
            im.convert("RGB").save(buf,"JPEG",quality=82)
            return "data:image/jpeg;base64,"+base64.b64encode(buf.getvalue()).decode()
    except Exception:return

def files(anchor,open_id=0):
    root=anchor.parent
    if root.resolve()!=root or not anchor.is_file():return []
    result=[]
    peers=[p for p in root.iterdir() if p.suffix.lower() in ('.unitypackage','.zip','.rar','.7z')]
    if len(peers)>8 or len(peers)>1 and not any(p.stem.lower().startswith(root.name.lower()) for p in peers):return []
    for base,dirs,names in os.walk(root):
        d=Path(base)
        dirs[:]=[n for n in dirs if n.lower() in ('guides','docs','documentation','videos','tutorials','sources','extras','blender','spp','textures','previews','manual','гайд','гайды') and (d/n).resolve()==d/n]
        for name in sorted(names):
            p=d/name
            ext=p.suffix.lower()
            if ext not in FORMATS and ext not in ('.unitypackage','.zip','.7z','.rar') and not (ext.startswith('.z') and ext[2:].isdigit()):continue
            if p.resolve()!=p or not p.is_file():continue
            warning=''
            if ext=='.zip':
                with p.open('rb') as f:
                    f.seek(max(0,p.stat().st_size-65557))
                    tail=f.read()
                i=tail.rfind(b'PK\x05\x06')
                if i<0 or i+22>len(tail):continue
                count=int.from_bytes(tail[i+4:i+6],'little')
                missing=[p.with_suffix('.z%02d'%j).name for j in range(1,min(100,count+1)) if not p.with_suffix('.z%02d'%j).is_file()]
                if not missing and not count and p==anchor:continue
                if missing:warning='Не хватает части архива · '+', '.join(missing)
            if p==anchor and not warning:continue
            key=int(hashlib.sha256(str(p).encode()).hexdigest()[:12],16)
            if open_id==key and ext in FORMATS:
                if os.name=='nt':os.startfile(p)
                else:subprocess.Popen(['xdg-open',str(p)],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
                return True
            result.append(dict(name=p.relative_to(root).as_posix(),id=key,open=ext in FORMATS,note=FORMATS.get(ext,ext[1:].upper()),bytes=p.stat().st_size,warning=warning,thumb=preview(p) if not open_id and len(result)<16 else None))
            if len(result)>=500:break
        if len(result)>=500:break
    return result
if __name__=='__main__':
    print(json.dumps(files(Path(sys.argv[1]),int(sys.argv[2]))))
