"""Package the same Rust + WebKit desktop and shared scripts on Ubuntu 24.04."""
from pathlib import Path
import subprocess,shutil,tempfile,hashlib
ROOT=Path(__file__).resolve().parents[1]
def main():
    out=ROOT/'outputs'
    out.mkdir(exist_ok=True)
    (ROOT/'.scratch').mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ROOT/'.scratch') as d:
        root=Path(d)
        app=root/'usr/lib/vrc-shelf'
        scripts=app/'scripts'
        bin=app/'outputs'
        for folder in (scripts,bin,root/'DEBIAN',root/'usr/bin',root/'usr/share/applications',root/'usr/share/icons/hicolor/256x256/apps'):
            folder.mkdir(parents=True,exist_ok=True)
        for f in (ROOT/'scripts').iterdir():
            if f.suffix in ('.py','.txt') and not f.name.startswith('test_') and f.name!='install.py':
                shutil.copyfile(f,scripts/f.name)
        shutil.copyfile(ROOT/'src/logo.png',scripts/'logo.png')
        shutil.copyfile(ROOT/'src/logo.png',root/'usr/share/icons/hicolor/256x256/apps/vrc-shelf.png')
        shutil.copy(ROOT/'target/release/vrc-shelf',bin/'vrc-shelf')
        (root/'usr/bin/vrc-shelf').symlink_to('../lib/vrc-shelf/outputs/vrc-shelf')
        subprocess.run(['curl','-fsSL','https://github.com/vrc-get/vrc-get/releases/download/v1.9.3/x86_64-unknown-linux-musl-vrc-get','-o',bin/'vrc-get.exe'],check=True)
        if hashlib.sha256((bin/'vrc-get.exe').read_bytes()).hexdigest()!='058daf0fc1b416c0bdd102910230a07d4884b39d5a19e477129712883033d574':raise ValueError('vrc-get')
        (bin/'vrc-get.exe').chmod(0o755)
        shutil.copy(ROOT/'packaging/vrc-get-LICENSE.txt',bin)
        subprocess.run(['/usr/bin/python3','-m','pip','install','--only-binary=:all:','--no-compile','--target',scripts,'assimp_py==1.2.0','moderngl==5.12.0'],check=True)
        (root/'DEBIAN/control').write_text("""Package: vrc-shelf
Version: 0.18.0
Architecture: amd64
Maintainer: VRC Shelf <vrc-shelf@users.noreply.github.com>
Section: utils
Priority: optional
Depends: python3 (>= 3.12), python3 (<< 3.13), python3-numpy, python3-tk, python3-pil, python3-gi, gir1.2-ayatanaappindicator3-0.1, libwebkit2gtk-4.1-0, libgtk-3-0t64, xdg-utils, libnotify-bin, curl, 7zip
Description: VRC Shelf desktop project and asset manager
""")
        (root/'usr/share/applications/vrc-shelf.desktop').write_text("""[Desktop Entry]
Type=Application
Name=VRC Shelf
Exec=/usr/bin/vrc-shelf
Icon=vrc-shelf
Categories=Utility;Graphics;
Terminal=false
""")
        subprocess.run(['dpkg-deb','--build','--root-owner-group',root,out/'vrc-shelf_0.18.0_amd64.deb'],check=True)
if __name__=='__main__':main()
