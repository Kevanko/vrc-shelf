"""Regression tests for local library setup, shortcuts, protected moves and external drops."""
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

sys.path.insert(0,str(Path(__file__).resolve().parent))
import setup_library
import layout
import library
import inbox


class LayoutTests(unittest.TestCase):
    def setUp(self):
        tmp=tempfile.TemporaryDirectory(dir=".scratch")
        self.addCleanup(tmp.cleanup)
        base=Path(tmp.name).resolve()
        self.base=base
        root=self.root=base/"Папка [Demo]"
        root.mkdir()
        managed=self.managed=root/"VRC Shelf"
        config=patch.object(setup_library,"CONFIG",base/"config")
        config.start()
        self.addCleanup(config.stop)
        self.cache=setup_library.prepare(root)[1]
        for module, key, value in [(layout,"ROOT",root),(layout,"HOME",self.cache),
                (layout,"MANAGED",managed),(library,"ROOT",root)]:
            obj=patch.object(module,key,value)
            obj.start()
            self.addCleanup(obj.stop)
        project=self.project=root/"old"/"Nardoragon Demo"
        (project/"Assets").mkdir(parents=True)
        (project/"ProjectSettings").mkdir()
        (project/"ProjectSettings/ProjectVersion.txt").write_text("test")
        self.pack=root/"Example.unitypackage"
        self.pack.write_bytes(b"fixture")
        index={"info":{"projects":[{"path":str(project)}]}}
        (self.cache/"index.json").write_text(json.dumps(index)[:-1]+',"items":[\n]}',encoding="utf8")
        layout.save(self.cache/"catalog.json",{str(self.pack):{"sha":library.sha(self.pack),"category":"02 - Clothing"}})

    def test_split_avatar_kit_and_sidecars(self):
        import kit
        folder=self.base/"Awa"
        folder.mkdir()
        package=folder/"awa_release_v1_0.zip"
        with zipfile.ZipFile(package,'w') as archive:archive.writestr("asset.7z",b"fixture")
        stream=bytearray(package.read_bytes())
        offset=stream.rindex(b"PK\x05\x06")+4
        stream[offset]=2
        package.write_bytes(stream)
        package.with_suffix('.z02').write_bytes(b"fixture")
        (folder/"body.spp").touch()
        (folder/"guide.mp4").touch()
        files=kit.files(package)
        self.assertIn("awa_release_v1_0.z01",next(x["warning"] for x in files if x["warning"]))
        self.assertEqual(len(files),4)
        self.assertEqual(inbox.folder_info(folder)[1]["title"],"Awa")
        self.assertEqual(inbox.folder_info(folder)[1]["version"],"1.0")
        package.with_suffix(".z01").touch()
        self.assertFalse(any(x["warning"] for x in kit.files(package)))

    def test_switch_history_and_conflicting_cloud_files(self):
        import vault,sources
        target=self.base/"disk"
        target.mkdir()
        back=self.base/"old-backups"
        back.mkdir()
        (back/"demo.zip").write_bytes(b"fixture")
        (back/"demo.delta").write_bytes(b"change")
        cloud=self.base/"cloud"
        cloud.mkdir()
        with patch.multiple(vault,ROOT=self.root,BACK=back,HOME=self.cache,CFG=self.cache/"mounted.json",PLAN=self.cache/"test-plan.json"),patch.multiple(sources,ROOT=self.root,HOME=self.cache,PATH=self.cache/"sources.json"):
            vault.save(vault.CFG,dict(root=str(cloud),auto=False))
            self.assertEqual(vault.run("vault-tick"),0)
            self.assertEqual(vault.sync(),2)
            self.assertEqual(vault.sync(),0)
            self.assertTrue(vault.browse("browse","")["rows"][0]["folder"])
            (cloud/"VRC Shelf/Backups/demo.zip").write_bytes(b"conflict")
            with self.assertRaises(ValueError):vault.sync()
            plan=vault.plan(target)
            self.pack.write_bytes(b"changed")
            with self.assertRaises(ValueError):vault.switch(plan["id"])
            self.assertFalse(any(target.iterdir()))
            vault.switch(vault.plan(target)["id"])
            self.assertEqual((target/"VRC Shelf/Backups/demo.delta").read_bytes(),b"change")
            self.assertEqual((target/self.pack.name).read_bytes(),b"changed")
            self.assertTrue(self.pack.exists())
            _,home=setup_library.prepare(target)
            self.assertEqual(vault.load(home/"origins.json")[str(target/self.project.relative_to(self.root))],str(self.project))

    def test_volume_search_and_archives(self):
        import diskscan,welcome
        volume=Path(self.root.anchor)
        self.assertEqual(welcome.destination(volume),volume/"VRC Library")
        self.assertEqual(welcome.destination(self.root),self.root)
        pack=self.root/"VRC Shelf Demo"/"demo.zip"
        pack.parent.mkdir()
        with zipfile.ZipFile(pack,"w") as archive:archive.writestr("kit/Demo.UnityPackage",b"fixture")
        (self.root/"broken.zip").write_bytes(b"bad")
        (self.managed/"Assets/excluded.unitypackage").touch()
        events=[]
        paths,errors=diskscan.scan(self.root,[],emit=events.append)
        self.assertEqual(errors,0)
        self.assertEqual(events,paths)
        self.assertEqual(set(paths),{pack,self.pack,self.project})

    def test_discovered_items_only(self):
        import diskscan, sources, drives
        disk=self.base/"Disk"
        project=disk/"Example"
        (project/"Assets").mkdir(parents=True)
        (project/"ProjectSettings").mkdir()
        (project/"ProjectSettings/ProjectVersion.txt").write_text("test")
        (project/"Assets/nested.unitypackage").touch()
        (disk/"Temp").mkdir()
        (disk/"Temp/cache.unitypackage").touch()
        package=disk/"Kits"/"Asset.unitypackage"
        package.parent.mkdir()
        package.write_bytes(b"fixture")
        (disk/"ignore.zip").touch()
        paths,errors=diskscan.scan(self.base,[self.root,self.cache])
        self.assertEqual(errors,0)
        self.assertEqual(set(paths),{project,package})
        self.assertIsNone(diskscan.scan(disk,[],lambda *_:False))
        with patch.multiple(sources,ROOT=self.root,HOME=self.cache,PATH=self.cache/"sources.json"),patch.multiple(drives,ROOT=self.root,MANAGED=self.managed,HOME=self.cache):
            layout.save(self.cache/"discovery.json",list(map(str,paths)))
            self.assertIn(package,list(library.candidates()))
            index={"info":{"projects":[{"path":str(project)}]}}
            (self.cache/"index.json").write_text(json.dumps(index)[:-1]+',"items":[\n]}',encoding="utf8")
            layout.save(self.cache/"catalog.json",{str(package):{"sha":library.sha(package),"category":"Other"}})
            self.assertEqual(layout.run("external")["links"],2)
            self.assertEqual(layout.run("external")["links"],0)
            self.assertTrue(package.exists() and project.exists())
            exists=Path.exists
            with patch.object(Path,"exists",lambda p: p!=Path.cwd()/".git" and exists(p)):
                self.check_merge(drives,self.root)
            self.assertTrue((disk/"ignore.zip").exists())
            self.assertEqual(sources.discoveries(),[])

    def test_merge(self):
        import drives,sources
        target=self.base/"disk"
        target.mkdir()
        with patch.multiple(drives,ROOT=self.root,MANAGED=self.managed,HOME=self.cache),patch.multiple(sources,ROOT=self.root,HOME=self.cache,PATH=self.cache/"sources.json"):
            # Test fixtures live within the source checkout. Ignore only its outer Git marker.
            exists=Path.exists
            outer=Path.cwd()/".git"
            with patch.object(Path,"exists",lambda p: p!=outer and exists(p)):
                self.check_merge(drives,target)

    def check_merge(self,drives,target):
            plan=drives.preview(target)
            self.assertEqual(len(plan["items"]),2)
            self.assertEqual(drives.apply(),2)
            for row in plan["items"]:
                self.assertTrue(Path(row["dst"]).exists())
                self.assertFalse(Path(row["src"]).exists())

    def test_verified_cross_volume_copy_and_conflict(self):
        import drives
        target=self.base/"out"/"Sample"
        asset=self.project/"Assets/file.txt"
        asset.write_bytes(b"demo")
        before=drives.inventory(self.project)
        asset.write_bytes(b"changed")
        with self.assertRaises(ValueError):
            drives.transfer(self.project,target,before,True)
        self.assertTrue(asset.exists())
        drives.transfer(self.project,target,drives.inventory(self.project),True)
        self.assertFalse(self.project.exists())
        self.assertEqual((target/"Assets/file.txt").read_bytes(),b"changed")
        with self.assertRaises(ValueError):
            drives.transfer(self.pack,target,drives.inventory(self.pack),True)
        self.assertTrue(self.pack.exists())

    def test_external_only_links_and_detach(self):
        import sources
        external=self.base/"Other drive"
        external.mkdir()
        pkg=external/"Test.unitypackage"
        pkg.write_bytes(b"external")
        project=external/"Sample"
        (project/"ProjectSettings").mkdir(parents=True)
        (project/"ProjectSettings/ProjectVersion.txt").touch()
        (project/"Assets").mkdir()
        layout.save(self.cache/"catalog.json",{str(pkg):dict(category="03 - Hair",sha=library.sha(pkg))})
        data={"info":{"projects":[{"path":str(project)}]}}
        (self.cache/"index.json").write_text(json.dumps(data)[:-1]+',"items":[\n]}',encoding="utf8")
        with patch.multiple(sources,ROOT=self.root,HOME=self.cache,PATH=self.cache/"sources.json"):
            sources.add(external)
            with self.assertRaises(ValueError):
                sources.add(project)
            self.assertIn(pkg,list(library.candidates()))
            self.assertEqual(layout.run("layout")["moves"],[])
            self.assertEqual(layout.run("external")["links"],2)
            self.assertEqual(layout.run("relocate")["moved"],0)
            sources.detach(sources.identifier(external))
            self.assertFalse(list(self.managed.rglob("*.lnk")))
            self.assertEqual(pkg.read_bytes(),b"external")
            self.assertTrue(project.is_dir())
            self.assertNotIn(pkg,list(library.candidates()))

    def test_links_then_move(self):
        self.assertEqual(len(layout.run("layout")["moves"]),2)
        self.assertEqual(layout.run("links")["links"],2)
        self.assertEqual(layout.run("links")["links"],0)
        self.assertTrue(self.pack.exists() and self.project.exists())
        self.assertEqual(layout.run("relocate")["moved"],2)
        self.assertTrue((self.managed/"Projects/01 - Аватары/Nardoragon"/self.project.name).is_dir())
        self.assertEqual((self.managed/"Assets/Common/02 - Clothing"/self.pack.name).read_bytes(),b"fixture")
        self.assertFalse(list(self.managed.rglob("*.lnk")))

    def test_project_protection(self):
        layout.run("layout")
        (self.project/"Temp").mkdir()
        lock=self.project/"Temp/UnityLockfile"
        lock.touch()
        with self.assertRaises(ValueError):
            layout.run("relocate")
        lock.unlink()
        (self.managed/"Backups"/(self.project.name+"-1.zip")).touch()
        self.assertEqual(len(layout.run("layout")["moves"]),1)
        self.assertTrue(self.project.is_dir())
        with self.assertRaises(ValueError):
            setup_library.prepare(self.project)

    def test_external_copy_and_exclusions(self):
        source=self.base/"outfit.zip"
        with zipfile.ZipFile(source,"w") as archive:
            archive.writestr("Guide.txt","test")
        dest=self.managed/"Assets"
        (self.managed/"Backups/old.zip").touch()
        (self.project/"Assets/in-project.unitypackage").touch()
        self.assertIn("Добавлено",inbox.receive(source,dest))
        self.assertIn("Дубль",inbox.receive(source,dest))
        self.assertTrue(source.exists())
        self.assertEqual({p.name for p in library.candidates()},{self.pack.name,source.name})

    def test_rescan_does_not_consume_user_import_or_replace_existing(self):
        (self.root/"Import").mkdir()
        original=self.root/"Import/Existing.unitypackage"
        original.touch()
        setup_library.prepare(self.root)
        self.assertIn(original,list(library.candidates()))
        existing=self.managed/"Assets/Common/02 - Clothing"/self.pack.name
        existing.parent.mkdir(parents=True)
        existing.write_bytes(b"existing")
        self.assertEqual(len(layout.run("layout")["moves"]),1)
        layout.run("relocate")
        self.assertTrue(self.pack.exists())
        self.assertEqual(existing.read_bytes(),b"existing")


if __name__=="__main__":
    unittest.main()
