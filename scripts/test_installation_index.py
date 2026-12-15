"""Installation coverage checks on temporary package and project files only."""
from pathlib import Path
import tempfile, sys, unittest, tarfile, io
from unittest.mock import patch
sys.path.insert(0,str(Path(__file__).resolve().parent))
import installation_index as scan


class Coverage(unittest.TestCase):
    def setUp(self):
        tmp=tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root=Path(tmp.name).resolve()
        self.assets=self.root/"Assets"
        self.assets.mkdir()
        cache=patch.object(scan,"CACHE",self.root)
        cache.start()
        self.addCleanup(cache.stop)

    def test_move_orphan_duplicate_and_refresh(self):
        a,b="a"*32,"b"*32
        f=self.assets/"moved.mat"
        f.write_bytes(b"content")
        meta=self.assets/"moved.mat.meta"
        meta.write_text("guid: "+a)
        self.assertEqual(scan.project(self.root),({a},set()))
        meta.write_text("guid: "+b+"\n")
        self.assertEqual(scan.project(self.root),({b},set()))
        (self.assets/"second.mat.meta").write_text("guid: "+b)
        self.assertEqual(scan.project(self.root),({b},set()))
        (self.assets/"second.mat").touch()
        self.assertEqual(scan.project(self.root),(set(),{b}))

    def test_counts(self):
        self.assertEqual(scan.compare(["a","b"],{"a":[0,1,2],"b":[0]},{"b":[2]}),
                         {0:[2,0,0],1:[1,1,0],2:[1,0,1]})

    def test_folder_is_not_an_asset(self):
        path=self.root/"demo.unitypackage"
        with tarfile.open(path,"w:gz") as archive:
            for guid in ["b"*32,"a"*32]:
                for kind,data in [("pathname",b"Assets/Moved"),("asset.meta",b"guid: "+guid.encode()),("asset",b"contents")]:
                    if guid.startswith("a") and kind=="asset":continue
                    entry=tarfile.TarInfo(guid+"/"+kind)
                    entry.size=len(data)
                    archive.addfile(entry,io.BytesIO(data))
        record=dict(size=path.stat().st_size,mtime=int(path.stat().st_mtime))
        for _ in range(2):
            self.assertEqual(scan.manifest(path,"d"*64,record),{"b"*32:"Assets/Moved"})


if __name__=="__main__":
    unittest.main()
