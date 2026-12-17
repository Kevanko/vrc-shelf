"""Opt-in desktop updates. Network and UI always run outside setup's JSON pipe."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
from urllib.request import Request, urlopen

REPO = "Kevanko/vrc-shelf"
LATEST = f"https://api.github.com/repos/{REPO}/releases/latest"
INTERVAL = 12 * 3600


def version(text):
    if not isinstance(text, str) or not re.fullmatch(r"[0-9]{1,6}(?:\.[0-9]{1,6}){2}", text):
        raise ValueError("Invalid version")
    return tuple(map(int, text.split(".")))


def select(data, installed, windows):
    tag = data["tag_name"]
    if data["draft"] or data["prerelease"] or not tag.startswith("v"):
        return None
    latest = tag[1:]
    if version(latest) <= version(installed):
        return None
    name = f"VRC-Shelf-Setup-{latest}.exe" if windows else f"vrc-shelf_{latest}_amd64.deb"
    url = f"https://github.com/{REPO}/releases/download/{tag}/{name}"
    for item in data["assets"]:
        if item["name"] != name or item["browser_download_url"] != url:
            continue
        if not re.fullmatch("sha256:[0-9a-f]{64}", item.get("digest") or ""):
            continue
        if type(item["size"]) is int and 0 < item["size"] <= 256 * 1024**2:
            return latest, name, url, item["size"], item["digest"][7:]


def request(url):
    response = urlopen(Request(url, headers={"User-Agent": "VRC-Shelf-Updater"}), timeout=12)
    if not response.url.startswith("https://"):
        response.close()
        raise ValueError("Invalid redirect")
    return response


def verify(path, size, digest):
    if path.resolve() != path or path.stat().st_size != size:
        raise ValueError("Invalid size")
    with path.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
            raise ValueError("Invalid digest")


def download(folder, release):
    _, name, url, size, digest = release
    folder.mkdir(exist_ok=True, mode=0o700)
    if folder.resolve() != folder:
        raise ValueError("Invalid download directory")
    target = folder / name
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        stage = Path(temp) / "download"
        with request(url) as stream, stage.open("xb") as out:
            while chunk := stream.read(1024**2):
                if out.tell() + len(chunk) > size:
                    raise ValueError("Invalid size")
                out.write(chunk)
        verify(stage, size, digest)
        stage.replace(target)
    return target


def schedule(config, installed):
    """Called only by packaged GUI startup. Never let update failures block it."""
    if not installed or os.getenv("CI"):
        return
    try:
        version(installed)
        marker = config / "release-check"
        if marker.is_file() and 0 <= time.time() - marker.stat().st_mtime < INTERVAL:
            return
        marker.touch()
        subprocess.Popen(
            [sys.executable, "-I", "-B", str(Path(__file__).resolve()), installed,
             str(os.getppid()), str(config)],
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            creationflags=subprocess.CREATE_NO_WINDOW if os.name=="nt" else 0,
            start_new_session=os.name!="nt",
        )
    except (OSError, ValueError):
        return


def app_waiter(pid):
    if os.name != "nt":
        return lambda: True
    import ctypes
    api = ctypes.WinDLL("kernel32")
    api.OpenProcess.restype = ctypes.c_void_p
    handle = ctypes.c_void_p(api.OpenProcess(0x100000, False, pid))
    if not handle:
        return None
    def wait():
        return api.WaitForSingleObject(handle, 0xffffffff) == 0
    return wait


def check(installed, pid, config):
    wait = app_waiter(pid)
    if not wait:
        return
    with request(LATEST) as response:
        release = select(json.loads(response.read(1024**2)), installed, os.name=="nt")
    if not release:
        return
    from tkinter import Tk, messagebox
    app = Tk()
    app.withdraw()
    latest, _, _, size, digest = release
    action = ("Установщик откроется после выхода из Shelf. Если включён трей, выбери «Выход» в его меню."
              if os.name=="nt" else "Пакет откроется в системном установщике.")
    if not messagebox.askyesno("Обновление VRC Shelf",
            f"Доступна версия {latest}. У тебя {installed}.\n\nСкачать с GitHub ({size / 1024**2:.1f} МБ)?\n{action}", parent=app):
        return
    try:
        target = download(Path(config) / "updates", release)
        if wait():
            verify(target, size, digest)
            if os.name=="nt":
                subprocess.Popen([str(target)], cwd=target.parent)
            else:
                subprocess.Popen(["/usr/bin/xdg-open", str(target)])
    except (OSError, ValueError):
        messagebox.showerror("VRC Shelf", "Не удалось получить, проверить или открыть обновление. Текущая версия сохранена.", parent=app)


if __name__ == "__main__":
    check(sys.argv[1], int(sys.argv[2]), sys.argv[3])
