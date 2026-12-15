"""Import only known project paths and opening times from Unity Hub logs."""
import sys,os,json
from pathlib import Path
from datetime import datetime
sys.path.insert(0,str(Path(__file__).resolve().parent))
from media import HOME,load,save
def run():
    path=HOME/'hub-opens.json'
    history=load(path)
    with (HOME/'index.json').open(encoding='utf8') as f:projects=json.loads(f.readline().split(',"items":[')[0]+'}')['info']['projects']
    allowed={p['path'].lower() for p in projects}
    for f in (Path(os.environ['APPDATA'])/'UnityHub/logs').glob('info-log*'):
        try:
            with f.open('rb') as stream:
                for line in stream:
                    if b'openProject projectPath: ' not in line:continue
                    try:
                        item=json.loads(line)
                        key=(item.get('msg') or item['message']).split('openProject projectPath: ',1)[1].split(', current editor:')[0].strip().lower()
                        if key in allowed:
                            stamp=int(datetime.fromisoformat(item.get('time') or item['timestamp']).timestamp())
                            history[key]=max(history.get(key,0),stamp)
                    except (ValueError,TypeError,KeyError,IndexError):continue
        except OSError:continue
    save(path,history)
if __name__=='__main__':run()
