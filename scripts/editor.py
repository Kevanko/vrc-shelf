"""Read editor state using the project's own UniCli server. Never launch an editor."""
import json,base64,tempfile,hashlib,struct,queue,threading
from pathlib import Path

def exchange(pipe,request):
    def exact(n):
        data=bytearray()
        while len(data)<n:
            part=pipe.read(n-len(data))
            if not part:raise OSError('Disconnected')
            data.extend(part)
        return bytes(data)
    hello=b'UCLI\x01\x00'
    pipe.write(hello)
    if exact(6)!=hello:raise ValueError('Несовместимая версия UniCli Server')
    data=json.dumps(request,ensure_ascii=False).encode()
    pipe.write(struct.pack('<I',len(data))+data)
    if exact(1)!=b'\x01':raise OSError('No ACK')
    size=struct.unpack('<I',exact(4))[0]
    if not 0<size<=8388608:raise OSError('Invalid response')
    return json.loads(exact(size))

def connected(root,code,timeout):
    # Connect to an existing local server only. No CLI, Hub, editor launch or reconnect.
    name=hashlib.sha256((root/'Assets').as_posix().lower().encode()).hexdigest()[:8]
    response=queue.Queue(1)
    def worker():
        try:
            with open(r'\\.\pipe\unicli-'+name,'r+b',buffering=0) as pipe:
                response.put(exchange(pipe,dict(command='Eval',data=json.dumps(dict(code=code),ensure_ascii=False),format='json',cwd=str(root))))
        except Exception as exc:response.put(exc)
    threading.Thread(target=worker,daemon=True).start()
    try:reply=response.get(timeout=timeout)
    except queue.Empty:raise ValueError('Редактор не ответил вовремя. Повторно запрос не отправлен.')
    if isinstance(reply,Exception):raise ValueError('Нет соединения с активным UniCli Server. Unity не запускается автоматически.') from reply
    return reply

def literal(s):
    return 'System.Text.Encoding.UTF8.GetString(System.Convert.FromBase64String("'+base64.b64encode(str(s).encode()).decode()+'"))'
def evaluate(root,body,timeout=45):
    prefix='if(!string.Equals(System.IO.Path.GetFullPath(UnityEngine.Application.dataPath),'+literal(root/'Assets')+',System.StringComparison.OrdinalIgnoreCase))return "wrong";'
    try:
        data=connected(root,prefix+body,timeout)
        if not data.get('success'):raise ValueError('Unity не выполнила команду. Проверь UniCli, компиляцию и режим редактора.')
        result=json.loads(data['data'])['result']
    except (OSError,TypeError,json.JSONDecodeError,KeyError) as e:
        raise ValueError('Нет ответа от UniCli. Проверь соединение и состояние проекта.') from e
    if result=='wrong':raise ValueError('Ответил другой проект Unity')
    return result
def inspect(root,paths,commit_code=None):
    # No write to the project. CollectDependencies includes unsaved scene references.
    with tempfile.TemporaryDirectory() as d:
        f=Path(d)/'paths.txt';f.write_text('\n'.join(paths),'utf8')
        code='var items=new System.Collections.Generic.HashSet<string>(System.IO.File.ReadAllLines('+literal(f)+'),System.StringComparer.OrdinalIgnoreCase);'+r'''
if(UnityEditor.EditorApplication.isPlayingOrWillChangePlaymode || UnityEditor.EditorApplication.isCompiling || UnityEditor.EditorApplication.isUpdating)return "busy";
var hits=new System.Collections.Generic.HashSet<string>();
var stage=UnityEditor.SceneManagement.PrefabStageUtility.GetCurrentPrefabStage();
if(stage!=null && items.Contains(stage.assetPath))hits.Add(stage.assetPath+"\tPrefab Mode");
for(int i=0;i<UnityEngine.SceneManagement.SceneManager.sceneCount;i++){
 var scene=UnityEngine.SceneManagement.SceneManager.GetSceneAt(i);
 if(!scene.isLoaded)continue;
 if(items.Contains(scene.path))hits.Add(scene.path+"\tОткрытая сцена");
 if(scene.isDirty){
   foreach(var obj in UnityEditor.EditorUtility.CollectDependencies(scene.GetRootGameObjects())){
     if(obj==null)continue;var path=UnityEditor.AssetDatabase.GetAssetPath(obj);
     if(items.Contains(path))hits.Add(path+"\t"+(scene.path==""?scene.name:scene.path)+" · несохранённая сцена");
   }
 }
}
foreach(var obj in UnityEngine.Resources.FindObjectsOfTypeAll<UnityEngine.Object>()){
 if(obj!=null && UnityEditor.EditorUtility.IsPersistent(obj) && UnityEditor.EditorUtility.IsDirty(obj)){
  var path=UnityEditor.AssetDatabase.GetAssetPath(obj);
  if(items.Contains(path))hits.Add(path+"\tНесохранённый объект · "+obj.name.Replace("\n"," "));
 }
}
return "ok\n"+string.Join("\n",hits);
'''
        if commit_code:
            return evaluate(root,code.split('return "ok')[0]+'if(hits.Count>0)return "busy";'+commit_code,90)
        result=evaluate(root,code)
        if not result.startswith('ok'):raise ValueError('Unity занята компиляцией, импортом или Play Mode')
        return [line.split('\t',1) for line in result.splitlines()[1:] if '\t' in line]
def commit(root,stage,verify_only=False):
    code='var stagePath='+literal(stage)+';bool verifyOnly='+str(verify_only).lower()+';'+Path(__file__).with_name('editor_commit.cs.txt').read_text('utf8')
    watched=[Path(line.split('\t')[0]).relative_to(root).as_posix().removesuffix('.meta') for line in (stage/'moves.tsv').read_text('utf8').splitlines() if line.split('\t')[1]!='-']
    return inspect(root,watched,code)
