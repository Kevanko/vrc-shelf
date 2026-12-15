"""Build a dependency-based, architecture-independent Debian desktop package."""
from pathlib import Path
import io
import tarfile
import time

ROOT=Path(__file__).resolve().parents[1]
APP="usr/lib/vrc-shelf/"
control=b"""Package: vrc-shelf
Version: 0.17.0
Architecture: all
Maintainer: VRC Shelf <vrc-shelf@users.noreply.github.com>
Section: utils
Priority: optional
Depends: python3 (>= 3.11), python3-pyqt6, python3-pil, xdg-utils, 7zip | p7zip-full
Description: VRC Shelf desktop library for Unity and VRChat
 Local indexing, file imports, project shortcuts and verified backups.
"""
launcher=b"#!/bin/sh\nexec /usr/bin/python3 -I -B /usr/lib/vrc-shelf/linux_app.py\n"
desktop=b"""[Desktop Entry]
Type=Application
Name=VRC Shelf
Comment=Project and asset library
Exec=/usr/bin/vrc-shelf
Icon=vrc-shelf
Categories=Utility;Graphics;
Terminal=false
"""
members={"usr/bin/vrc-shelf":launcher,"usr/share/applications/vrc-shelf.desktop":desktop,
         "usr/share/icons/hicolor/256x256/apps/vrc-shelf.png":(ROOT/"src/logo.png").read_bytes(),
         APP+"linux_app.py":(ROOT/"packaging/linux_app.py").read_bytes()}
for module in "setup_library media library products reviewed layout evidence drives sources installation_index inbox intake snapshot".split():
    members[APP+module+".py"]=(ROOT/"scripts"/(module+".py")).read_bytes()


def archive(files):
    stream=io.BytesIO()
    with tarfile.open(fileobj=stream,mode="w:xz",format=tarfile.GNU_FORMAT) as tar:
        for name,data in files.items():
            entry=tarfile.TarInfo("./"+name)
            entry.mode=0o755 if name=="usr/bin/vrc-shelf" else 0o644
            entry.size=len(data)
            entry.uname=entry.gname="root"
            tar.addfile(entry,io.BytesIO(data))
    with tarfile.open(fileobj=io.BytesIO(stream.getvalue()),mode="r:xz") as tar:
        assert all(tar.extractfile("./"+k).read()==v for k,v in files.items())
    return stream.getvalue()


if __name__=="__main__":
    (ROOT/"outputs").mkdir(exist_ok=True)
    with (ROOT/"outputs/vrc-shelf_0.17.0_all.deb").open("wb") as out:
        out.write(b"!<arch>\n")
        for name,data in [("debian-binary",b"2.0\n"),("control.tar.xz",archive({"control":control})),("data.tar.xz",archive(members))]:
            header=f"{name:<16}{int(time.time()):<12}{0:<6}{0:<6}{100644:<8}{len(data):<10}\x60\n".encode()
            assert len(header)==60
            out.write(header+data+(b"\n" if len(data)%2 else b""))
