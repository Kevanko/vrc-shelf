"""Build from source or configure an extracted Windows distribution."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import venv

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "outputs"
APP = OUT / "VRC Shelf.exe"
VPM = OUT / "vrc-get.exe"
URL = "https://github.com/vrc-get/vrc-get/releases/download/v1.9.3/x86_64-pc-windows-msvc-vrc-get.exe"
DIGEST = "99cb2e23ab9903ca0d31f9bb6951b50fa855555f33d80679c5a656d6b52ec7ee"


def verify(path):
    with path.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != DIGEST:
            raise SystemExit("Unexpected vrc-get checksum. Check outputs/vrc-get.exe.")


def packages():
    if VPM.exists():
        verify(VPM)
        return
    try:
        with tempfile.TemporaryDirectory(dir=OUT) as tmp:
            target = Path(tmp) / "download.exe"
            curl = Path(os.environ["SystemRoot"]) / "System32/curl.exe"
            subprocess.run([curl, "-q", "--proto", "=https", "--proto-redir", "=https",
                            "--max-time", "90", "-fsSL", URL, "-o", target], check=True)
            verify(target)
            target.rename(VPM)
    except (OSError, subprocess.CalledProcessError):
        print("Package management unavailable. Run Install.cmd again to retry.")


def main():
    if sys.version_info[:2] != (3, 14) or sys.maxsize < 2**32:
        raise SystemExit("Install Python 3.14 x64 with Tk and pip.")
    import tkinter
    os.chdir(ROOT)
    OUT.mkdir(exist_ok=True)
    python = ROOT / ".venv/Scripts/python.exe"
    if not python.is_file():
        venv.create(ROOT / ".venv", with_pip=True)
    subprocess.run([python, "-I", "-m", "pip", "install", "--only-binary=:all:",
                    "--disable-pip-version-check", "-r", "requirements.txt"], check=True)
    if (ROOT / "Cargo.toml").exists():
        subprocess.run(["cargo", "build", "--release", "--locked"], check=True)
        shutil.copy2(ROOT / "target/release/vrc-shelf.exe", APP)
    if not APP.exists():
        raise SystemExit("Missing VRC Shelf.exe. Extract the entire ZIP.")
    packages()
    ps = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    subprocess.run([ps, "-NoProfile", "-NonInteractive", "-Command", """
$ErrorActionPreference='Stop'
$link = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $PWD 'VRC Shelf.lnk'))
$link.TargetPath = Join-Path $PWD 'outputs/VRC Shelf.exe'
$link.WorkingDirectory = $PWD.Path
$link.Save()
"""], check=True)


if __name__ == "__main__":
    main()
