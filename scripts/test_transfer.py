"""Exercise package transactions on disposable project roots only."""
import sys,unittest,tarfile,io,tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
import transfer as t
from unittest.mock import patch
class TestTransfer(unittest.TestCase):
    def setUp(self):
        tmp=tempfile.TemporaryDirectory(dir='.scratch')
        self.addCleanup(tmp.cleanup)
        self.root=Path(tmp.name).resolve()
        import snapshot
        cache=patch.object(snapshot,'cache_path',lambda p:self.root/'cache'/(p.name+'.json'))
        cache.start();self.addCleanup(cache.stop)
        t.HISTORY=self.root/'journal'
        for folder in ('Assets','ProjectSettings','Packages'):(self.root/folder).mkdir()
        (self.root/'ProjectSettings/ProjectVersion.txt').touch()
        self.pack=self.root/'test.unitypackage'
        self.f=self.root/'Assets/Проверка [test]/A.prefab'
        self.package('Assets/Проверка [test]/A.prefab')
    def package(self,path):
        with tarfile.open(self.pack,'w:gz') as f:
            for k,raw in [('pathname',path.encode()),('asset',b'example'),('asset.meta',b'guid: '+b'a'*32+b'\n')]:
                info=tarfile.TarInfo('a'*32+'/'+k);info.size=len(raw);f.addfile(info,io.BytesIO(raw))
    def runop(self,op,token=''):
        return t.operation(self.root,self.pack,op,token)
    def commit(self,op):
        return self.runop(op,self.runop(op)['token'])
    def test_folder(self):
        self.commit('add')
        meta=Path(str(self.f.parent)+'.meta')
        meta.write_bytes(b'guid: '+b'b'*32)
        other=self.root/'Assets/Other.unity'
        other.write_bytes(b'guid: '+b'a'*32)
        plan=lambda token='':t.folder_plan(self.root,self.f,token)
        self.assertTrue(plan()['blocked'])
        import project_tools as pt
        req=dict(op='folder',name=self.f.parent.relative_to(self.root).as_posix())
        self.assertTrue(pt.run(self.root,req)['blocked'])
        with self.assertRaises(ValueError): pt.run(self.root,dict(req,name='Assets'))
        other.write_bytes(b'')
        result=pt.run(self.root,dict(req,token=pt.run(self.root,req)['token']))
        self.assertFalse(meta.exists() or self.f.parent.exists())
        undo=lambda token='':t.undo(self.root,result['id'],token)
        undo(undo()['token'])
        self.assertTrue(meta.exists() and self.f.read_bytes()==b'example')
    def test_version(self):
        import snapshot,zipfile,inbox
        (self.root/'Temp').mkdir()
        (self.root/'Temp/UnityLockfile').touch()
        folder=self.root/'Packages/demo.temp'
        folder.mkdir();(folder/'имя').touch()
        (self.root/'Assets/skip.tmp').touch()
        for v in [1,2]:
            out=self.root/f'log-X-{v}.zip'
            self.assertEqual(snapshot.capture(self.root,out,v,v==1)['files'],2)
            with zipfile.ZipFile(out) as z:self.assertIn('Packages/demo.temp/имя',z.namelist())
        import versions
        with tempfile.TemporaryDirectory(dir='.scratch') as tmp:
            tmp=Path(tmp).resolve()
            dest=tmp/'inbox'
            package=tmp/self.pack.name
            package.write_bytes(self.pack.read_bytes())
            with patch.object(inbox.intake,'known',return_value={}):
                with self.assertRaises(ValueError):inbox.add(self.pack,dest)
                inbox.add(package,dest)
                with self.assertRaises(ValueError):inbox.add(package,dest)
            (self.root/'Assets/Empty').mkdir()
            versions.save(self.root,tmp/'test-1.zip',1,None)
            (self.root/'Assets/Next').mkdir()
            versions.save(self.root,tmp/'test-2.zip',2,tmp/'test-1.zip')
            for name in ('test-1.zip','test-2~1.delta'):
                export=tmp/(name+'.out');export.mkdir()
                versions.extract(tmp/name,export)
                self.assertTrue((export/'Assets/Empty').is_dir())
                self.assertEqual((export/'Assets/Next').exists(),name.endswith('.delta'))
    def test_import_drop_bundle_archive_version_and_duplicate(self):
        import inbox,zipfile,installation_index as idx
        with tempfile.TemporaryDirectory(dir='.scratch') as d,patch.object(inbox.intake,'known',return_value={}),patch.object(idx,'CACHE',self.root/'cache'):
            top=Path(d).resolve()/'Import';top.mkdir()
            dest=top.parent/'library'
            with patch.object(inbox,'IMPORT',top):
                source=top/'Example Hoodie v1.2.unitypackage'
                source.write_bytes(self.pack.read_bytes())
                first=inbox.receive(source,dest)
                self.assertIn('1.2',first)
                self.assertTrue(source.exists())
                self.assertTrue(inbox.receive(source,dest,True).startswith('Дубль'))
                self.assertTrue(source.exists())
                folder=top/'Example'
                folder.mkdir()
                (folder/'notes.txt').write_text('guide')
                (folder/source.name).write_bytes(source.read_bytes())
                inbox.receive(folder,dest,True)
                self.assertFalse(folder.exists())
                self.assertEqual(next(dest.rglob('notes.txt')).read_text(),'guide')
                folder.mkdir()
                (folder/'Example Hoodie v1.3.unitypackage').write_bytes(source.read_bytes()+b'\0')
                self.assertIn('v1.3',inbox.receive(folder,dest))
                self.assertTrue(folder.exists())
                self.assertEqual(next(dest.rglob('notes.txt')).read_text(),'guide')
                archive=top/'Example.zip'
                with zipfile.ZipFile(archive,'w') as z:z.writestr('ProjectSettings/ProjectVersion.txt','test')
                with self.assertRaises(ValueError):inbox.receive(archive,dest)
                with zipfile.ZipFile(archive,'w') as z:z.writestr('Guide.txt','test')
                self.assertIn('Example.zip',inbox.receive(archive,dest,True))
                self.assertFalse(archive.exists())
                with self.assertRaises(ValueError):inbox.receive(self.root,dest)
    def test_inbox_sort_and_conflicts(self):
        import inbox
        with tempfile.TemporaryDirectory(dir='.scratch') as folder:
            dest=Path(folder).resolve()
            package=dest/'Nardoragon Jacket.unitypackage'
            package.write_bytes(self.pack.read_bytes())
            result=inbox.organize(dest)
            self.assertEqual(len(result['moved']),1)
            original=dest/result['moved'][0]
            self.assertEqual(original.parent.name,'02 - Clothing')
            package.write_bytes(self.pack.read_bytes())
            self.assertIn(package.name,inbox.organize(dest)['warnings'])
            self.assertTrue(package.exists())
            package.write_bytes(self.pack.read_bytes()+b'\0')
            self.assertEqual(len(inbox.organize(dest)['moved']),1)
            self.assertEqual(original.read_bytes(),self.pack.read_bytes())
            package.write_bytes(b'broken')
            self.assertIn(package.name,inbox.organize(dest)['warnings'])
            self.assertTrue(package.exists())
            package.write_bytes(b'Kaydara FBX Binary  \x00\x1a\x00'+bytes(120))
            self.assertTrue(inbox.organize(dest)['moved'][0].endswith('.fbx'))
    def test_dependency_walk_and_objects(self):
        import snapshot,version_diff as v,zipfile
        self.commit('add')
        self.f.write_text('--- !u!1 &8\nGameObject:\n  m_Name: Demo\n  m_IsActive: 1\n--- !u!4 &9\nTransform:\n  m_GameObject: {fileID: 8}\n  m_LocalPosition: {x: 1}\n  link: {guid: '+'b'*32+'}\n')
        for n,k,child in [('B.mat','b','c'),('C.asset','c','a'),('D.asset','d','e')]:
            path=self.root/'Assets'/n
            path.write_text('guid: '+child*32+'\n')
            Path(str(path)+'.meta').write_text('guid: '+k*32+'\n')
        backup=self.root/'saved-1.zip';snapshot.capture(self.root,backup,1,True)
        n=self.f.relative_to(self.root).as_posix()
        result=v.run(self.root,backup,None,dict(op='deps',names=[n]))
        self.assertEqual(result['files'],{'Assets/B.mat':n,'Assets/C.asset':'Assets/B.mat'})
        self.assertEqual(result['unknown'],[])
        self.assertEqual(result['changed'],[])
        (self.root/'Assets/C.asset').write_bytes(b'changed')
        self.assertEqual(v.run(self.root,backup,None,dict(op='deps',names=[n]))['changed'],['Assets/C.asset'])
        self.assertIn('e'*32,v.run(self.root,backup,None,dict(op='deps',names=['Assets/D.asset']))['sources'])
        self.f.write_text(self.f.read_text().replace('m_IsActive: 1','m_IsActive: 0').replace('x: 1','x: 2'))
        summary='\n'.join(v.run(self.root,backup,None,dict(op='objects',name=n)))
        self.assertIn('Demo · Transform',summary)
        self.assertIn('m_IsActive   1 → 0',summary)
        self.assertIn('m_LocalPosition',summary)
        with zipfile.ZipFile(backup) as z:self.assertIsNone(z.testzip())
    def test_cache_and_full_verification(self):
        import snapshot,version_diff as v,os
        f=self.root/'Assets/data.txt'
        f.write_bytes(b'0'*500000)
        backup=self.root/'saved-1.zip'
        snapshot.capture(self.root,backup,1,True)
        self.assertLess(backup.stat().st_size,50000)
        self.assertEqual(v.run(self.root,backup,None,dict(op='list')),[])
        f.write_bytes(b'1'*400000)
        self.assertEqual(v.run(self.root,backup,None,dict(op='list'))[0][1],'change')
        stamp=f.stat().st_mtime_ns
        f.write_bytes(b'2'*400000);os.utime(f,ns=(stamp,stamp))
        self.assertNotEqual(v.live(self.root),v.live(self.root,True))
    def test_incremental_versions(self):
        import versions,version_diff as v,zipfile,os
        root=self.root
        self.commit('add')
        (root/'Assets/unchanged.data').write_bytes(os.urandom(2**20))
        archive=lambda n:root/f'project-{n}.zip'
        base=archive(1)
        versions.save(root,base,1,None)
        self.assertTrue(versions.save(root,archive(2),2,base)['unchanged'])
        self.assertFalse(archive(2).exists())
        self.f.write_bytes(b'changed')
        item=root/'Packages/added.json';item.write_bytes(b'new')
        result=versions.save(root,archive(2),2,base,reason="scheduled")
        self.assertEqual(result["reason"],"scheduled")
        second=root/'project-2~1.delta'
        self.assertEqual(result['changed'],2)
        self.assertLess(second.stat().st_size,2048)
        self.assertEqual(len(v.run(root,base,second,dict(op='list'))),2)
        self.assertEqual(v.run(root,second,None,dict(op='list')),[])
        self.assertTrue(versions.save(root,archive(3),3,second)['unchanged'])
        self.f.unlink();Path(str(self.f)+'.meta').unlink()
        versions.save(root,archive(3),3,second)
        third=root/'project-3~1.delta'
        self.assertEqual(versions.base_of(third),base)
        dest=root/'restored';dest.mkdir()
        versions.extract(second,dest)
        self.assertEqual((dest/self.f.relative_to(root)).read_bytes(),b'changed')
        second.rename(root/'detached')
        other=root/'independent';other.mkdir()
        versions.extract(third,other)
        self.assertFalse((other/self.f.relative_to(root)).exists())
        self.assertEqual((other/'Packages/added.json').read_bytes(),b'new')
        self.assertEqual(v.live(root,True),v.live(other,True))
        with zipfile.ZipFile(base,'a') as z:z.writestr('Assets/foreign','changed')
        with self.assertRaises(ValueError):v.run(root,third,None,dict(op='list'))
    def test_diff_restore(self):
        import version_diff as v,snapshot,zipfile
        self.commit('add')
        first=self.root/'test-1.zip';second=self.root/'test-2.zip'
        snapshot.capture(self.root,first,1,True)
        self.f.write_bytes(b'changed')
        other=self.root/'Packages/keep.txt';other.write_bytes(b'unrelated')
        snapshot.capture(self.root,second,2,False)
        def run(op,**data):return v.run(self.root,first,second,dict(op=op,**data),self.root/'test-3.zip',3)
        rows=run('list')
        self.assertEqual([x[1] for x in rows],['change','add'])
        self.assertEqual(rows,v.run(self.root,first,None,dict(op='list')))
        name=rows[0][0]
        self.assertIn('+changed',run('text',name=name))
        args=dict(names=[name])
        token=run('plan',**args)['token']
        self.f.write_bytes(b'newer')
        with self.assertRaises(ValueError):run('apply',token=token,**args)
        token=run('plan',**args)['token']
        lock=self.root/'Temp/UnityLockfile';lock.touch()
        with self.assertRaises(ValueError):run('apply',token=token,**args)
        lock.unlink()
        self.assertEqual(run('apply',token=token,**args)['reason'],'partial')
        self.assertEqual(self.f.read_bytes(),b'example')
        self.assertEqual(other.read_bytes(),b'unrelated')
        with zipfile.ZipFile(self.root/'test-3.zip') as archive:self.assertEqual(archive.read(name),b'newer')
    def test_diff_missing_folder(self):
        import version_diff as v,snapshot
        self.commit('add')
        meta=Path(str(self.f.parent)+'.meta')
        meta.write_bytes(b'guid: '+b'b'*32)
        first=self.root/'test-1.zip'
        snapshot.capture(self.root,first,1,True)
        self.f.parent.rename(self.root/'moved');meta.rename(self.root/'moved.meta')
        args=dict(names=[self.f.relative_to(self.root).as_posix()])
        plan=v.run(self.root,first,None,dict(op='plan',**args))
        self.assertEqual(len(plan['folders']),1)
        v.run(self.root,first,None,dict(op='apply',token=plan['token'],**args),self.root/'test-2.zip',2)
        self.assertEqual(self.f.read_bytes(),b'example')
        self.assertEqual(meta.read_bytes(),b'guid: '+b'b'*32)
    def test_diff_guards(self):
        import version_diff as v,snapshot
        first=self.root/'test-1.zip'
        snapshot.capture(self.root,first,1,True)
        self.commit('add')
        ref=self.root/'Assets/Other.unity';ref.write_bytes(b'guid: '+b'a'*32)
        name=self.f.relative_to(self.root).as_posix()
        def review(n,allow=False):return v.run(self.root,first,None,dict(op='plan',names=[n],allow=allow))
        for n in ('Assets/../test-1.zip','C:/outside','Assets/CON','Assets/escape:stream'):
            with self.assertRaises(ValueError):review(n,True)
        with self.assertRaises(ValueError):review(name)
        self.assertEqual(review(name,True)['blocked'],['Assets/Other.unity'])
        ref.write_bytes(b'')
        plan=review(name,True)
        self.assertEqual(len(plan['jobs']),2)
        with patch.object(v,'closed',side_effect=[None,None,ValueError('race')]):
            with self.assertRaises(ValueError):v.run(self.root,first,None,dict(op='apply',names=[name],allow=True,token=plan['token']),self.root/'test-2.zip',2)
        self.assertTrue(self.f.exists() and Path(str(self.f)+'.meta').exists())
    def test_project_browser(self):
        import project_tools as pt
        self.commit('add')
        name=self.f.relative_to(self.root).as_posix()
        (self.root/'Assets/Copy.txt').write_bytes(self.f.read_bytes())
        self.assertIn(name,pt.duplicates(self.root)[0]['files'])
        self.assertFalse(pt.other_refs(self.root,['a'*32]))
        data=self.root/'Assets/Settings.asset'
        data.write_bytes(b' '*(262144-10)+b'guid: '+b'a'*32)
        self.assertEqual(pt.other_refs(self.root,['a'*32]),['a'*32])
        data.write_bytes(b'')
        scene=self.root/'Assets/Probe.unity'
        scene.write_text('guid: '+'a'*32)
        self.assertTrue(pt.links(self.root,name)['incoming'])
        self.assertTrue(pt.single(self.root,name)['blocked'])
        scene.write_text('')
        plan=pt.single(self.root,name)
        log=pt.single(self.root,name,plan['token'])
        self.assertFalse(self.f.exists())
        self.undo(log)
        self.assertEqual(self.f.read_bytes(),b'example')
        self.assertTrue(Path(str(self.f)+'.meta').exists())

    def test_project_creation(self):
        import project_tools as pt
        self.commit('add')
        req=dict(category='Rexouium',name='Тест')
        with patch.object(pt,'LIB',self.root/'sandbox'):
            target=Path(pt.create(req,self.root)['path'])
            self.assertEqual((target/self.f.relative_to(self.root)).read_bytes(),b'example')
            self.assertFalse((target/'journal').exists())
            with self.assertRaises(ValueError): pt.create(req,self.root)
            with self.assertRaises(ValueError): pt.create(dict(req,name='..'),self.root)

    def test_reimport_preview_does_not_modify_or_invalidate_plan(self):
        self.commit('add')
        self.f.write_bytes(b'local')
        plan=self.runop('replace')
        row=plan['rows'][0]
        self.assertEqual((row['oldBytes'],row['newBytes'],row['line'],row['beforeLine'],row['afterLine']),(5,7,1,'local','example'))
        self.assertEqual(self.f.read_bytes(),b'local')
        self.f.write_bytes(b'newer')
        with self.assertRaises(ValueError):self.runop('replace',plan['token'])
        self.commit('replace')
        self.assertEqual(self.runop('replace')['rows'][0]['status'],'same')

    def test_roundtrip(self):
        self.commit('add');self.assertEqual(self.f.read_bytes(),b'example')
        self.assertEqual(self.runop('add')['rows'][0]['status'],'same')
        self.f.write_bytes(b'local')
        self.assertEqual(self.runop('remove')['rows'][0]['status'],'changed')
        log=self.commit('replace')
        self.assertEqual((Path(log['log'])/('a'*32+'asset')).read_bytes(),b'local')
        ref=self.root/'Assets/Demo.unity';ref.write_bytes(b'guid: '+b'a'*32)
        self.assertTrue(self.runop('remove')['blocked'])
        with self.assertRaises(ValueError):self.commit('remove')
        ref.unlink();log=self.commit('remove')
        self.assertFalse(self.f.exists())
        self.assertEqual((Path(log['log'])/('a'*32+'asset')).read_bytes(),b'example')
    def test_stale(self):
        plan=self.runop('add');self.f.parent.mkdir();self.f.write_bytes(b'changed')
        with self.assertRaises(ValueError):self.runop('add',plan['token'])
        self.assertEqual(self.f.read_bytes(),b'changed')
    def test_unsafe(self):
        for path in ('Assets/../ProjectSettings/bad','Packages/bad','Assets/C:/bad','Assets/dir\\bad'):
            self.package(path)
            with self.assertRaises(ValueError):self.runop('add')
    def test_lock(self):
        self.commit('add')
        (self.root/'Temp').mkdir(exist_ok=True);(self.root/'Temp/UnityLockfile').touch()
        with patch.object(t.editor,'inspect',side_effect=ValueError("offline")):
            with self.assertRaises(ValueError):self.commit('remove')
        self.assertTrue(self.f.exists())
    def undo(self,log):
        ident=log['id']
        return t.undo(self.root,ident,t.undo(self.root,ident)['token'])
    def test_history(self):
        added=self.commit('add')
        undone=self.undo(added);self.assertFalse(self.f.exists())
        self.undo(undone);self.assertEqual(self.f.read_bytes(),b'example')
        removed=self.commit('remove')
        self.undo(removed);self.assertEqual(self.f.read_bytes(),b'example')
        self.f.write_bytes(b'local')
        self.undo(self.commit('replace'));self.assertEqual(self.f.read_bytes(),b'local')
    def test_reference(self):
        log=self.commit('add')
        (self.root/'Assets/Avatar.unity').write_bytes(b'header\nm_SourcePrefab: {guid: '+b'a'*32+b'}')
        plan=t.undo(self.root,log['id'])
        self.assertTrue(plan['blocked'])
        self.assertEqual(plan['rows'][0]['refs'],[dict(path='Assets/Avatar.unity',field='m_SourcePrefab',line=2)])
        with self.assertRaises(ValueError):self.undo(log)
    def test_changed_undo(self):
        log=self.commit('add');self.f.write_bytes(b'changed')
        with self.assertRaises(ValueError):self.undo(log)
        self.assertEqual(self.f.read_bytes(),b'changed')
    def test_live(self):
        self.commit('add')
        (self.root/'Temp/UnityLockfile').touch()
        def fake(root,stage):
            for i,line in enumerate((stage/'moves.tsv').read_text('utf8').splitlines()):
                dest,before,after,kind=line.split('\t')
                if before!='-':Path(dest).rename(stage/f'old{i}')
                if after!='-':(stage/f'new{i}').rename(dest)
            (stage/'committed').touch()
        with patch.object(t.editor,'inspect',return_value=[['Assets/Проверка [test]/A.prefab','Dirty.unity']]):
            self.assertTrue(self.runop('remove')['blocked'])
        with patch.object(t.editor,'inspect',return_value=[]),patch.object(t.editor,'commit',side_effect=fake):
            self.f.write_bytes(b'local')
            self.commit('replace')
            self.assertEqual(self.f.read_bytes(),b'example')
            log=self.commit('remove')
            self.assertFalse(self.f.exists())
            self.undo(log);self.assertEqual(self.f.read_bytes(),b'example')
    def test_bundle(self):
        self.commit('add')
        self.f.write_bytes(b'local edits')
        b=self.f.with_name('Controller.controller')
        meta=Path(str(b)+'.meta')
        b.write_bytes(b'm_Motion: {guid: '+b'a'*32+b'}')
        meta.write_bytes(b'guid: '+b'b'*32+b'\n')
        with tarfile.open(self.pack,'w:gz') as f:
            for k,x in [('a',self.f),('b',b)]:
                for kind,data in [('asset',b'old'),('asset.meta',Path(str(x)+'.meta').read_bytes()),('pathname',x.relative_to(self.root).as_posix().encode())]:
                    info=tarfile.TarInfo(k*32+'/'+kind);info.size=len(data);f.addfile(info,io.BytesIO(data))
        plan=self.runop('bundle')
        self.assertEqual(plan['internal'],1)
        self.assertEqual([x['status'] for x in plan['rows']],['remove','remove'])
        scene=self.root/'Assets/Avatar.unity'
        scene.write_bytes(b'm_Controller: {guid: '+b'b'*32+b'}')
        with self.assertRaises(ValueError):self.runop('bundle',plan['token'])
        self.assertEqual([x['status'] for x in self.runop('bundle')['rows']],['shared','shared'])
        forced=self.runop('purge')
        self.assertEqual(forced['impact'],['Assets/Avatar.unity'])
        self.assertTrue(forced['rows'][1]['risk'])
        log=self.commit('purge')
        self.assertFalse(self.f.exists() or b.exists())
        self.undo(log);self.assertEqual(self.f.read_bytes(),b'local edits')
        self.assertTrue(b.exists())
    def test_no_launch(self):
        with patch('builtins.open',side_effect=FileNotFoundError) as attempt,patch('subprocess.Popen') as launch:
            with self.assertRaises(ValueError):t.editor.connected(self.root,'return null;',1)
            launch.assert_not_called()
            self.assertTrue(attempt.call_args.args[0].startswith(r'\\.\pipe\unicli-'))
    def test_pipe_protocol(self):
        import json,struct
        payload=json.dumps(dict(success=True,data=json.dumps(dict(result='checked')))).encode()
        class Pipe:
            read=io.BytesIO(b'UCLI\x01\x00\x01'+struct.pack('<I',len(payload))+payload).read
            write=io.BytesIO().write
        self.assertTrue(t.editor.exchange(Pipe(),{'command':'Eval'})['success'])
    def test_existing_folder_guid(self):
        target=self.root/'Assets/Moved'
        target.mkdir()
        Path(str(target)+'.meta').write_bytes(b'guid: '+b'b'*32+b'\nfolderAsset: yes\n')
        with tarfile.open(self.pack,'w:gz') as f:
            for guid,entries in [('b',{'pathname':b'Assets/Original','asset.meta':b'guid: '+b'b'*32+b'\nfolderAsset: yes\n'}),('a',{'pathname':b'Assets/Original/A.prefab','asset':b'asset','asset.meta':b'guid: '+b'a'*32+b'\n'})]:
                for k,raw in entries.items():
                    info=tarfile.TarInfo(guid*32+'/'+k);info.size=len(raw);f.addfile(info,io.BytesIO(raw))
        self.commit('add')
        self.assertTrue((target/'A.prefab').is_file())
        self.assertFalse((self.root/'Assets/Original').exists())
        local=target/'New.mat'
        local.write_bytes(b'm_Texture: {guid: '+b'a'*32+b'}')
        Path(str(local)+'.meta').write_bytes(b'guid: '+b'c'*32+b'\n')
        unrelated=target/'Other.mat'
        unrelated.write_bytes(b'other')
        Path(str(unrelated)+'.meta').write_bytes(b'guid: '+b'd'*32+b'\n')
        self.assertEqual(self.runop('extended')['rows'][-1]['path'],'Assets/Moved/New.mat')
        log=self.commit('extended')
        self.assertFalse(local.exists());self.assertTrue(unrelated.exists())
        self.undo(log);self.assertTrue(local.exists())
if __name__=='__main__':unittest.main()
