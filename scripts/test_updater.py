"""Updater trust boundary and non-blocking startup regression tests."""
import hashlib
from io import BytesIO
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parent))
import updater


class UpdateTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory(dir=".scratch")
        self.addCleanup(work.cleanup)
        self.root = Path(work.name).resolve()
        name = "VRC-Shelf-Setup-1.10.0.exe"
        self.data = dict(tag_name="v1.10.0",draft=False,prerelease=False,assets=[dict(
            name=name,size=4,digest="sha256:"+hashlib.sha256(b"demo").hexdigest(),
            browser_download_url=f"https://github.com/{updater.REPO}/releases/download/v1.10.0/{name}")])

    def test_only_newer_matching_stable_release(self):
        self.assertIsNotNone(updater.select(self.data,"1.9.9",True))
        self.assertIsNone(updater.select(self.data,"1.9.9",False))
        self.assertIsNone(updater.select(self.data,"1.10.0",True))
        self.assertIsNone(updater.select(self.data,"2.0.0",True))
        self.assertIsNone(updater.select(dict(self.data,prerelease=True),"1.0.0",True))
        for key in ("digest","name","browser_download_url"):
            with patch.dict(self.data["assets"][0],{key:"fake"}):
                self.assertIsNone(updater.select(self.data,"1.0.0",True))

    def test_invalid_upload_never_replaces_verified_file(self):
        release=updater.select(self.data,"1.0.0",True)
        with patch.object(updater,"request",return_value=BytesIO(b"demo")):
            target=updater.download(self.root,release)
        for payload in (b"bad", b"nope", b"oversized"):
            with patch.object(updater,"request",return_value=BytesIO(payload)), self.assertRaises(ValueError):
                updater.download(self.root,release)
        self.assertEqual(target.read_bytes(),b"demo")

    def test_startup_is_rate_limited_and_detached(self):
        with patch.dict(updater.os.environ,{"CI":""}),patch.object(updater.subprocess,"Popen") as start:
            updater.schedule(self.root,"1.2.0")
            updater.schedule(self.root,"1.2.0")
            start.assert_called_once()
            self.assertEqual(start.call_args.kwargs["stdout"],updater.subprocess.DEVNULL)
