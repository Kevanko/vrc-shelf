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
