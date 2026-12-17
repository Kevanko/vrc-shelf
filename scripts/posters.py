"""Render bounded, static library posters from actual package meshes."""
from pathlib import Path
import sys,os,base64,io,re,subprocess
sys.path.insert(0,str(Path(__file__).resolve().parent))
from media import HOME,load,save,key,pic
def render(path,code):
    sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'outputs/preview-runtime'))
    import moderngl as gl,numpy as np
    from PIL import Image
    from mesh import candidates,mesh,textures,clean
    mats={};models=candidates(Path(path),mats)
    if not models:return
    def rank(row):
        n=row[0].lower()
        return len(row[1])*(.01 if re.search('demo|example|preview|sphere|collider|gridmesh|dummy',n) else 1)
    data=mesh(max(models,key=rank)[1])
    ids=[mats.get(clean(n)) for n,_ in data['parts']]
    maps=textures(Path(path),set(filter(None,ids)))
    a=np.frombuffer(base64.b64decode(data['vertices']),dtype='<f4').reshape(-1,8).copy()
    angle=.39;tilt=.105
    c,s=np.cos(angle),np.sin(angle);u,v=np.cos(tilt),np.sin(tilt)
    rot=np.array([[c,0,s],[s*v,u,-v*c],[-s*u,v,c*u]])
    for offset in (0,3):a[:,offset:offset+3]=a[:,offset:offset+3]@rot.T
    pos=a[:,:3];pos-=(pos.max(0)+pos.min(0))/2;pos/=max(1e-6,np.abs(pos).max())
    pos[:,:2]*=.87/max(.03,np.abs(pos[:,:2]).max())
    ctx=gl.create_standalone_context()
    f=ctx.simple_framebuffer((896,896),components=4);f.use();f.clear(0,0,0,0);ctx.enable(gl.DEPTH_TEST)
    shader=ctx.program(vertex_shader="""#version 330
in vec3 p;in vec3 n;in vec2 uv;out vec2 st;out vec3 N;
void main(){N=n;st=uv;gl_Position=vec4(p.xy,-p.z*.5,1.);}
""",fragment_shader="""#version 330
in vec3 N; in vec2 st; uniform sampler2D albedo;out vec4 outColor;
void main(){vec3 n=normalize(N);if(n.z<0.)n=-n;
float k=max(0.,dot(n,normalize(vec3(-.6,.85,.85))));
float rim=pow(1.-abs(n.z),2.6);
vec3 color=texture(albedo,st).rgb;
outColor=vec4(color*(.53+.55*k)+vec3(.26,.39,.5)*rim+vec3(.17)*pow(max(0.,dot(n,normalize(vec3(-.4,.6,1.)))),28.),1.);}
""")
    vao=ctx.vertex_array(shader,[(ctx.buffer(a.tobytes()),'3f 3f 2f','p','n','uv')])
    start=0
    for j,(_,n) in enumerate(data['parts']):
        if ids[j] in maps:
            im=Image.open(io.BytesIO(base64.b64decode(maps[ids[j]]))).convert('RGB').transpose(Image.Transpose.FLIP_TOP_BOTTOM)
        else:im=Image.new('RGB',(1,1),['#bfb6f8','#7cbfda','#e9c2ca','#91a3de'][j%4])
        tex=ctx.texture(im.size,3,im.tobytes(),alignment=1);tex.use();vao.render(vertices=n,first=start);tex.release();start+=n
    fg=Image.frombytes('RGBA',f.size,f.read(components=4)).transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    if not fg.getbbox():return
    y,x=np.ogrid[-1:1:896j,-1:1:896j];light=np.exp(-1.6*((x+.18)**2+(y+.23)**2))
    bg=Image.fromarray(np.stack([18+51*light,21+47*light,36+65*light],axis=2).astype('uint8'))
    bg.paste(fg,mask=fg.getchannel('A'));bg.thumbnail((512,512),Image.Resampling.LANCZOS)
    temp=pic(code).with_suffix('.part');bg.save(temp,'JPEG',quality=92);temp.replace(pic(code))
def run():
    db=load(HOME/'catalog.json');pub=load(HOME/'public.json');old=load(HOME/'posters.json')
    for path,r in sorted(db.items(),key=lambda x:x[1]['size']):
        if not path.lower().endswith('.unitypackage') or pub.get(r.get('store'),{}).get('pic') or load(HOME/'matches'/(r['sha']+'.json')).get('auto'):continue
        code=key('studio1'+r['sha'])
        if r['sha'] in old and (not old[r['sha']] or pic(code).is_file()):continue
        if not pic(code).exists():
            try:subprocess.run([sys.executable,'-I','-B',__file__,path,code],timeout=85,creationflags=0x08000000 if os.name=="nt" else 0,stderr=subprocess.DEVNULL)
            except subprocess.TimeoutExpired:continue
        old[r['sha']]=code if pic(code).is_file() else ''
        save(HOME/'posters.json',old)
    print('posters',sum(bool(v) for v in old.values()),'checked',len(old))
if __name__=='__main__':
    if len(sys.argv)==3:render(*sys.argv[1:])
    else:run()
